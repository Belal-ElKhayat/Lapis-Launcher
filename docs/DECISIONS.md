# Decisions

Every entry records a choice that was made without asking, and why. Later entries may update earlier ones.

## D1 — Package manager: npm

`pnpm` was not available on the build machine. All scripts use `npm`. The version of `package-lock.json` is committed for reproducible installs.

## D2 — Split into `launcher-core` and `src-tauri`

All logic lives in `crates/launcher-core`, a plain Rust library with no Tauri dependency. `src-tauri` only holds commands, events, window setup and plugins. This keeps the core testable with `cargo test` and lets other front ends or CLI tools reuse it.

## D3 — SQLite via `rusqlite` (bundled) with migrations

Metadata (instances, accounts metadata, settings, playtime) lives in `lapis.db`. `rusqlite` uses the bundled SQLite so no system library is needed. Migrations are versioned and run at start-up. Large files never go in the database.

## D4 — Tokens: keyring first, encrypted file as fallback

Access and refresh tokens are stored in the OS keychain through the `keyring` crate. Some Linux systems and headless setups have no usable keychain; in that case tokens are encrypted with XChaCha20-Poly1305 using a random key stored in a file readable only by the user. Tokens never enter SQLite, logs or the front end. The UI only receives account metadata (name, UUID, skin, ownership flag).

## D5 — Offline accounts are gated

Offline accounts require at least one verified Microsoft account with the "owns Minecraft" entitlement. The dialog shows four warnings (online servers, identity change, no skins/capes/Realms, buy the game) and the user must tick "I understand how offline accounts work" before the Add button enables. Offline UUIDs are computed as MD5 version 3 of `"OfflinePlayer:" + name`, so single-player worlds keep the same player data across launchers.

## D6 — One display name constant

`APP_DISPLAY_NAME` in `crates/launcher-core/src/brand.rs` and `productName` in `src-tauri/tauri.conf.json` are the only places the product name is written. The disclaimer string has the same single source in Rust and is mirrored in `ui/src/lib/i18n/en.ts` for the UI, with a test that pins the exact text.

## D7 — Original icon

The gem icon is original SVG (`src-tauri/icons/gem.svg`), faceted blue lapis with small golden flecks. It is not based on any Mojang artwork or logo. PNG/ICO/ICNS files are generated from it with `ui/scripts/gen-icons.mjs` and `tauri icon`.

## D8 — Front-end styling: Tailwind v4 plus custom CSS classes

Tailwind v4 is loaded through `@tailwindcss/vite`. Most visual styling is a set of semantic classes and design tokens in `ui/src/app.css`. Themes are selected with `data-theme` on `<html>`; an accent override sets CSS variables. This keeps complex component styles readable and makes theming a variable swap.

## D9 — Runes mode is automatic, not forced

The Svelte config leaves `runes` unset. App code uses runes (`$state`, `$derived`, `$props`, `$effect`) explicitly, while `lucide-svelte` 1.0.1 still ships a legacy `Icon.svelte` that would fail in forced-runes mode. `lucide-svelte` was upgraded from 0.468 (legacy `$$props`, failed the production build) to 1.0.1.

## D10 — ESLint `svelte/valid-compile` is off

Svelte 5.63 reports `class:` directives as deprecated; this would raise roughly 80 errors with no runtime benefit. Compile errors are still caught by `svelte-check` and the Vite build. Remaining `svelte-check` output is warnings only.

## D11 — Motion: CSS keyframes, Svelte transitions and a small rAF tween

The project has no animation library. Page transitions use `svelte/transition` (`fly`, `fade`), lists use staggered CSS animations and FLIP (`svelte/animate`), number counters and progress use a tiny `Tween` class built on `requestAnimationFrame`. All durations go through `app.dur(ms)`, which returns 0 when animations are Off, scales them down in Reduced mode, and follows the OS `prefers-reduced-motion` setting (full is downgraded to reduced). See [MOTION.md](MOTION.md).

## D12 — Hash router, not a routing library

The app is a single WebView page. A small store (`lib/stores/router.svelte.ts`) parses and writes `window.location.hash`. This gives deep links like `#/instance/abc?tab=mods`, back-button support and easy tests, with no dependency. The router is covered by unit tests.

## D13 — Mock backend for UI work and quick testing

`ui/src/lib/mock/mock.ts` implements the same command names and events as Tauri, in memory. `VITE_MOCK=1` switches every API call to it. This is how screenshots are captured and how the app can be tried on a machine without Java, Minecraft or a Microsoft client ID. `.env.mock` holds the flag and is committed (`.gitignore` whitelists it) so `npm run mock` works after a fresh clone.

## D14 — Tauri command surface mirrors domain modules

Commands are named `<domain>_<action>` (`list_instances`, `install_mod`, `ms_login_start`, …). Events use the `lapis://` prefix: `progress`, `console`, `game-exit`, `task`, `data-changed`. A launch task is marked `done` when the process starts; the exit code arrives later through `game-exit`. Cancelling a task registered as a launch kills the process.

## D15 — External link allow-list

`open_external` only opens HTTPS URLs whose host ends with `microsoft.com`, `microsoftonline.com`, `live.com`, `minecraft.net`, `modrinth.com`, `github.com` or `playhorizon.dev`. Anything else is rejected with an error. The UI never passes user text into it.

## D16 — Capabilities are minimal

`src-tauri/capabilities/default.json` grants `core:default`, `dialog:allow-open` and `dialog:allow-save`. Shell, HTTP and file system access are not exposed to the WebView. All I/O happens in Rust behind commands.

## D17 — Allow-list CSP

The CSP in `tauri.conf.json` allows images only from the app, `data:`, `blob:`, the Tauri asset protocol, Modrinth's CDN, the Minecraft texture server and Crafatar. Scripts are limited to `'self'`. Network connections are limited to IPC and the Modrinth API. Styles allow inline because Svelte sets some style attributes.

## D18 — Environment variable for the Microsoft client ID

An Azure application client ID is a deployment value, not a secret, but it does not belong in the repository. It is read from `LAPIS_MS_CLIENT_ID`, then from `config.local.toml` (gitignored) in the config directory. Without it, sign-in fails with a clear setup message.

## D19 — Mock mode requires an explicit flag file

Vite only loads `.env.mock` with `--mode mock`. `npm run mock` and `npm run mock:build` pass that mode, so `IS_MOCK` is true only for those commands. Normal `npm run dev` and `npm run build` always use the real Tauri bridge.

## D20 — Screenshots from the mock build with Playwright

`ui/scripts/screenshots.mjs` builds the mock bundle, serves `ui/dist` on a random localhost port, and drives headless Chromium from the local Playwright cache (or `CHROMIUM_PATH`). The screenshots in `docs/screenshots/` are real captures of the UI in mock mode, not mock-ups.

## D21 — Windows build machine has no Java

No Java runtime was installed on the build machine, so a real download-and-launch of the game, a Forge/NeoForge installer run and live Modrinth downloads could not be verified. Tests use fixtures and local HTTP servers; the gap is recorded in [PROGRESS.md](PROGRESS.md) and [KNOWN_ISSUES.md](KNOWN_ISSUES.md).

## D22 — Tauri hooks run from the frontend directory

Tauri executes `beforeDevCommand` and `beforeBuildCommand` with `ui/` as the working directory, so the commands are plain `npm run dev` and `npm run build`. The earlier `npm --prefix ui ...` form resolved to `ui/ui` and broke the bundle step. `frontendDist` is `../ui/dist`, relative to `src-tauri`.

## D23 — Native window decorations

The window uses OS decorations (standard title bar) with a 1200×780 default size and 900×600 minimum. This is simpler and more accessible than a custom title bar across three platforms.

## D24 — "Hide the launcher while playing" minimises instead of hiding

The setting is implemented by minimising the main window once the game process has started, and restoring it when the game exits. Actually hiding the window was rejected: without a tray icon the user could not bring it back. Minimising keeps the taskbar entry available and needs no extra capability.

## D25 — `src-tauri` builds only an `rlib`

The library crate type is `["rlib"]` instead of the Tauri template's `["staticlib", "cdylib", "rlib"]`. Those extra types are only needed for mobile targets, and on `x86_64-pc-windows-gnu` linking the `cdylib` fails with `ld: export ordinal too large`, which broke both `cargo test --workspace` and the release build. The desktop binary links the rlib directly. If mobile support is ever added, put the other crate types back behind a target condition.

## D26 — Screenshots load a fresh document per screen

The capture script appends a unique query string before the hash (`/?shot=3#/settings?section=appearance`). Navigating between hashes alone would reuse the running app and could leave a screenshot showing the previous screen; a changing query forces a full document load so every capture exercises the deep link as a cold start.

## D28 — Size-only check for content-addressed assets on repeat launches

Every Play re-hashed the whole asset cache (5404 files, about 460 MB), which felt like downloading each time. Asset objects live at `objects/<sha1[0..2]>/<sha1>` and were hash-verified when written, so the queue now trusts an existing file whose size matches (`DownloadItem::trust_size`) instead of re-reading it. Everything else, including libraries, is still fully hashed, and a size mismatch still triggers a verified download. Deleting the asset cache forces a full re-verification.

## D27 — Debug-only bypass for the offline gate

Local testing needs offline accounts without a Microsoft sign-in. Debug builds therefore unlock the gate when `LAPIS_DEV_UNLOCK_OFFLINE=1`. The bypass lives in `accounts/offline.rs` behind `#[cfg(debug_assertions)]`; the release implementation returns `false` and never reads the environment. The UI shows a banner whenever the backend reports `devOfflineUnlock`, which can only be true in a debug build. The gate is factored so tests can force the bypass flag off (what release passes) and assert the gate stays locked.

## D29 — Horizon launches the game executable directly

Horizon is integrated at `horizon-client(.exe)`, the Rust Minecraft game, not `horizon-launcher.exe` and not headless launcher control. Lapis detects an existing install and spawns the game executable itself, so the Horizon launcher window never appears at play time. The integration lives behind the `horizon` cargo feature, enabled by default in `launcher-core` and `src-tauri`. Horizon is LGPL-3.0-or-later and ships no Minecraft files; Lapis never downloads or commits Horizon binaries, and the user must own Java Edition and have run Horizon's one-time preparation.

## D30 — Horizon detection and readiness

Lapis scans `<launcher home>/versions/<tag>/`, where the launcher home is `HORIZON_LAUNCHER_HOME` or `<data dir>/horizon-launcher`. A version counts as installed only with the `.installed` marker and `horizon-client[.exe]`. Versions sort newest first by numeric `version_parts` (leading `v` and `-`/`+` suffixes ignored). The Minecraft version comes from `research-lock.json` → `minecraft.version`, falling back to `26.3`. Prepared resources live in `<version>/.local/horizon-client/<mc version>/` and require `horizon-resources.json`; Lapis picks the newest *prepared* install. The game data home is `HORIZON_HOME` or `<data dir>/horizon`.

## D31 — Horizon arguments, accounts and session files

The game receives `--resources <prepared dir>` and `--name <username>`; resolution adds `--width`/`--height` when set and not ignored. Quick play maps Singleplayer to `--quickPlaySingleplayer <world>` and Multiplayer to `--quickPlayMultiplayer <host[:port]>`; Realms is rejected with a clear error. Microsoft accounts (`user_type == "msa"` with a non-empty token) also get `--session-file <json>` in the shape Horizon expects (`name`, `uuid`, `access_token`, `user_type`, `xuid`). The file is written with private permissions under `cache_dir/horizon-sessions`, read once and deleted by the game, and removed by Lapis on spawn failure or after 120 seconds. Offline accounts pass only `--name`. The child runs with cwd and `HORIZON_HOME` set to the Horizon game home. `--fullscreen` is not passed yet; fullscreen stays in Horizon's own options.

## D32 — Structured edition catalog

`EditionStatus` reports `implemented`, `available`, `state` (`ready`, `needs-setup`, `not-installed`, `coming-soon`), a human `detail`, plus detected `version`, `mcVersion`, `gamePath`, `resourcesPath` and `gameHome`. The UI reads this catalog instead of guessing: Java is always ready, Horizon is ready when a prepared install is found (otherwise setup needed / not installed), and Bedrock is implemented=false, state=coming-soon. The create wizard only offers editions that are implemented; unavailable ones show a setup or coming-soon pane.

## D33 — Horizon instance behaviour

Creating a Horizon instance forces `LoaderKind::Vanilla`, clears any loader version and uses the detected Minecraft version; it skips Java-only validation. `install_instance` short-circuits for Horizon and returns `InstallReport::Horizon` without downloading anything. Since Horizon keeps one shared game home, saves, logs, crash reports, file listing and "open folder" resolve through `effective_game_dir` (`detect().game_home`, else `game_home()`, else the instance folder). The UI hides Java-only tabs and settings (Mods, Modrinth, memory/JVM, loader) for Horizon and shows Horizon install metadata instead.

## D34 — Wizard steps follow the selected edition

The edition picker is always visible above the steps. Java keeps its three steps (Version, Loader, Details); a ready Horizon install needs only the Details step and shows the detected install and resources; a setup-needed or missing Horizon install and Bedrock show a dedicated pane with no stepper. Horizon details hide the Java memory/preset fields and create the instance without starting a Java install. The mock backend mirrors this behaviour, and the screenshot set now includes both the ready Horizon flow (`create-horizon.png`) and Bedrock's genuine coming-soon state (`create-bedrock.png`).

## D35 � In-app Horizon setup guide with recheck

The setup-needed pane spells out the full one-time path for a new user: own and open Minecraft: Java Edition, install and run the Horizon launcher from playhorizon.dev, press Play once in it to prepare resources, then press Recheck in Lapis. `playhorizon.dev` joins the `open_external` allow-list so the button opens the system browser through Rust rather than a WebView link. A new `list_editions` command re-scans the edition catalog without restarting the app; the wizard's Recheck calls it and toasts whether Horizon is ready yet. The written guide is [HORIZON_SETUP.md](HORIZON_SETUP.md), linked from the README.

## D36 - Public repository cleanup

The repository is prepared for a public GitHub release: a root `LICENSE` file (MIT, matching `Cargo.toml`, `tauri.conf.json` and the README) was added, the session-specific `docs/HANDOFF_PROMPT.md` was removed, the stray `Delete this.txt` marker was deleted, `.freebuff/` (local tool state) is ignored, and CI now runs on `master` as well as `main` (the local branch is `master`) plus manual dispatch. Generated artifacts (`target/`, `ui/node_modules`, `ui/dist`), the local Horizon zip and `.env.*` files stay ignored; `ui/.env.mock` stays tracked so mock mode works after a clone.

## D37 - Classic polish pass on the UI

Small consistency fixes instead of a redesign: tabular numerals for values that change in place (playtime, progress, dates, version lists), the wizard header stacked above the edition strip with a compact back link (it previously competed with the title and the duplicate footer action), the wizard footer only rendered when there are steps, matching borders on primary/gold buttons, a subtle inset ring on the active sidebar item, tighter Home side-column spacing, and an edition-aware hero hint (Horizon instances no longer claim Java files will be downloaded). The screenshot script now waits for the splash overlay's fade-in before capturing it.

## D38 - Bedrock is planned as a launch-only Windows integration

[Bedrock plan](BEDROCK_PLAN.md) records the feasible scope: read-only detection of the installed Microsoft Store package, activation of the game by AUMID (no arguments, no Xbox token handling, no Store bypass), a detached launch handle instead of a child process, and a Bedrock shortcut instance with Java-only tabs hidden. Lapis never downloads, patches or redistributes Bedrock, and the `bedrock` Cargo feature stays off by default until the integration is smoke-tested. Bedrock remains a coming-soon stub in this build.

## D39 - Bedrock Edition launches the installed Microsoft Store app

Bedrock is implemented as a launch-only integration, not a second Java-like installer. Detection reads the per-user package repository (`HKCU\Software\Classes\Local Settings\...\AppModel\Repository\Packages`) for `Microsoft.MinecraftUWP_*` (release) or `Microsoft.MinecraftWindowsBeta_*` (preview); WinRT `PackageManager` was tried first but returns access denied for an unpackaged desktop app. Launching uses `IApplicationActivationManager::ActivateApplication` with the package AUMID: no arguments, session file, token or game-file writes, so the game keeps its own Xbox sign-in, worlds and data folder. `GameHandle` now represents either a child process (Java/Horizon) or an OS-activated process; the latter is watched for exit and is never killed by Lapis (cancelling or closing the launcher cannot lose a Bedrock world). The `bedrock` Cargo feature is enabled by default in `src-tauri` but is Windows-only; other platforms report the edition as coming soon. The wizard offers a Bedrock shortcut when the Store app is detected and a setup pane with a Microsoft Store link and Recheck otherwise; Java-only tabs and controls are hidden for Bedrock instances.
