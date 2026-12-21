//! Account flows with a mocked HTTP backend: device code login, Xbox Live →
//! XSTS → Minecraft chain, error handling, token refresh and the offline gate.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use async_trait::async_trait;
use launcher_core::accounts::microsoft::{
    DevicePoll, MicrosoftProvider, MicrosoftTokens, MC_ENTITLEMENTS_URL, MC_LOGIN_URL,
    MC_PROFILE_URL, TOKEN_URL, XBOX_LIVE_URL, XSTS_URL,
};
use launcher_core::accounts::offline::offline_uuid;
use launcher_core::accounts::store::{AccountStore, EncryptedFileTokenStore, TokenStore};
use launcher_core::accounts::{AccountKind, AccountManager, DeviceLoginStatus, LaunchSession};
use launcher_core::db::Database;
use launcher_core::error::{LauncherError, Result};
use launcher_core::http::{HttpBackend, HttpRequest, HttpResponse};
use launcher_core::time::now_unix;

type Handler = Box<dyn Fn(&HttpRequest) -> HttpResponse + Send + Sync>;

struct MockHttp {
    handler: Handler,
    calls: AtomicUsize,
}

impl MockHttp {
    fn new(handler: impl Fn(&HttpRequest) -> HttpResponse + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self {
            handler: Box::new(handler),
            calls: AtomicUsize::new(0),
        })
    }
}

fn resp(status: u16, body: impl Into<String>, url: &str) -> HttpResponse {
    HttpResponse {
        status,
        headers: Vec::new(),
        body: body.into(),
        url: url.to_string(),
    }
}

#[async_trait]
impl HttpBackend for MockHttp {
    async fn send(&self, req: HttpRequest) -> Result<HttpResponse> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Ok((self.handler)(&req))
    }
}

fn profile_body() -> &'static str {
    r#"{"id":"069a79f4-44e9-4726-a5be-fca90e38aaf5","name":"Notch","skins":[{"id":"6a1b2c3d","state":"INACTIVE","url":"https://textures.minecraft.net/texture/old"},{"id":"7a1b2c3d","state":"ACTIVE","url":"https://textures.minecraft.net/texture/active"}],"capes":[]}"#
}

fn happy_handler(req: &HttpRequest) -> HttpResponse {
    match req.url.as_str() {
        TOKEN_URL => {
            if req.body.as_deref().unwrap_or("").contains("device_code") {
                resp(
                    200,
                    r#"{"token_type":"Bearer","expires_in":3600,"access_token":"ms-access","refresh_token":"ms-refresh"}"#,
                    &req.url,
                )
            } else {
                resp(
                    200,
                    r#"{"token_type":"Bearer","expires_in":3600,"access_token":"ms-access-2","refresh_token":"ms-refresh-2"}"#,
                    &req.url,
                )
            }
        }
        XBOX_LIVE_URL => {
            let body = req.body.clone().unwrap_or_default();
            assert!(
                body.contains("d=ms-access"),
                "uses the Microsoft access token: {body}"
            );
            resp(
                200,
                r#"{"Token":"xbl-token","DisplayClaims":{"xui":[{"uhs":"userhash123"}]}}"#,
                &req.url,
            )
        }
        XSTS_URL => resp(
            200,
            r#"{"Token":"xsts-token","DisplayClaims":{"xui":[{"uhs":"userhash123"}]}}"#,
            &req.url,
        ),
        MC_LOGIN_URL => {
            let body = req.body.clone().unwrap_or_default();
            assert!(
                body.contains("XBL3.0 x=userhash123;xsts-token"),
                "identity token format: {body}"
            );
            resp(
                200,
                r#"{"access_token":"mc-access","expires_in":86400}"#,
                &req.url,
            )
        }
        MC_ENTITLEMENTS_URL => {
            assert_eq!(
                req.headers
                    .iter()
                    .find(|(k, _)| k == "Authorization")
                    .map(|(_, v)| v.as_str()),
                Some("Bearer mc-access")
            );
            resp(
                200,
                r#"{"items":[{"name":"product_minecraft","signature":"x"},{"name":"game_minecraft","signature":"y"}]}"#,
                &req.url,
            )
        }
        MC_PROFILE_URL => resp(200, profile_body(), &req.url),
        other => resp(404, "not found", other),
    }
}

fn manager(http: Arc<MockHttp>, dir: &std::path::Path, db: Arc<Database>) -> AccountManager {
    let tokens: Arc<dyn TokenStore> = Arc::new(EncryptedFileTokenStore::new(
        dir.join("tokens.enc"),
        dir.join("tokens.key"),
    ));
    AccountManager::new(db, tokens, http, Some("test-client-id".into()))
}

#[tokio::test]
async fn device_code_login_creates_verified_account() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let http = MockHttp::new(|req| match req.url.as_str() {
        url if url.ends_with("/devicecode") => resp(
            200,
            r#"{"device_code":"dev123","user_code":"ABCD-EFGH","verification_uri":"https://microsoft.com/devicelogin","expires_in":900,"interval":5,"message":"Go to the link"}"#,
            url,
        ),
        _ => happy_handler(req),
    });
    let mgr = manager(http.clone(), dir.path(), db.clone());
    let code = mgr.start_device_login().await.unwrap();
    assert_eq!(code.user_code, "ABCD-EFGH");
    assert_eq!(code.verification_uri, "https://microsoft.com/devicelogin");
    assert_eq!(code.interval, 5);

    let status = mgr.poll_device_login("dev123").await.unwrap();
    let account = match status {
        DeviceLoginStatus::Complete { account } => account,
        other => panic!("expected complete, got {other:?}"),
    };
    assert_eq!(account.kind, AccountKind::Microsoft);
    assert_eq!(account.username, "Notch");
    assert_eq!(account.uuid, "069a79f4-44e9-4726-a5be-fca90e38aaf5");
    assert_eq!(
        account.skin_url.as_deref(),
        Some("https://textures.minecraft.net/texture/active")
    );
    assert!(account.owns_game);
    assert!(account.verified_at.is_some());

    // Saved in the account list and tokens saved (encrypted) in the store.
    let listed = mgr.list().unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, account.id);
    assert!(mgr.offline_unlocked().unwrap());
    let secret = std::fs::read_to_string(dir.path().join("tokens.enc")).unwrap();
    assert!(!secret.contains("ms-refresh"));
    assert!(!secret.contains("mc-access"));
    // At least: device code + token + xbl + xsts + mc login + entitlements + profile
    assert!(http.calls.load(Ordering::SeqCst) >= 7);
}

#[tokio::test]
async fn device_poll_handles_pending_and_slow_down() {
    let http = MockHttp::new(|req| {
        if req.url.ends_with("/devicecode") {
            resp(
                200,
                r#"{"device_code":"d","user_code":"U","verification_uri":"https://x","expires_in":900,"interval":5,"message":""}"#,
                &req.url,
            )
        } else if req.body.as_deref().unwrap_or("").contains("slow_down") {
            resp(
                400,
                r#"{"error":"slow_down","error_description":"slow down"}"#,
                &req.url,
            )
        } else if req.body.as_deref().unwrap_or("").contains("pending") {
            resp(
                400,
                r#"{"error":"authorization_pending","error_description":"pending"}"#,
                &req.url,
            )
        } else if req.body.as_deref().unwrap_or("").contains("expired") {
            resp(
                400,
                r#"{"error":"expired_token","error_description":"expired"}"#,
                &req.url,
            )
        } else {
            resp(
                400,
                r#"{"error":"authorization_declined","error_description":"declined"}"#,
                &req.url,
            )
        }
    });
    let provider = MicrosoftProvider::new(
        http,
        "cid",
        Arc::new(EncryptedFileTokenStore::new(
            std::env::temp_dir().join(format!("lapis-test-{}.enc", uuid::Uuid::new_v4())),
            std::env::temp_dir().join(format!("lapis-test-{}.key", uuid::Uuid::new_v4())),
        )),
    );
    assert_eq!(
        provider.poll_device_code("pending").await.unwrap(),
        DevicePoll::Pending
    );
    assert_eq!(
        provider.poll_device_code("slow_down").await.unwrap(),
        DevicePoll::SlowDown
    );
    let err = provider.poll_device_code("expired").await.unwrap_err();
    assert!(err.to_string().contains("expired"));
    let err = provider.poll_device_code("declined").await.unwrap_err();
    assert!(err.to_string().contains("declined"));
}

#[tokio::test]
async fn xsts_child_account_error_is_friendly() {
    let http = MockHttp::new(|req| match req.url.as_str() {
        XBOX_LIVE_URL => resp(
            200,
            r#"{"Token":"xbl","DisplayClaims":{"xui":[{"uhs":"uhs"}]}}"#,
            &req.url,
        ),
        XSTS_URL => resp(
            401,
            r#"{"Identity":"0","XErr":2148916238,"Message":"","Redirect":"https://start.ui.xboxlive.com/AddChildToFamily"}"#,
            &req.url,
        ),
        _ => resp(404, "", &req.url),
    });
    let provider = MicrosoftProvider::new(
        http,
        "cid",
        Arc::new(EncryptedFileTokenStore::new(
            std::env::temp_dir().join(format!("lapis-test-{}.enc", uuid::Uuid::new_v4())),
            std::env::temp_dir().join(format!("lapis-test-{}.key", uuid::Uuid::new_v4())),
        )),
    );
    let tokens = MicrosoftTokens {
        ms_access_token: "ms".into(),
        ms_refresh_token: "r".into(),
        expires_at: now_unix() + 3600,
        ..Default::default()
    };
    let err = provider.complete_login(tokens).await.unwrap_err();
    assert!(matches!(err, LauncherError::Auth(_)));
    assert!(err.to_string().contains("child account"));
    assert!(err.to_string().contains("Microsoft family"));
}

#[tokio::test]
async fn account_without_game_is_rejected() {
    let http = MockHttp::new(|req| match req.url.as_str() {
        XBOX_LIVE_URL => resp(
            200,
            r#"{"Token":"xbl","DisplayClaims":{"xui":[{"uhs":"uhs"}]}}"#,
            &req.url,
        ),
        XSTS_URL => resp(
            200,
            r#"{"Token":"xsts","DisplayClaims":{"xui":[{"uhs":"uhs"}]}}"#,
            &req.url,
        ),
        MC_LOGIN_URL => resp(200, r#"{"access_token":"mc","expires_in":86400}"#, &req.url),
        MC_ENTITLEMENTS_URL => resp(200, r#"{"items":[]}"#, &req.url),
        MC_PROFILE_URL => resp(404, r#"{"error":"NOT_FOUND"}"#, &req.url),
        _ => resp(404, "", &req.url),
    });
    let provider = MicrosoftProvider::new(
        http,
        "cid",
        Arc::new(EncryptedFileTokenStore::new(
            std::env::temp_dir().join(format!("lapis-test-{}.enc", uuid::Uuid::new_v4())),
            std::env::temp_dir().join(format!("lapis-test-{}.key", uuid::Uuid::new_v4())),
        )),
    );
    let tokens = MicrosoftTokens {
        ms_access_token: "ms".into(),
        ms_refresh_token: "r".into(),
        expires_at: now_unix() + 3600,
        ..Default::default()
    };
    let err = provider.complete_login(tokens).await.unwrap_err();
    assert!(matches!(err, LauncherError::Account(_)));
    assert!(err.to_string().contains("does not own Minecraft"));
    assert!(err.to_string().contains("Offline accounts stay locked"));
}

#[tokio::test]
async fn launch_session_refreshes_expired_token_silently() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let http = MockHttp::new(happy_handler);
    let mgr = manager(http.clone(), dir.path(), db.clone());
    mgr.store
        .upsert(&launcher_core::accounts::Account {
            id: "069a79f4-44e9-4726-a5be-fca90e38aaf5".into(),
            kind: AccountKind::Microsoft,
            username: "Notch".into(),
            uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5".into(),
            skin_url: None,
            skin_path: None,
            owns_game: true,
            verified_at: Some("2026-01-01T00:00:00Z".into()),
            created_at: "2026-01-01T00:00:00Z".into(),
        })
        .unwrap();
    // Expired Minecraft token in the store.
    let expired = MicrosoftTokens {
        ms_access_token: "old".into(),
        ms_refresh_token: "refresh-1".into(),
        expires_at: now_unix() - 10,
        mc_access_token: Some("expired-mc".into()),
        mc_expires_at: Some(now_unix() - 10),
        xuid: Some("old-xuid".into()),
    };
    let tokens = Arc::new(EncryptedFileTokenStore::new(
        dir.path().join("t.enc"),
        dir.path().join("t.key"),
    ));
    // The manager's store is a different instance pointing at the same files; use its trait object path:
    drop(tokens);
    mgr.tokens
        .save(
            "069a79f4-44e9-4726-a5be-fca90e38aaf5",
            &serde_json::to_string(&expired).unwrap(),
        )
        .unwrap();

    let account = mgr
        .store
        .get("069a79f4-44e9-4726-a5be-fca90e38aaf5")
        .unwrap()
        .unwrap();
    let session: LaunchSession = mgr.launch_session(&account).await.unwrap();
    assert_eq!(session.username, "Notch");
    assert_eq!(session.user_type, "msa");
    assert_eq!(session.access_token, "mc-access");
    assert_eq!(session.xuid.as_deref(), Some("userhash123"));
    assert_eq!(session.client_id.as_deref(), Some("test-client-id"));
    assert!(session.redacted_summary().contains("<redacted>"));
    // Token was refreshed in the store.
    let saved = mgr
        .tokens
        .load("069a79f4-44e9-4726-a5be-fca90e38aaf5")
        .unwrap()
        .unwrap();
    let saved: MicrosoftTokens = serde_json::from_str(&saved).unwrap();
    assert_eq!(saved.ms_refresh_token, "ms-refresh-2");
    assert_eq!(saved.mc_access_token.as_deref(), Some("mc-access"));
    assert!(saved.mc_expires_at.unwrap() > now_unix());
    let _ = http.calls.load(Ordering::SeqCst);
}

#[tokio::test]
async fn offline_accounts_are_gated_and_validated() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let http = MockHttp::new(|req| resp(500, "", &req.url));
    let mgr = manager(http, dir.path(), db.clone());
    // Locked until an owner was verified.
    assert!(!mgr.offline_unlocked().unwrap());
    let err = mgr.add_offline_account("Steve").await.unwrap_err();
    assert!(matches!(err, LauncherError::Account(_)));
    assert!(err.to_string().contains("Offline accounts unlock"));

    AccountStore::new(db.clone())
        .record_owner_verified("2026-01-01T00:00:00Z")
        .unwrap();
    assert!(mgr.offline_unlocked().unwrap());
    assert_eq!(
        mgr.owner_verified_at().unwrap().as_deref(),
        Some("2026-01-01T00:00:00Z")
    );

    for bad in ["ab", "this_name_is_too_long", "bad name", "bad-name!"] {
        assert!(
            mgr.add_offline_account(bad).await.is_err(),
            "{bad} must be rejected"
        );
    }
    let steve = mgr.add_offline_account("Steve").await.unwrap();
    assert_eq!(steve.kind, AccountKind::Offline);
    assert_eq!(steve.uuid, offline_uuid("Steve"));
    assert!(!steve.owns_game);
    // Duplicate names are rejected.
    assert!(mgr.add_offline_account("Steve").await.is_err());

    // Launch session for offline never calls the network.
    let session = mgr.launch_session(&steve).await.unwrap();
    assert_eq!(session.username, "Steve");
    assert_eq!(session.uuid, offline_uuid("Steve"));
    assert_eq!(session.user_type, "legacy");
    assert_eq!(session.access_token, "0");

    // Renaming changes the identity (and the stored id).
    let renamed = mgr.rename_offline_account(&steve.id, "Alex").await.unwrap();
    assert_eq!(renamed.username, "Alex");
    assert_eq!(renamed.uuid, offline_uuid("Alex"));
    assert_ne!(renamed.id, steve.id);
    assert!(mgr.store.get(&steve.id).unwrap().is_none());
    assert_eq!(mgr.list().unwrap().len(), 1);

    // Local skin selection (display only).
    let with_skin = mgr
        .set_offline_skin(&renamed.id, Some("/tmp/skin.png"))
        .unwrap();
    assert_eq!(with_skin.skin_path.as_deref(), Some("/tmp/skin.png"));
}

#[tokio::test]
async fn microsoft_login_requires_client_id() {
    let dir = tempfile::tempdir().unwrap();
    let db = Arc::new(Database::open_in_memory().unwrap());
    let http = MockHttp::new(|req| resp(500, "", &req.url));
    let tokens: Arc<dyn TokenStore> = Arc::new(EncryptedFileTokenStore::new(
        dir.path().join("t.enc"),
        dir.path().join("k"),
    ));
    let mgr = AccountManager::new(db, tokens, http, None);
    assert!(!mgr.microsoft_configured());
    let err = mgr.start_device_login().await.unwrap_err();
    assert!(matches!(err, LauncherError::Auth(_)));
    assert!(err.to_string().contains("LAPIS_MS_CLIENT_ID"));
}

#[tokio::test]
async fn mock_http_counts_calls() {
    let http = MockHttp::new(happy_handler);
    let r = http.send(HttpRequest::get(MC_PROFILE_URL)).await.unwrap();
    assert_eq!(r.status, 200);
    assert_eq!(http.calls.load(Ordering::SeqCst), 1);
}
