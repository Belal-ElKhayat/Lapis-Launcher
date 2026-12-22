# Lapis Launcher

A modern, cross-platform desktop launcher for **Minecraft: Java Edition**, built with Tauri 2, Rust and Svelte 5.

> Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

![Home screen](docs/screenshots/home.png)

## Features

- **Vanilla and modded instances** — Fabric, Quilt, NeoForge and Forge, all in isolated game directories.
- **Microsoft accounts** — device-code sign-in. Access tokens stay in the OS keychain (or an encrypted file when no keychain is available).
- **Offline accounts** — available only after a verified Microsoft account that owns the game is added. Offline UUIDs use the standard `OfflinePlayer:<name>` MD5 scheme. Four warnings are shown before an offline account can be created, and the user must confirm them.
- **Modrinth integration** — browse and install mods, resource packs, shaders and modpacks; installs go straight into the selected instance.
- **Java management** — detects installed Java runtimes and downloads the correct runtime per Minecraft version when needed.
- **Instance tools** — import/export instances as zip files, per-instance settings, worlds, screenshots browser, logs and live console, crash dialog.
- **Four themes** — Lapis (default), Midnight, Ember and Daylight, with accent colour choices.
- **Motion with respect for the user** — page transitions, staggered entrances, Play button states, animated progress and toasts. Animations can be set to Full, Reduced or Off; the OS reduced-motion setting is followed too.
- **Mock mode** — the full UI runs in a browser with fake data and no backend (`VITE_MOCK=1`). This is the fastest way to try the app.
- **Editions** — Java Edition is fully supported. **Horizon** (Minecraft rewritten in Rust) is detected from an existing Horizon install and launched directly as `horizon-client` without opening the Horizon launcher; no Horizon files are bundled and the user's own prepared install is required. **Bedrock Edition** is supported on Windows as a launch-only shortcut: Lapis detects the installed Microsoft Store copy and starts it with its own Xbox account and worlds. Lapis cannot install, isolate or sign in to Bedrock.

## Quick test (no Java, no Minecraft, no sign-in)

You only need Node.js 20+.

```bash
cd ui
npm install
npm run mock
```

Open <http://localhost:1420>. The mock backend simulates accounts, instances, downloads, launches and Modrinth results. A banner in the splash screen shows `Demo data · VITE_MOCK=1`.

## Run the desktop app

Requirements: Node.js 20+, Rust (stable), and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS (WebView2 on Windows, `webkit2gtk-4.1` on Linux, Xcode command line tools on macOS).

```bash
npm --prefix ui install

# Run from the repository root: Tauri looks for src-tauri/tauri.conf.json.
ui/node_modules/.bin/tauri dev          # bash, macOS, Linux
.\ui\node_modules\.bin\tauri.cmd dev    # Windows PowerShell
```

This starts Vite on port 1420 and opens the native window with the real Rust backend.

To make a release build (also from the repository root):

```bash
ui/node_modules/.bin/tauri build          # bash, macOS, Linux
.\ui\node_modules\.bin\tauri.cmd build    # Windows PowerShell
```

### Microsoft sign-in

Microsoft sign-in needs an Azure app client ID with the `XboxLive.signin` and `Minecraft` scopes. Provide it in one of two ways; it is never committed:

- Environment variable: `LAPIS_MS_CLIENT_ID=<id>`
- A `config.local.toml` file in the launcher config directory: `ms_client_id = "<id>"`

Without a client ID, Microsoft sign-in shows a clear error and offline accounts stay locked. The rest of the launcher, including mock mode, still works.

### Optional environment variables

| Variable | Purpose |
| --- | --- |
| `LAPIS_MS_CLIENT_ID` | Azure application client ID for Microsoft sign-in. |
| `LAPIS_USER_AGENT` | Override the HTTP user agent (useful for Modrinth contact info). |
| `VITE_MOCK=1` | Run the UI against the in-browser mock backend. |
| `LAPIS_DEV_UNLOCK_OFFLINE` | Debug builds only: `1` unlocks the offline-account gate for local testing (see [Developing](#developing)). Ignored by release builds. |
| `HORIZON_LAUNCHER_HOME` | Override where Lapis looks for Horizon's `versions/<tag>` installs. Defaults to `<data dir>/horizon-launcher` (on Windows `%APPDATA%\horizon-launcher`). |
| `HORIZON_HOME` | Override Horizon's game data folder (saves, logs, options). Defaults to `<data dir>/horizon` (on Windows `%APPDATA%\horizon`). |

## Project layout

```
crates/launcher-core/   All non-UI logic (Rust library, no Tauri types)
src-tauri/              Thin Tauri app: commands, events, window, capabilities
ui/                     Svelte 5 + TypeScript + Vite + Tailwind front end
docs/                   Architecture, decisions, progress, tests, motion, screenshots
.github/workflows/ci.yml  CI on Linux, Windows and macOS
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

Debug builds can unlock offline accounts without a Microsoft sign-in, for local testing. Set the environment variable before starting the app:

```bash
# bash
LAPIS_DEV_UNLOCK_OFFLINE=1 npm run tauri dev
```

```powershell
# PowerShell
$env:LAPIS_DEV_UNLOCK_OFFLINE = "1"; npm.cmd run tauri dev
```

While it is active, the Accounts screen shows a banner: "Developer mode: offline gate bypassed (debug build only)". Release builds compile the bypass out: the variable is never read and the offline gate stays locked. The implementation lives in `crates/launcher-core/src/accounts/offline.rs` behind `#[cfg(debug_assertions)]`.

## Documentation

- [Architecture](docs/ARCHITECTURE.md) — layers, data flow and security boundaries (Mermaid diagrams)
- [Decisions](docs/DECISIONS.md) — choices made during the build and why
- [Progress](docs/PROGRESS.md) — what is finished and what is not verified yet
- [Horizon plan](docs/HORIZON_PLAN.md) — Horizon integration notes and limits
- [Horizon setup guide](docs/HORIZON_SETUP.md) — step-by-step install and troubleshooting for new users
- [Bedrock plan](docs/BEDROCK_PLAN.md) — feasibility, licensing limits and an implementation plan for Bedrock Edition
- [Known issues](docs/KNOWN_ISSUES.md)
- [Smoke test](docs/SMOKE_TEST.md) — manual test script, including mock-mode checks
- [Motion](docs/MOTION.md) — animation system and accessibility
- [Screenshots](docs/screenshots/) — all captured in mock mode

## License

Lapis Launcher is released under the [MIT License](LICENSE). It is not affiliated with Mojang or Microsoft. The gem icon is original artwork drawn for this project. Horizon is a separate LGPL-3.0-or-later project; no Horizon binaries are bundled.
