# Progress

Last updated: 2026-12-22.

## Summary

The launcher is in **alpha**: the core library, Tauri shell, full UI, themes, motion, mock mode, screenshots, docs and CI exist, but a full Java launch with a real Microsoft sign-in has not been verified end to end. The UI was exercised end-to-end in mock mode (automated screenshots cover every screen with zero browser errors). The Rust core is covered by unit and integration tests that use local fixtures and local HTTP servers.

What was **not** exercised on this machine: a real Minecraft download and launch (no Java installed), live Modrinth downloads, real Forge/NeoForge installer runs, and real Microsoft sign-in (no Azure client ID). See [KNOWN_ISSUES.md](KNOWN_ISSUES.md).

## Done

### Core (`crates/launcher-core`)

- [x] Paths, portable mode, config/cache/data layout
- [x] SQLite database with migrations
- [x] Settings store, runtime secrets from env / `config.local.toml`
- [x] Custom error type with stable codes
- [x] HTTP client with user agent and retries
- [x] Microsoft device-code flow, Xbox Live + Minecraft auth, entitlement check
- [x] Keyring token storage with encrypted-file fallback (XChaCha20-Poly1305)
- [x] Offline accounts gated on a verified owner; MD5 v3 `OfflinePlayer:` UUID
- [x] Debug-only offline gate bypass for local testing (`LAPIS_DEV_UNLOCK_OFFLINE=1`); release builds ignore it
- [x] Version manifests, asset index, libraries rules
- [x] Download queue with hash verification, concurrency and cancellation
- [x] Safe archive extraction (zip slip, symlink checks)
- [x] Java runtime discovery and Adoptium download
- [x] Fabric, Quilt, NeoForge and Forge loaders and launch arguments
- [x] Instance records, isolated folders, import/export zip, worlds, screenshots, mods, resource packs
- [x] Launch command builder, process spawn, console lines, exit codes
- [x] Modrinth search, project details, versions, install into an instance
- [x] `Edition` trait with structured catalog: Java, Horizon (direct `horizon-client` launch, detection of prepared installs, MSA session file, quick play, shared game home) and Bedrock (Windows launch-only: Store package detection by AUMID activation, never killed by Lapis)
- [x] Unit tests and integration tests (accounts flow, download queue, launch process, service versions)

### Tauri shell (`src-tauri`)

- [x] All commands registered, thin wrappers over `launcher-core`
- [x] Task registry with cancellation; launch cancel kills the process
- [x] Events: progress, console, game-exit, task, data-changed
- [x] Close request cancels running tasks
- [x] Minimal capabilities (core, dialogs)
- [x] Strict CSP
- [x] Allow-listed `open_external`; `open_data_file` confined to the data dir
- [x] Generated icons from the original gem SVG
- [x] Window config: 1200×780, min 900×600, native decorations

### UI (`ui/`)

- [x] Design tokens and four themes: Lapis, Midnight, Ember, Daylight, plus accent colours
- [x] Screens: Home, Library, Instance (tabs Overview, Mods, Resource packs, Worlds, Screenshots, Logs & console, Settings), Create wizard, Discover with project drawer, Accounts, Settings (7 sections), Task center, Toasts, Crash dialog
- [x] Offline account dialog with four exact warnings and confirmation switch
- [x] Microsoft device-code dialog with copy button
- [x] Modrinth discover with filters, search, project drawer, install to instance
- [x] Motion system with Full / Reduced / Off and OS reduced-motion support
- [x] Home "Jump back in" wraps in a two-column grid instead of clipping
- [x] Quiet, consistent action hierarchy (favourite toggle, manage vs danger zone)
- [x] Window minimises while the game runs when the setting is enabled (D24)
- [x] Screenshot harness loads a fresh document per screen, so deep links are real (D25)
- [x] Keyboard navigation, focus handling, ARIA roles
- [x] i18n module (English strings)
- [x] Typed domain API modules and camelCase conversion
- [x] Mock backend for every command and event
- [x] Unit tests: format helpers, router, i18n strings (including exact warnings and disclaimer)
- [x] Production build and mock build both succeed

### Tooling and docs

- [x] `svelte-check`, ESLint, Prettier configs
- [x] Screenshot script and 19 screenshots in `docs/screenshots/`, re-captured with zero browser console/page errors (including the ready Horizon flow and Bedrock coming-soon state)
- [x] README, architecture (Mermaid), decisions, progress, known issues, smoke test, motion docs
- [x] GitHub Actions workflow for Linux, Windows and macOS
- [x] Full Rust check set passes on Windows GNU: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` (179 tests) and `cargo build --release -p lapis-launcher`
- [x] Windows installer bundles produced with `tauri build`: MSI (4.7 MiB) and NSIS setup EXE (3.6 MiB) under `target/release/bundle/`

## Not verified on this machine

| Area | Reason | How to verify |
| --- | --- | --- |
| Real game launch | No Java runtime installed here | Install Java 17 or 21 (or let the launcher download one) and launch a vanilla instance |
| Live Mojang downloads | Not attempted here (no Java to finish a launch) | Run the launcher on a machine with network access and start a vanilla instance |
| Forge / NeoForge installer | No Java to run the installer | Install NeoForge or Forge through Create Instance |
| Live Modrinth API | Network calls not run in the UI tests | Open Discover on a connected machine |
| Real Microsoft sign-in | No Azure client ID configured | Set `LAPIS_MS_CLIENT_ID` and add a Microsoft account |
| OS keychain read/write | Not exercised end-to-end | Add a Microsoft account, restart, confirm the account is still signed in |
| Desktop window (Tauri) | The UI was inspected in a browser in mock mode | Run `npm run tauri dev` in `ui/` |
| macOS and Linux builds | Built and tested on Windows only | CI workflow covers all three OSes |
| Installed bundle | The MSI/NSIS installers were built but not installed on a clean machine | Run the installer on a clean Windows VM |

## Horizon edition (2026-12-22)

- [x] Horizon detection from `<horizon-launcher>/versions/<tag>` (`.installed`, `horizon-client`, `research-lock.json`, prepared resources marker), newest prepared version wins
- [x] Direct launch of `horizon-client` with `--resources`, `--name`, resolution, quick play, cwd/`HORIZON_HOME`; Microsoft accounts get a short-lived `--session-file`, offline accounts only `--name`
- [x] Horizon instances force Vanilla, skip Java downloads, and route saves/logs/crash reports/files to the Horizon game home
- [x] Edition picker, settings rows, instance tabs/badges and wizard steps driven by the structured edition catalog; Java-only controls hidden for Horizon
- [x] Mock backend supports ready Horizon, Horizon instance creation/launch/logs, and a mock Horizon instance
- [x] Beginner setup guide: the setup-needed pane lists four concrete steps, opens playhorizon.dev through the allow-list and has a Recheck button (`list_editions`), with a written guide in [HORIZON_SETUP.md](HORIZON_SETUP.md)
- [x] Verified on the local machine: detected prepared Horizon v0.2.97 (Minecraft 26.3) and launched `horizon-client.exe` directly through `Launcher::launch_with_session` for 6 seconds; the game rendered its first frame and stayed alive, with no Horizon launcher process started
- [ ] Horizon fullscreen flag, per-instance Horizon isolation and Horizon mod management are not implemented (see [HORIZON_PLAN.md](HORIZON_PLAN.md))

## Bedrock edition (2026-12-22)

- [x] Read-only detection of the Microsoft Store package from the per-user package registry (`Microsoft.MinecraftUWP_8wekyb3d8bbwe`, preview fallback); WinRT `PackageManager` was tried first but is access-denied for unpackaged desktop apps
- [x] Activation by AUMID through `IApplicationActivationManager`; the game keeps its own Xbox account, worlds and data folder and receives no arguments, tokens or files
- [x] `GameHandle` launch abstraction (child process vs OS-activated process) with a process watcher that emits `game-exit`
- [x] Bedrock wizard (details when installed, setup pane with Microsoft Store link and Recheck otherwise), Bedrock instance page limited to Overview and Settings, Java-only controls hidden
- [x] Deliberately no kill action for a running Bedrock game; Lapis never registers the Store process as killable
- [x] No Lapis account is required to create or launch a Bedrock shortcut; the game signs in itself, and the wizard notes that ownership/trial limits belong to Minecraft and the Microsoft account
- [x] Verified on the local machine: package `1.26.7101.0` detected (`detects_installed_bedrock_on_this_machine`, ignored by default); activation not exercised in-app
- [ ] Real activation and process-exit watcher not verified end-to-end in the desktop app yet

## Verification (2026-12-22)

- [x] `cargo test --workspace`: **198 passed, 0 failed, 1 ignored**. The ignored test is the machine-dependent Bedrock package detection check, so it does not run in CI.
- [x] Front end: `npm run check` 0 errors (65 warnings), `npm run lint` clean, `npm test` 18/18, `npm run build` succeeded.
- [x] Release executable `0.1.0` inspected: the `LAPIS_DEV_UNLOCK_OFFLINE` bypass symbol is absent (compiled out of release), and no Microsoft client ID is embedded. Only the runtime env/config key names appear; `load_ms_client_id` reads the value at runtime from the environment or `config.local.toml`.
- [x] Release executable was not rebuilt: no Rust source changed after the previous build, and its version (`0.1.0`) matches the README badge and `CHANGELOG.md`.
- [ ] Not verified: a full Java launch with real Microsoft sign-in; Bedrock activation and its exit watcher in the desktop app; live Modrinth downloads; real Forge/NeoForge installer runs.
- Note: the first workspace test run failed at link time because the disk was full (`No space left on device`). After removing `target/debug/incremental` and disabling incremental compilation, it passed. No test itself failed.

## Public release preparation (2026-12-22)

- [x] Root MIT `LICENSE` added (README, Cargo and Tauri metadata all say MIT); README License section links to it
- [x] Session-specific `docs/HANDOFF_PROMPT.md` removed; stray `Delete this.txt` marker deleted; `.freebuff/` local tool state ignored
- [x] CI runs on `master` and `main`, pull requests and manual dispatch
- [x] Classic polish pass: tabular numerals, clarified wizard header/footer, consistent button borders, active sidebar ring, tighter Home side column, edition-aware hero hint
- [x] Screenshot capture fixed for the splash overlay (waits for its fade-in) and the whole set re-captured with no browser errors
- [x] [BEDROCK_PLAN.md](BEDROCK_PLAN.md): feasibility, licensing limits, architecture and test plan; later implemented as the launch-only Windows integration described above

## Next steps

1. Run the manual smoke test in [SMOKE_TEST.md](SMOKE_TEST.md) on a machine with Java and network access.
2. Add a second language file to prove the i18n structure.
3. Verify the Bedrock activation flow in the desktop app on Windows (start a Bedrock shortcut, confirm the running state clears when the game closes).
