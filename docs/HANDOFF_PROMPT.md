# Handoff prompt

Copy everything below the line into a new AI coding session that has this repository open.

---

You are taking over **Lapis Launcher**, a cross-platform desktop launcher for Minecraft: Java Edition. The repository is at `D:\GithubRepos\Lapis-Launcher` (Windows, Git Bash; the project root is `/d/GithubRepos/Lapis-Launcher`). Work autonomously and do not ask questions. When you must choose, pick the sensible option, write it in `docs/DECISIONS.md`, and continue.

## Product and hard rules

- Product name is **Lapis Launcher**. The name lives in two places only: `APP_DISPLAY_NAME` in `crates/launcher-core/src/brand.rs` and `productName` in `src-tauri/tauri.conf.json`.
- The disclaimer is exact and must appear in the UI and README: `Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.`
- Do not use Mojang artwork, logos or "official" wording. The gem icon (`src-tauri/icons/gem.svg`) is original artwork.
- Tokens (Microsoft access/refresh) stay in the OS keychain or an encrypted file. Never log them, never store them in SQLite, never send them to the front end.
- Offline accounts are locked until a verified Microsoft account that owns Minecraft is added. The offline dialog shows exactly four warnings and the user must confirm them. Offline UUID = MD5 version 3 of `"OfflinePlayer:" + name`.
- Keep the CSP in `src-tauri/tauri.conf.json` strict. External links go through the `open_external` allow-list.
- Do not commit secrets. The Azure client ID comes from `LAPIS_MS_CLIENT_ID` or a gitignored `config.local.toml`.

## Stack

- Tauri 2, Rust workspace with two members: `crates/launcher-core` (all logic, zero Tauri types) and `src-tauri` (thin commands, events, window, capabilities).
- Front end in `ui/`: Svelte 5 (auto runes mode), TypeScript, Vite 6, Tailwind v4, lucide-svelte 1.0.1. npm is the package manager (no pnpm on the machine).
- SQLite through `rusqlite` (bundled) with migrations. Keyring with encrypted-file fallback. rusqlite, zip, tar, flate2, chacha20poly1305, etc. are already in `crates/launcher-core/Cargo.toml`.
- File dialogs through `@tauri-apps/plugin-dialog` (capabilities allow only open and save).

## Where things are

- `crates/launcher-core/src/`: `service.rs` (the `Launcher` facade), `accounts/`, `versions/`, `download/`, `loaders/`, `java/`, `instances/`, `modrinth/`, `launch/`, `editions/`, `paths.rs`, `settings.rs`, `archive.rs`, `db.rs`, `http.rs`, `error.rs`, `brand.rs`, `events.rs`.
- `crates/launcher-core/tests/`: `accounts_flow.rs`, `download_queue.rs`, `launch_process.rs`, `service_versions.rs`, fixtures.
- `src-tauri/src/`: `commands.rs` (all Tauri commands), `events.rs` (channels `lapis://progress`, `console`, `game-exit`, `task`, `data-changed`), `state.rs` (`AppState`, `TaskRegistry`, cancel tokens), `lib.rs`.
- `ui/src/lib/screens/`: `Home`, `Library`, `InstancePage` (+ `instance/` tabs: Overview, Mods, Files/Resource packs, Worlds, Screenshots, Logs, Settings), `CreateWizard`, `Discover` + `ProjectDrawer`, `Accounts`, `Settings`.
- `ui/src/lib/components/`: Sidebar, TaskCenter, Toasts, CrashDialog, Modal, Drawer, PlayButton, Tabs, InstanceCard, Switch, Markdown, Gem, etc.
- `ui/src/lib/stores/`: `app.svelte.ts` (boot, runtime info, settings, motion durations via `app.dur(ms)`), `router.svelte.ts` (hash router), `toasts.svelte.ts`.
- `ui/src/lib/api/`: typed domain modules over `ipc.ts` (`call`, `on`, dialogs). `ipc.ts` switches to the mock backend when `VITE_MOCK=1`.
- `ui/src/lib/mock/mock.ts`: in-memory implementation of every command and event. Fake accounts (`LapisPlayer`, offline `Steve`, new MS `CraftedByAlex`), 7 fake instances (`inst-fabulous` is the hero/Fabric one), Modrinth results, timer-driven progress.
- `ui/src/lib/i18n/en.ts`: every visible string. `ui/src/app.css`: tokens, four themes (`data-theme` = `lapis` | `midnight` | `ember` | `daylight`), animation rules.
- `ui/scripts/screenshots.mjs`: builds the mock bundle, serves `ui/dist`, drives headless Chromium with playwright-core, writes `docs/screenshots/`.
- Docs: `README.md`, `docs/ARCHITECTURE.md`, `docs/DECISIONS.md`, `docs/PROGRESS.md`, `docs/KNOWN_ISSUES.md`, `docs/SMOKE_TEST.md`, `docs/MOTION.md`. CI: `.github/workflows/ci.yml`.
- Routes (hash): `#/home`, `#/library`, `#/instance/<id>?tab=overview|mods|packs|worlds|screenshots|logs|settings`, `#/create`, `#/discover?instance=&project=&type=`, `#/accounts`, `#/settings?section=general|appearance|java|downloads|paths|advanced|about`.

## Important implementation notes

- **Runes mode is automatic** (`ui/svelte.config.js` has `runes: undefined`). lucide-svelte 1.0.1 ships a legacy `Icon.svelte`, so do not force runes. App code still uses `$state`, `$derived`, `$props`, `$effect` explicitly.
- **ESLint `svelte/valid-compile` is off** because Svelte 5.63 marks `class:` directives deprecated. `svelte-check` reports 0 errors and about 73 warnings (deprecations, a11y). Vite build prints the same deprecation notices and succeeds.
- **Vitest** config is separate in `ui/vitest.config.ts` (`environment: 'node'`, include `src/**/*.test.ts`), because `vite.config.ts` has no Node types.
- **Mock mode needs the mode flag:** `npm run mock` and `npm run mock:build` load `ui/.env.mock` (`VITE_MOCK=1`). `.gitignore` ignores `.env.*` but whitelists `ui/.env.mock`. Normal `npm run dev` and `npm run build` use the real Tauri bridge.
- **Tauri commands in `tauri.conf.json`:** `beforeDevCommand` is `npm --prefix ui run dev`, `beforeBuildCommand` is `npm --prefix ui run build`, `frontendDist` is `../ui/dist`. Tauri runs them from the repository root. Run the CLI from `ui/`: `cd ui && npm run tauri dev` or `npm run tauri build`.
- **Screenshots:** from `ui/`, run `npm run mock:build && node scripts/screenshots.mjs`. The script finds Chromium at `C:/Users/belal/AppData/Local/ms-playwright/chromium-1255/chrome-win64/chrome.exe` or `CHROMIUM_PATH`. Pages are opened with full reloads to `#/...` hashes. For a dialog with two `.add-btn` buttons, use a specific selector such as `.add-card button.btn-gold`.
- **Settings deep links:** `Settings.svelte` has a `$effect` that follows the `section` prop so hash-only navigation (`#/settings?section=appearance`) switches the section.
- **Launch lifecycle:** a launch task becomes `done` when the game process starts; the exit code arrives later through `lapis://game-exit`. `cancel_task` on a launch kills the game; `kill_game` also exists. Closing the window cancels all tasks.
- **Data paths:** `ProjectDirs::from("dev", "LapisLauncher", "LapisLauncher")`; portable mode when a file named `portable` sits next to the executable (`./data`). The Settings → Paths screen shows the real paths.
- **Syncing compiler warnings on Windows GNU:** the Tauri crate uses `crate-type = ["staticlib", "cdylib", "rlib"]` (Tauri template default). On `x86_64-pc-windows-gnu`, `ld` can fail with `export ordinal too large` when linking the `cdylib` for tests. If `cargo test --workspace` hits that, run `cargo test -p launcher-core` and check whether `crate-type = ["rlib"]` is acceptable for the desktop build, or test on MSVC. Record the choice in `docs/DECISIONS.md`.
- **Slow builds:** a full `cargo clippy --workspace --all-targets -- -D warnings` from cold takes a long time (about 19 minutes on the build machine). Prefer targeted commands (`cargo check -p launcher-core`, `cargo test -p launcher-core`) while iterating, and run the full checks once at the end in the background, writing output to a log file instead of piping through `tail` (piped output is buffered and you will see nothing until it ends).
- **Build environment quirks:** Windows + Git Bash. `python` is not available; write small `node` scripts for bulk edits. PowerShell must be run from a `.ps1` file or with `-Command '...'` in single quotes. Git Bash mangles arguments that start with `/`; use `MSYS2_ARG_CONV_EXCL='*'`. No Java is installed and no Azure client ID is set.

## Current state

- One commit exists: `9564436 feat(core): launcher-core with versions, downloads, Java, accounts, launching, instances, loaders, Modrinth and editions seam`. Everything after it (Tauri shell, UI, docs, CI, screenshots, config edits) is **uncommitted**.
- Front end verified: `svelte-check` 0 errors, `eslint .` clean, `vitest` 17 tests passing (3 files), `npm run build` and `npm run mock:build` succeed. 16 screenshots captured with zero browser console/page errors.
- Rust: `cargo clippy --workspace --all-targets -- -D warnings` **passed** after two fixes in `src-tauri/src/commands.rs` (`update_instance` invalidation logic, `sort_by_key` with `Reverse`). `cargo test --workspace` **currently fails** on this Windows GNU toolchain when the test harness links the Tauri library: `ld.exe: error: export ordinal too large: 136658` while producing `lapis_launcher_lib.dll` (plus a `rsrc merge failure: multiple non-default manifests` linker warning). `launcher-core` tests were not re-run after this failure. The likely fix is in `src-tauri/Cargo.toml`: change `crate-type = ["staticlib", "cdylib", "rlib"]` to `crate-type = ["rlib"]` (desktop only), then re-run clippy and tests; if mobile support is ever needed, add the other crate types back behind a target condition. Confirm the release build still links.
- Not verified on this machine: real game download and launch, live Modrinth downloads, Forge/NeoForge installer runs, real Microsoft sign-in, OS keychain round-trip, the Tauri desktop window itself, release bundle, macOS and Linux builds. All recorded in `docs/PROGRESS.md` and `docs/KNOWN_ISSUES.md`.

## Your job, in order

1. **Verify and commit the current work.**
   - Run `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`. Handle the Windows GNU linker note above if it applies. Fix real failures; do not weaken tests.
   - Re-run the front-end checks in `ui/`: `npm run check`, `npm run lint`, `npm test`, `npm run build`, `npm run mock:build`.
   - Run `node scripts/screenshots.mjs` from `ui/` once more and make sure it ends with "No browser console or page errors." Check that `docs/screenshots/settings-appearance.png` shows the Appearance section.
   - Make sure `.env.mock` is tracked (`git check-ignore -v ui/.env.mock` must print nothing) and `node_modules`, `ui/dist`, `target` are ignored.
   - Review `git status`, then commit with a message in the style `feat(ui): ...` (1–2 sentences, why not what). Do not push unless the user asks.
2. **Produce a release build.** Run `cd ui && npm run tauri build` (or first `cargo build --release -p lapis-launcher` and then the bundle step) in the background with a log file. Fix any build or bundle errors (icons `icon.ico`, `icon.icns`, `icon.png`, `128x128.png`, `128x128@2x.png`, `32x32.png` must exist in `src-tauri/icons/`). Report the artifact path.
3. **Try the real app if the machine allows it.** If Java is available, or can be installed by the launcher, run `npm run tauri dev` from `ui/` and follow `docs/SMOKE_TEST.md` part B. If Java or network is unavailable, say so plainly and keep the gaps in `docs/PROGRESS.md`.
4. **Close the honest gaps.** In this order of value:
   - Confirm whether the Windows GNU `export ordinal too large` link error affects tests or the release build; fix it cleanly and document the choice.
   - Test the keyring plus encrypted-file fallback with a unit or integration test that does not need the OS keychain when it is missing.
   - Clean up the remaining `svelte-check` warnings only where the fix is safe (do not break the auto-runes setup).
   - Update `docs/PROGRESS.md`, `docs/KNOWN_ISSUES.md` and `docs/DECISIONS.md` to match what you actually verified. Never claim a check passed unless you saw it pass.
5. **Keep going without asking questions.** Commit after each slice. Leave the mock dev server running (`cd ui && npm run mock`, <http://localhost:1420>) if the user wants to click through the app.

## Definition of done

- `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` pass.
- `npm run check` (0 errors), `npm run lint`, `npm test`, `npm run build`, `npm run mock:build` pass.
- `npm run tauri build` produces an installer or bundle on the current OS.
- All work is committed. Docs state exactly what was verified and what was not.
