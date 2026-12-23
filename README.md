<h1 align="center">
  <img src="src-tauri/icons/gem.svg" width="44" alt="Lapis gem" />
  &nbsp;Lapis Launcher
</h1>

<p align="center">
  A modern, cross-platform desktop launcher for <b>Minecraft: Java Edition</b>, with Horizon and Bedrock shortcuts.<br/>
  Built with Tauri 2, Rust and Svelte 5.
</p>

<p align="center">
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-f59e0b?style=flat-square" />
  <img alt="Version 0.1.0" src="https://img.shields.io/badge/version-0.1.0-3a69f5?style=flat-square" />
  <img alt="Platforms: Windows, macOS, Linux" src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-3a69f5?style=flat-square" />
  <img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-3a69f5?style=flat-square" />
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24c8db?style=flat-square&logo=tauri&logoColor=white" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-stable-000000?style=flat-square&logo=rust&logoColor=white" />
  <img alt="Svelte 5" src="https://img.shields.io/badge/Svelte-5-ff3e00?style=flat-square&logo=svelte&logoColor=white" />
</p>

<p align="center">
  <a href="docs/screenshots/home.png"><img src="docs/screenshots/home.png" alt="Lapis Launcher home screen" width="88%" /></a>
</p>

<p align="center">
  <sub>Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.</sub>
</p>

<p align="center">
  <sub>You need to own Minecraft: Java Edition to play online. Offline accounts are for LAN, development and offline play.</sub>
</p>

## Download

Windows builds are attached to the [releases page](https://github.com/Belal-ElKhayat/Lapis-Launcher/releases) as a zip. Extract all files and keep `lapis-launcher.exe` and `WebView2Loader.dll` in the same folder: the launcher will not start without the DLL (the WebView2 Runtime is also required, and ships with Windows 11). The executable is unsigned, so Windows may warn: choose **More info** → **Run anyway**, and verify the published SHA-256 hash first.

## Features

- **Vanilla and modded instances** — Fabric, Quilt, NeoForge and Forge, each in an isolated game directory.
- **Microsoft accounts** — device-code sign-in. Access tokens stay in the OS keychain (or an encrypted file when no keychain is available).
- **Offline accounts** — available only after a verified Microsoft account that owns the game is added. Offline UUIDs use the standard `OfflinePlayer:<name>` MD5 scheme; four warnings must be confirmed before one can be created.
- **Modrinth integration** — browse and install mods, resource packs, shaders and modpacks straight into the selected instance.
- **Java management** — detects installed runtimes and downloads the correct Java per Minecraft version when needed.
- **Instance tools** — import/export as zip, per-instance settings, worlds, screenshots browser, logs and live console, crash dialog.
- **Four themes** — Lapis (default), Midnight, Ember and Daylight, with accent colour choices.
- **Motion that respects you** — Full, Reduced or Off, and the OS reduced-motion setting is followed automatically.
- **Demo mode** — the whole UI runs in a browser with fake data and no backend (`VITE_MOCK=1`).

### Editions

| Edition | Status |
| --- | --- |
| **Java Edition** | **Alpha** — install, launch, mods, worlds and logs are implemented, but a full launch with a real Microsoft sign-in has not been verified end to end yet. |
| **Horizon** | Detected from an existing Horizon install and launched directly as `horizon-client`, without opening the Horizon launcher. No Horizon files are bundled; the user's own prepared install is required. |
| **Bedrock Edition** (Windows) | Launch-only shortcut: Lapis detects the installed Microsoft Store copy and starts it. The game keeps its own Xbox account, worlds and data, and needs no Lapis account. Lapis cannot install, isolate or sign in to Bedrock, and ownership or trial limits are handled by Minecraft and the Microsoft account. |

## Screenshots

<p align="center">
  <a href="docs/screenshots/create.png"><img src="docs/screenshots/create.png" width="30%" alt="Create an instance" /></a>
  <a href="docs/screenshots/library.png"><img src="docs/screenshots/library.png" width="30%" alt="Instance library" /></a>
  <a href="docs/screenshots/instance-mods.png"><img src="docs/screenshots/instance-mods.png" width="30%" alt="Modrinth mods" /></a>
</p>
<p align="center">
  <sub>Guided setup · Your library · Modrinth content</sub>
</p>

<p align="center">
  <a href="docs/screenshots/instance-overview.png"><img src="docs/screenshots/instance-overview.png" width="30%" alt="Instance overview" /></a>
  <a href="docs/screenshots/accounts.png"><img src="docs/screenshots/accounts.png" width="30%" alt="Accounts" /></a>
  <a href="docs/screenshots/settings-appearance.png"><img src="docs/screenshots/settings-appearance.png" width="30%" alt="Appearance settings" /></a>
</p>
<p align="center">
  <sub>Instance overview · Accounts · Themes and accents</sub>
</p>

## Quick test (no Java, no Minecraft, no sign-in)

You only need Node.js 20+.

```bash
cd ui
npm install
npm run mock
```

Open <http://localhost:1420>. The mock backend simulates accounts, instances, downloads, launches and Modrinth results. The splash screen shows a `Demo data · VITE_MOCK=1` banner.

## Run the desktop app

Requirements: Node.js 20+, Rust (stable), and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (WebView2 on Windows, `webkit2gtk-4.1` on Linux, Xcode command line tools on macOS).

Run these from the repository root. The root `package.json` forwards to the Tauri CLI installed in `ui/`, so the same command works in PowerShell, cmd, bash, macOS and Linux.

```bash
npm --prefix ui install
npm run tauri dev
```

This starts Vite on port 1420 and opens the native window with the real Rust backend.

Release build (also from the repository root):

```bash
npm run tauri build
```

### Microsoft sign-in

Microsoft sign-in needs an Azure app client ID with the `XboxLive.signin` and `Minecraft` scopes. Provide it in one of two ways; it is never committed:

- Environment variable: `LAPIS_MS_CLIENT_ID=<id>`
- `config.local.toml` in the launcher config directory: `ms_client_id = "<id>"`

Without a client ID, Microsoft sign-in shows a clear error and offline accounts stay locked. Everything else, including mock mode, still works.

### Register an Azure app

1. Open the [Azure portal](https://portal.azure.com) → **Microsoft Entra ID** → **App registrations** → **New registration**.
2. Give it a name (for example `Lapis Launcher`) and choose the account type you need: personal Microsoft accounts, or "Accounts in any organizational directory and personal Microsoft accounts".
3. Leave **Redirect URI** empty. Lapis uses the device-code flow, so no redirect is needed.
4. Create the app and copy the **Application (client) ID** from its overview page.
5. Open **Authentication** → **Advanced settings** and set **Allow public client flows** to **Yes**. Device code sign-in fails without this.
6. Under **API permissions**, add the delegated Xbox Live (`XboxLive.signin`) and Minecraft permissions. They are not Microsoft Graph permissions; they are exposed by the Xbox Live and Minecraft services (look under **APIs my organization uses**).
7. Give the client ID to Lapis through `LAPIS_MS_CLIENT_ID` or `config.local.toml`. Never commit it.

### Optional environment variables

| Variable | Purpose |
| --- | --- |
| `LAPIS_MS_CLIENT_ID` | Azure application client ID for Microsoft sign-in. |
| `LAPIS_USER_AGENT` | Override the HTTP user agent (useful for Modrinth contact info). |
| `VITE_MOCK=1` | Run the UI against the in-browser mock backend. |
| `LAPIS_DEV_UNLOCK_OFFLINE` | Debug builds only: `1` unlocks the offline-account gate for local testing. Ignored by release builds. |
| `HORIZON_LAUNCHER_HOME` | Override where Lapis looks for Horizon's `versions/<tag>` installs. Defaults to `<data dir>/horizon-launcher` (`%APPDATA%\horizon-launcher` on Windows). |
| `HORIZON_HOME` | Override Horizon's game data folder (saves, logs, options). Defaults to `<data dir>/horizon` (`%APPDATA%\horizon` on Windows). |

## Project layout

```
crates/launcher-core/      All non-UI logic (Rust library, no Tauri types)
src-tauri/                 Thin Tauri app: commands, events, window, capabilities
ui/                        Svelte 5 + TypeScript + Vite + Tailwind front end
docs/                      Architecture, decisions, progress, tests, motion, screenshots
.github/workflows/ci.yml   CI on Linux, Windows and macOS
```

## Checks

```bash
# Rust (from repository root)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Front end (from ui/)
npm run check    # svelte-check
npm run lint     # eslint
npm test         # vitest
npm run build    # production bundle
```

## Developing

### Developer-only offline gate bypass

Debug builds can unlock offline accounts without a Microsoft sign-in for local testing:

```bash
# bash
LAPIS_DEV_UNLOCK_OFFLINE=1 npm run tauri dev
```

```powershell
# PowerShell
$env:LAPIS_DEV_UNLOCK_OFFLINE = "1"; npm run tauri dev
```

While active, the Accounts screen shows "Developer mode: offline gate bypassed (debug build only)". Release builds compile the bypass out: the variable is never read and the gate stays locked. The implementation is in `crates/launcher-core/src/accounts/offline.rs` behind `#[cfg(debug_assertions)]`.

The debug executable also needs `WebView2Loader.dll` next to it. Cargo copies it into `target/debug/`; if you share the exe with someone, include the DLL (or run it from that folder).

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — layers, data flow and security boundaries (Mermaid diagrams)
- [Decisions](docs/DECISIONS.md) — choices made during the build and why
- [Progress](docs/PROGRESS.md) — what is finished and what is not verified yet
- [Horizon plan](docs/HORIZON_PLAN.md) and [setup guide](docs/HORIZON_SETUP.md)
- [Bedrock plan](docs/BEDROCK_PLAN.md) — design, licensing limits and what is out of scope
- [Known issues](docs/KNOWN_ISSUES.md)
- [Smoke test](docs/SMOKE_TEST.md) — manual test script, including mock mode
- [Motion](docs/MOTION.md) — animation system and accessibility
- [Screenshots](docs/screenshots/) — all captured in mock mode
- [Third-party notices](THIRD_PARTY_NOTICES.md) — Horizon (LGPL-3.0-or-later) and dependencies

## License

Lapis Launcher is released under the [MIT License](LICENSE). The gem icon is original artwork drawn for this project.

Minecraft is a trademark of Mojang Synergies AB. Lapis Launcher is not affiliated with Mojang or Microsoft.

Horizon is a separate LGPL-3.0-or-later project and no Horizon files are bundled. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
