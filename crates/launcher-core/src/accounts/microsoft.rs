//! Microsoft account sign-in.
//!
//! Flow (all HTTPS):
//! 1. OAuth2 device code (`consumers` tenant) → user signs in on microsoft.com
//! 2. Xbox Live user authentication → XBL token + user hash (uhs)
//! 3. XSTS authorization for `rp://api.minecraftservices.com/` → XSTS token
//! 4. Minecraft services login → Minecraft access token
//! 5. Entitlements + profile → ownership flag, username, UUID, skin
//!
//! Refresh tokens are stored through the [`TokenStore`] (OS keychain or
//! encrypted file). Tokens are never logged.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::accounts::store::TokenStore;
use crate::accounts::{Account, AccountKind, AccountProvider, LaunchSession};
use crate::error::{LauncherError, Result};
use crate::http::{HttpRequest, SharedHttp};
use crate::time::{now_rfc3339, now_unix};

pub const DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
pub const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
pub const XBOX_LIVE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
pub const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
pub const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
pub const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub const SCOPE: &str = "XboxLive.signin offline_access";

/// Refresh the Minecraft token this many seconds before it expires.
const TOKEN_REFRESH_MARGIN_SECS: i64 = 300;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct MicrosoftTokens {
    pub ms_access_token: String,
    pub ms_refresh_token: String,
    /// Unix seconds when the Microsoft access token expires.
    pub expires_at: i64,
    pub mc_access_token: Option<String>,
    /// Unix seconds when the Minecraft access token expires.
    pub mc_expires_at: Option<i64>,
    pub xuid: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DevicePoll {
    Pending,
    SlowDown,
    Complete(MicrosoftTokens),
}

#[derive(Clone, Debug)]
pub struct XboxProfile {
    pub player_uuid: String,
    pub player_name: String,
    pub skin_url: Option<String>,
    pub owns_game: bool,
    pub xuid: Option<String>,
    pub mc_access_token: String,
    pub mc_expires_in: u64,
}

#[derive(Deserialize)]
struct MsTokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
}

#[derive(Deserialize)]
struct MsErrorResponse {
    #[serde(default)]
    error: String,
    #[serde(default)]
    error_description: String,
}

#[derive(Deserialize)]
struct XboxAuthResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: XboxClaims,
}

#[derive(Deserialize)]
struct XboxClaims {
    #[serde(default)]
    xui: Vec<XboxUserHash>,
}

#[derive(Deserialize)]
struct XboxUserHash {
    uhs: String,
}

#[derive(Deserialize)]
struct XstsErrorResponse {
    #[serde(rename = "XErr", default)]
    x_err: u64,
}

#[derive(Deserialize)]
struct McLoginResponse {
    access_token: String,
    #[serde(default)]
    expires_in: u64,
}

#[derive(Deserialize)]
struct EntitlementsResponse {
    #[serde(default)]
    items: Vec<Entitlement>,
}

#[derive(Deserialize)]
struct Entitlement {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct McProfileResponse {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<McSkin>,
}

#[derive(Deserialize)]
struct McSkin {
    #[serde(default)]
    url: String,
    #[serde(default)]
    state: String,
}

fn auth_err(msg: impl Into<String>) -> LauncherError {
    LauncherError::Auth(msg.into())
}

/// Turn an Xbox XSTS error code into a friendly explanation.
pub fn xsts_error_message(code: u64) -> String {
    match code {
        2148916233 => "This Microsoft account has no Xbox profile. Sign in at xbox.com to create one, then try again.".into(),
        2148916235 => "Xbox Live is not available in this account's country or region.".into(),
        2148916236 | 2148916237 => "This account needs adult verification before it can use Xbox Live.".into(),
        2148916238 => "This is a child account. A parent must add it to a Microsoft family and approve access before it can play.".into(),
        other => format!("Xbox Live refused the sign-in (error {other})."),
    }
}

#[derive(Clone)]
pub struct MicrosoftProvider {
    http: SharedHttp,
    client_id: String,
    tokens: Arc<dyn TokenStore>,
}

impl MicrosoftProvider {
    pub fn new(
        http: SharedHttp,
        client_id: impl Into<String>,
        tokens: Arc<dyn TokenStore>,
    ) -> Self {
        Self {
            http,
            client_id: client_id.into(),
            tokens,
        }
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// Step 1: ask Microsoft for a device code.
    pub async fn request_device_code(&self) -> Result<DeviceCodeResponse> {
        let req = HttpRequest::post_form(
            DEVICE_CODE_URL,
            &[("client_id", &self.client_id), ("scope", SCOPE)],
        );
        let resp = self.http.send(req).await?;
        if !resp.is_success() {
            let detail = serde_json::from_str::<MsErrorResponse>(&resp.body)
                .map(|e| e.error_description)
                .unwrap_or_default();
            return Err(auth_err(format!(
                "Microsoft sign-in could not start (HTTP {}). {}",
                resp.status,
                if detail.is_empty() {
                    "Check the Azure client ID and try again.".into()
                } else {
                    detail
                }
            )));
        }
        let parsed: DeviceCodeResponse = resp.json()?;
        Ok(parsed)
    }

    /// Step 2: poll the token endpoint with the device code. The caller
    /// repeats this every `interval` seconds until `Complete`.
    pub async fn poll_device_code(&self, device_code: &str) -> Result<DevicePoll> {
        let req = HttpRequest::post_form(
            TOKEN_URL,
            &[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", &self.client_id),
                ("device_code", device_code),
            ],
        );
        let resp = self.http.send(req).await?;
        if resp.is_success() {
            let parsed: MsTokenResponse = resp.json()?;
            return Ok(DevicePoll::Complete(MicrosoftTokens {
                ms_access_token: parsed.access_token,
                ms_refresh_token: parsed.refresh_token.unwrap_or_default(),
                expires_at: now_unix() + parsed.expires_in.unwrap_or(3600),
                mc_access_token: None,
                mc_expires_at: None,
                xuid: None,
            }));
        }
        let err: MsErrorResponse = serde_json::from_str(&resp.body).unwrap_or(MsErrorResponse {
            error: String::new(),
            error_description: String::new(),
        });
        match err.error.as_str() {
            "authorization_pending" => Ok(DevicePoll::Pending),
            "slow_down" => Ok(DevicePoll::SlowDown),
            "expired_token" => Err(auth_err(
                "The sign-in code expired. Start again to get a new code.",
            )),
            "authorization_declined" | "access_denied" => {
                Err(auth_err("The sign-in request was declined."))
            }
            "bad_verification_code" => Err(auth_err("The sign-in code is not valid.")),
            _ => Err(auth_err(format!(
                "Microsoft sign-in failed: {}",
                if err.error_description.is_empty() {
                    format!("HTTP {}", resp.status)
                } else {
                    err.error_description
                }
            ))),
        }
    }

    /// Steps 3–6: exchange the Microsoft access token for a Minecraft
    /// account, store tokens, and return the account.
    pub async fn complete_login(
        &self,
        mut tokens: MicrosoftTokens,
    ) -> Result<(Account, MicrosoftTokens)> {
        let profile = self.xbox_chain(&tokens.ms_access_token).await?;
        tokens.mc_access_token = Some(profile.mc_access_token.clone());
        tokens.mc_expires_at = Some(now_unix() + profile.mc_expires_in as i64);
        tokens.xuid = profile.xuid.clone();
        let account = Account {
            id: profile.player_uuid.clone(),
            kind: AccountKind::Microsoft,
            username: profile.player_name.clone(),
            uuid: profile.player_uuid.clone(),
            skin_url: profile.skin_url.clone(),
            skin_path: None,
            owns_game: profile.owns_game,
            verified_at: Some(now_rfc3339()),
            created_at: now_rfc3339(),
        };
        self.save_tokens(&account.id, &tokens)?;
        Ok((account, tokens))
    }

    fn save_tokens(&self, id: &str, tokens: &MicrosoftTokens) -> Result<()> {
        let json = serde_json::to_string(tokens)?;
        self.tokens.save(id, &json)
    }

    fn load_tokens(&self, id: &str) -> Result<MicrosoftTokens> {
        let secret = self
            .tokens
            .load(id)?
            .ok_or_else(|| auth_err("No saved sign-in for this account. Sign in again."))?;
        serde_json::from_str(&secret)
            .map_err(|_| auth_err("Saved sign-in data is damaged. Sign in again."))
    }

    /// Exchange a Microsoft refresh token for fresh Microsoft tokens.
    pub async fn refresh_ms_tokens(&self, old: &MicrosoftTokens) -> Result<MicrosoftTokens> {
        if old.ms_refresh_token.is_empty() {
            return Err(auth_err("The sign-in expired. Sign in again."));
        }
        let req = HttpRequest::post_form(
            TOKEN_URL,
            &[
                ("grant_type", "refresh_token"),
                ("client_id", &self.client_id),
                ("refresh_token", &old.ms_refresh_token),
                ("scope", SCOPE),
            ],
        );
        let resp = self.http.send(req).await?;
        if !resp.is_success() {
            let err: MsErrorResponse =
                serde_json::from_str(&resp.body).unwrap_or(MsErrorResponse {
                    error: String::new(),
                    error_description: String::new(),
                });
            if err.error == "invalid_grant" || resp.status == 400 || resp.status == 401 {
                return Err(auth_err(
                    "The saved sign-in is no longer valid. Sign in with Microsoft again.",
                ));
            }
            return Err(auth_err(format!(
                "Could not refresh the Microsoft sign-in (HTTP {}).",
                resp.status
            )));
        }
        let parsed: MsTokenResponse = resp.json()?;
        Ok(MicrosoftTokens {
            ms_access_token: parsed.access_token,
            ms_refresh_token: parsed
                .refresh_token
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| old.ms_refresh_token.clone()),
            expires_at: now_unix() + parsed.expires_in.unwrap_or(3600),
            mc_access_token: None,
            mc_expires_at: None,
            xuid: old.xuid.clone(),
        })
    }

    /// Xbox Live → XSTS → Minecraft login → entitlements → profile.
    async fn xbox_chain(&self, ms_access_token: &str) -> Result<XboxProfile> {
        // 1. Xbox Live
        let xbl_body = json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access_token}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        });
        let xbl_resp = self
            .http
            .send(HttpRequest::post_json(XBOX_LIVE_URL, &xbl_body))
            .await?;
        if !xbl_resp.is_success() {
            return Err(auth_err(
                "Xbox Live did not accept the Microsoft sign-in. Try again.",
            ));
        }
        let xbl: XboxAuthResponse = xbl_resp.json()?;
        let uhs = xbl
            .display_claims
            .xui
            .first()
            .map(|x| x.uhs.clone())
            .ok_or_else(|| auth_err("Xbox Live returned no user hash."))?;

        // 2. XSTS
        let xsts_body = json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl.token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        });
        let xsts_resp = self
            .http
            .send(HttpRequest::post_json(XSTS_URL, &xsts_body))
            .await?;
        if !xsts_resp.is_success() {
            let parsed: Option<XstsErrorResponse> = serde_json::from_str(&xsts_resp.body).ok();
            match parsed {
                Some(e) if e.x_err != 0 => return Err(auth_err(xsts_error_message(e.x_err))),
                _ if xsts_resp.status == 401 || xsts_resp.status == 403 => {
                    return Err(auth_err(xsts_error_message(0)));
                }
                _ => {
                    return Err(auth_err(format!(
                        "Xbox Live authorization failed (HTTP {}).",
                        xsts_resp.status
                    )))
                }
            }
        }
        let xsts: XboxAuthResponse = xsts_resp.json()?;
        let xsts_uhs = xsts
            .display_claims
            .xui
            .first()
            .map(|x| x.uhs.clone())
            .unwrap_or(uhs);

        // 3. Minecraft services login
        let mc_body = json!({
            "identityToken": format!("XBL3.0 x={xsts_uhs};{}", xsts.token)
        });
        let mc_resp = self
            .http
            .send(HttpRequest::post_json(MC_LOGIN_URL, &mc_body))
            .await?;
        if !mc_resp.is_success() {
            return Err(auth_err(match mc_resp.status {
                401 | 403 => "Minecraft services rejected this sign-in. Make sure the account owns Minecraft: Java Edition.".to_string(),
                429 => "Minecraft services are rate limiting requests. Wait a minute and try again.".to_string(),
                s => format!("Minecraft services login failed (HTTP {s})."),
            }));
        }
        let mc: McLoginResponse = mc_resp.json()?;
        let bearer = format!("Bearer {}", mc.access_token);
        let auth_get = |url: &str| HttpRequest::get(url).header("Authorization", bearer.clone());

        // 4. Entitlements (ownership)
        let ent_resp = self.http.send(auth_get(MC_ENTITLEMENTS_URL)).await?;
        let entitled = if ent_resp.is_success() {
            ent_resp
                .json::<EntitlementsResponse>()
                .map(|e| {
                    e.items
                        .iter()
                        .any(|i| i.name == "game_minecraft" || i.name == "product_minecraft")
                })
                .unwrap_or(false)
        } else if ent_resp.status == 401 || ent_resp.status == 403 {
            false
        } else {
            return Err(auth_err(format!(
                "Could not check game ownership (HTTP {}). Try again later.",
                ent_resp.status
            )));
        };

        // 5. Profile
        let prof_resp = self.http.send(auth_get(MC_PROFILE_URL)).await?;
        if prof_resp.status == 404 {
            return Err(LauncherError::Account(
                "This Microsoft account does not own Minecraft: Java Edition. Offline accounts stay locked until an account that owns the game signs in. You can buy the game at https://www.minecraft.net/store.".into(),
            ));
        }
        if !prof_resp.is_success() {
            return Err(auth_err(format!(
                "Could not load the Minecraft profile (HTTP {}). Try again later.",
                prof_resp.status
            )));
        }
        let profile: McProfileResponse = prof_resp.json()?;
        let skin_url = profile
            .skins
            .iter()
            .find(|s| s.state.eq_ignore_ascii_case("ACTIVE"))
            .or_else(|| profile.skins.first())
            .map(|s| s.url.clone())
            .filter(|u| !u.is_empty());

        Ok(XboxProfile {
            player_uuid: profile.id,
            player_name: profile.name,
            skin_url,
            owns_game: entitled,
            xuid: Some(xsts_uhs),
            mc_access_token: mc.access_token,
            mc_expires_in: mc.expires_in,
        })
    }
}

#[async_trait]
impl AccountProvider for MicrosoftProvider {
    fn kind(&self) -> AccountKind {
        AccountKind::Microsoft
    }

    async fn launch_session(&self, account: &Account) -> Result<LaunchSession> {
        let mut tokens = self.load_tokens(&account.id)?;
        let mc_valid = tokens
            .mc_access_token
            .as_ref()
            .map(|t| !t.is_empty())
            .unwrap_or(false)
            && tokens.mc_expires_at.unwrap_or(0) > now_unix() + TOKEN_REFRESH_MARGIN_SECS;
        if !mc_valid {
            // Silent refresh: Microsoft refresh token → new Microsoft token →
            // Xbox chain → new Minecraft token.
            let ms = self.refresh_ms_tokens(&tokens).await?;
            let profile = self.xbox_chain(&ms.ms_access_token).await?;
            tokens.ms_access_token = ms.ms_access_token;
            tokens.ms_refresh_token = ms.ms_refresh_token;
            tokens.expires_at = ms.expires_at;
            tokens.mc_access_token = Some(profile.mc_access_token);
            tokens.mc_expires_at = Some(now_unix() + profile.mc_expires_in as i64);
            tokens.xuid = profile.xuid;
            self.save_tokens(&account.id, &tokens)?;
        }
        Ok(LaunchSession {
            account_id: account.id.clone(),
            username: account.username.clone(),
            uuid: account.uuid.clone(),
            access_token: tokens.mc_access_token.unwrap_or_default(),
            user_type: "msa".to_string(),
            xuid: tokens.xuid,
            client_id: Some(self.client_id.clone()),
        })
    }

    async fn refresh(&self, account: &Account) -> Result<Account> {
        let tokens = self.load_tokens(&account.id)?;
        let ms = self.refresh_ms_tokens(&tokens).await?;
        let profile = self.xbox_chain(&ms.ms_access_token).await?;
        let updated = Account {
            id: profile.player_uuid.clone(),
            kind: AccountKind::Microsoft,
            username: profile.player_name.clone(),
            uuid: profile.player_uuid.clone(),
            skin_url: profile.skin_url.clone(),
            skin_path: None,
            owns_game: profile.owns_game,
            verified_at: Some(now_rfc3339()),
            created_at: account.created_at.clone(),
        };
        if updated.id != account.id {
            // The stored tokens belong to the old id; move them.
            let _ = self.tokens.delete(&account.id);
        }
        let new_tokens = MicrosoftTokens {
            ms_access_token: ms.ms_access_token,
            ms_refresh_token: ms.ms_refresh_token,
            expires_at: ms.expires_at,
            mc_access_token: Some(profile.mc_access_token.clone()),
            mc_expires_at: Some(now_unix() + profile.mc_expires_in as i64),
            xuid: profile.xuid.clone(),
        };
        self.save_tokens(&updated.id, &new_tokens)?;
        Ok(updated)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xsts_messages_are_friendly() {
        assert!(xsts_error_message(2148916233).contains("no Xbox profile"));
        assert!(xsts_error_message(2148916235).contains("region"));
        assert!(xsts_error_message(2148916236).contains("adult verification"));
        assert!(xsts_error_message(2148916237).contains("adult verification"));
        assert!(xsts_error_message(2148916238).contains("child account"));
        assert!(xsts_error_message(999).contains("999"));
    }
}
