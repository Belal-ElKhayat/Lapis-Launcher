//! Bedrock Edition (Windows Microsoft Store app): detection and launch.
//!
//! Lapis never downloads, patches or redistributes Bedrock. It only detects an
//! installed Store package and asks Windows to activate it. The game keeps its
//! own Xbox sign-in, worlds and data folder; Lapis just provides a shortcut.
//!
//! Store packages are MSIX/UWP apps, so there is no child process to spawn and
//! no command-line arguments. On non-Windows systems (or when the `bedrock`
//! feature is off) the functions report an honest unsupported state.

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};

/// Package family name of Minecraft for Windows (release).
pub const RELEASE_FAMILY: &str = "Microsoft.MinecraftUWP_8wekyb3d8bbwe";
/// Package family name of the Bedrock preview build.
pub const PREVIEW_FAMILY: &str = "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe";
/// Application id inside the package.
pub const APP_ID: &str = "App";
/// Process name of the running game.
pub const PROCESS_NAME: &str = "Minecraft.Windows.exe";

/// One detected Bedrock package.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BedrockInstall {
    /// Package family name, e.g. `Microsoft.MinecraftUWP_8wekyb3d8bbwe`.
    pub family: String,
    /// Application User Model ID used to activate the app.
    pub aumid: String,
    /// Package version reported by Windows (not the in-game version).
    pub version: Option<String>,
    /// True for the preview build.
    pub preview: bool,
}

impl BedrockInstall {
    pub fn new(family: &str, version: Option<String>, preview: bool) -> Self {
        Self {
            family: family.to_string(),
            aumid: aumid_for(family),
            version,
            preview,
        }
    }
}

/// AUMID for a package family name.
pub fn aumid_for(family: &str) -> String {
    format!("{family}!{APP_ID}")
}

/// Whether this build can launch Bedrock (Windows with the `bedrock` feature).
pub fn is_supported() -> bool {
    cfg!(windows) && cfg!(feature = "bedrock")
}

/// Detect an installed Bedrock package, release first, then preview.
pub fn detect() -> Option<BedrockInstall> {
    #[cfg(all(windows, feature = "bedrock"))]
    {
        windows_impl::detect()
    }
    #[cfg(not(all(windows, feature = "bedrock")))]
    {
        None
    }
}

/// Error used when the Store app is not installed for this user.
pub fn not_installed_error() -> LauncherError {
    LauncherError::Unsupported(
        "Minecraft: Bedrock Edition is not installed. Install it from the Microsoft Store (or the Xbox app) on Windows, then press Recheck."
            .into(),
    )
}

/// Error used on platforms without Bedrock support.
pub fn unsupported_error() -> LauncherError {
    LauncherError::Unsupported("Minecraft: Bedrock Edition can only be launched on Windows.".into())
}

/// Activate the installed game and return the process id Windows reports.
///
/// No arguments, tokens or files are passed: the game signs in with its own
/// Xbox account and uses its own data folder.
pub fn activate(install: &BedrockInstall) -> Result<u32> {
    if !is_supported() {
        return Err(unsupported_error());
    }
    #[cfg(all(windows, feature = "bedrock"))]
    {
        windows_impl::activate(&install.aumid)
    }
    #[cfg(not(all(windows, feature = "bedrock")))]
    {
        let _ = install;
        Err(unsupported_error())
    }
}

/// Wait for the activated game process to exit. `None` when the process could
/// not be observed or its exit code is unavailable.
pub async fn wait_for_exit(pid: u32) -> Option<i32> {
    #[cfg(all(windows, feature = "bedrock"))]
    {
        tokio::task::spawn_blocking(move || windows_impl::block_on_exit(pid))
            .await
            .ok()
            .flatten()
    }
    #[cfg(not(all(windows, feature = "bedrock")))]
    {
        let _ = pid;
        None
    }
}

#[cfg(all(windows, feature = "bedrock"))]
mod windows_impl {
    use std::time::Duration;

    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, WaitForSingleObject, INFINITE,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    use windows::Win32::UI::Shell::{
        ApplicationActivationManager, IApplicationActivationManager, AO_NONE,
    };

    use super::{BedrockInstall, PREVIEW_FAMILY, RELEASE_FAMILY};
    use crate::error::LauncherError;

    /// Per-user package repository: one subkey per registered package full name.
    const PACKAGES_KEY: &str =
        "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\Repository\\Packages";

    fn numeric_version(version: &str) -> Vec<u64> {
        version
            .split('.')
            .map_while(|part| part.parse::<u64>().ok())
            .collect()
    }

    /// Package full names registered for the current user, read from the
    /// registry. This needs no package-query capability (WinRT's
    /// `PackageManager` is denied to unpackaged desktop apps).
    fn registered_packages() -> Vec<String> {
        let mut names = Vec::new();
        unsafe {
            let mut key = HKEY(std::ptr::null_mut());
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(PACKAGES_KEY),
                None,
                KEY_READ,
                &mut key,
            ) != ERROR_SUCCESS
            {
                return names;
            }
            let mut index = 0u32;
            loop {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                let status = RegEnumKeyExW(
                    key,
                    index,
                    Some(PWSTR(buf.as_mut_ptr())),
                    &mut len,
                    None,
                    None,
                    None,
                    None,
                );
                if status == ERROR_NO_MORE_ITEMS {
                    break;
                }
                if status != ERROR_SUCCESS {
                    break;
                }
                names.push(String::from_utf16_lossy(&buf[..len as usize]));
                index += 1;
            }
            let _ = RegCloseKey(key);
        }
        names
    }

    pub fn detect() -> Option<BedrockInstall> {
        let mut release: Option<(Vec<u64>, BedrockInstall)> = None;
        let mut preview: Option<(Vec<u64>, BedrockInstall)> = None;
        for full_name in registered_packages() {
            let family = if full_name.starts_with("Microsoft.MinecraftUWP_") {
                RELEASE_FAMILY
            } else if full_name.starts_with("Microsoft.MinecraftWindowsBeta_") {
                PREVIEW_FAMILY
            } else {
                continue;
            };
            // <name>_<version>_<arch>_<resource id>_<publisher id>
            let version = full_name.split('_').nth(1).map(str::to_string);
            let key = version.as_deref().map(numeric_version).unwrap_or_default();
            let install = BedrockInstall::new(family, version, family == PREVIEW_FAMILY);
            let slot = if install.preview {
                &mut preview
            } else {
                &mut release
            };
            if slot.as_ref().is_none_or(|(best, _)| key > *best) {
                *slot = Some((key, install));
            }
        }
        release.or(preview).map(|(_, install)| install)
    }

    pub fn activate(aumid: &str) -> Result<u32, LauncherError> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let manager: IApplicationActivationManager =
                CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER)
                    .map_err(|e| {
                        LauncherError::Other(format!(
                            "could not reach the Windows app activation service: {e}"
                        ))
                    })?;
            manager
                .ActivateApplication(&HSTRING::from(aumid), &HSTRING::new(), AO_NONE)
                .map_err(|e| {
                    LauncherError::Other(format!("could not start Minecraft: Bedrock Edition: {e}"))
                })
        }
    }

    fn process_alive(pid: u32) -> bool {
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return false;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut alive = false;
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    if entry.th32ProcessID == pid {
                        alive = true;
                        break;
                    }
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
            alive
        }
    }

    pub fn block_on_exit(pid: u32) -> Option<i32> {
        unsafe {
            if let Ok(handle) = OpenProcess(
                PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                false,
                pid,
            ) {
                WaitForSingleObject(handle, INFINITE);
                let mut code = 0u32;
                let result = GetExitCodeProcess(handle, &mut code);
                let _ = CloseHandle(handle);
                return result.ok().map(|_| code as i32);
            }
        }
        // Fall back to watching the process list when the handle is denied.
        while process_alive(pid) {
            std::thread::sleep(Duration::from_secs(2));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aumid_uses_the_app_id() {
        assert_eq!(
            aumid_for(RELEASE_FAMILY),
            "Microsoft.MinecraftUWP_8wekyb3d8bbwe!App"
        );
        assert_eq!(
            BedrockInstall::new(RELEASE_FAMILY, Some("1.21.0.0".into()), false).aumid,
            "Microsoft.MinecraftUWP_8wekyb3d8bbwe!App"
        );
    }

    #[test]
    fn install_keeps_preview_flag_and_version() {
        let install = BedrockInstall::new(PREVIEW_FAMILY, Some("1.21.1.0".into()), true);
        assert!(install.preview);
        assert_eq!(install.version.as_deref(), Some("1.21.1.0"));
        assert!(install.aumid.starts_with(PREVIEW_FAMILY));
    }

    #[test]
    fn support_matches_the_platform_and_feature() {
        assert_eq!(is_supported(), cfg!(windows) && cfg!(feature = "bedrock"));
    }

    #[test]
    fn missing_game_error_points_to_the_store() {
        let message = not_installed_error().to_string();
        assert!(message.contains("Microsoft Store"));
        assert!(message.contains("Recheck"));
    }

    #[cfg(not(windows))]
    #[test]
    fn activation_is_refused_off_windows() {
        let install = BedrockInstall::new(RELEASE_FAMILY, None, false);
        let err = activate(&install).unwrap_err();
        assert!(err.to_string().contains("only be launched on Windows"));
    }

    /// Not part of CI: checks the package lookup against whatever is
    /// installed on the machine running the test.
    #[cfg(all(windows, feature = "bedrock"))]
    #[test]
    #[ignore = "depends on the Store apps installed on this machine"]
    fn detects_installed_bedrock_on_this_machine() {
        let install = detect().expect("Minecraft: Bedrock Edition should be installed");
        assert_eq!(install.aumid, aumid_for(&install.family));
        assert!(install.version.is_some());
    }
}
