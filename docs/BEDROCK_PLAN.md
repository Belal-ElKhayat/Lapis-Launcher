# Bedrock Edition implementation plan

Status: **implemented as a launch-only integration (Windows)**. Bedrock is detected from the
per-user Microsoft Store package registry and started through the Windows application
activation manager. Lapis cannot install, download, patch or authenticate Bedrock; see the
limits below. The UI shows a Bedrock shortcut wizard when the Store app is installed, and a
setup pane with a Microsoft Store link otherwise. Non-Windows builds show it as unavailable.

Launching Bedrock needs no Lapis account: the game signs in with its own Xbox account. The
wizard states that sign-in, ownership and any trial limits are handled by Minecraft and the
Microsoft account, not by Lapis.

This document records the design, the hard limits, and what remains to be verified. The
implementation lives in `crates/launcher-core/src/editions/bedrock/`.

## Executive summary

Bedrock on Windows is a Microsoft Store (MSIX/UWP) application, not a folder
of jars that a launcher downloads and starts. Lapis cannot ship, download,
patch or authenticate it. What Lapis *can* do, legally and technically, is
detect an installed Minecraft for Windows package and ask Windows to activate
it, then treat that as a **launch shortcut** that shares the game's existing
worlds and Xbox account.

Recommended scope: a **Windows-only, launch-only integration** behind the
existing opt-in `bedrock` Cargo feature. Keep it opt-in until it has been
exercised against a real Store install. Do not promise Java/Horizon parity.

Explicitly out of scope for the first release:

- Downloading or installing the game, buying it, or integrating Store/Game
  Pass entitlement flows.
- Handling Xbox/Microsoft Store accounts, tokens, gamertags or real purchase
  checks. The game signs in for itself.
- Per-instance worlds or game-home isolation. The Store package has one fixed
  data location.
- Quick play, command-line arguments, mod/resource-pack management, live
  console capture or log streaming.
- macOS, Linux, Android, iOS, consoles or Education Edition.

## Why Bedrock differs from Java and Horizon

| Concern | Java / Horizon | Bedrock (Windows Store) |
| --- | --- | --- |
| Distribution | Downloaded files or an installer in a user folder | MSIX package owned by the Store / Xbox app |
| What Lapis starts | `javaw.exe` or `horizon-client` with arguments | Package activation through its Application User Model ID (AUMID) |
| Process model | Child process with stdout, exit code, kill | Activated by Windows; may reuse an already-running instance |
| Accounts | Lapis manages Microsoft Java / offline accounts | Xbox account is signed in inside Minecraft; not shared with Lapis |
| Game data | Per-instance folders | Fixed `%LOCALAPPDATA%\Packages\<PFN>\LocalState\...` |
| Platforms | Windows, macOS, Linux | Windows only (for this launcher; no Store package on macOS/Linux) |

Bedrock's executable usually sits under `C:\Program Files\WindowsApps\...`
with restricted permissions. Directly executing `Minecraft.Windows.exe` is not
the supported way to start a packaged app; the package's AUMID is the stable
contract.

## Hard rules and licensing limits

These are non-negotiable, in line with the existing product rules.

1. **Never bundle, download, extract or redistribute Bedrock files or assets.**
   Lapis only references an installation the user already owns and installed
   through Microsoft Store / Xbox app.
2. **No Store bypass, piracy, entitlement spoofing or license patching.**
   Do not call private Store APIs, forge package identity or modify package
   files. Detection must be read-only.
3. **No Xbox authentication in Lapis.** Do not read or replay Xbox, Store or
   Minecraft tokens to sign the game in. Bedrock opens with its own Xbox sign-in;
   quick play/Realms/marketplace continue to use that account.
4. **No game-file writes.** Do not change `options.txt`, worlds, resource packs
   or package data. If a folder button is added, it only opens the folder in
   Explorer for the user; Lapis itself does not edit it.
5. **No Mojang/Microsoft logos or artwork.** Use the existing original gem and
   a plain label/tile; the exact disclaimer
   `Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.`
   must stay visible in the UI and README.
6. **No "official" wording** outside the disclaimer, and no implication that
   Mojang/Microsoft endorses Lapis.
7. **No new WebView surface.** Launching stays in Rust (`launcher-core` or
   `src-tauri`); the front end only calls the existing instance/edition
   commands. No new CSP origins or capabilities should be needed.
8. **Named references only.** "Minecraft: Bedrock Edition" is used to identify
   the product; the launcher remains an independent utility.

The project itself stays MIT-licensed; that license does not cover Minecraft
or the Store app. If a future Store listing or redistribution is ever
considered, the Microsoft Store and Minecraft Usage Guidelines should be
reviewed again before shipping.

## Technical feasibility

### Detection (read-only)

- Target package family names:
  - Release: `Microsoft.MinecraftUWP_8wekyb3d8bbwe`, application id `App`
    (AUMID `Microsoft.MinecraftUWP_8wekyb3d8bbwe!App`).
  - Preview (optional, later): `Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe`,
    application id `App`.
  - Education is a different product and is out of scope.
- Preferred implementation: the `windows` crate (target-gated to Windows)
  with `PackageManager::FindPackagesForUser` to read the installed package
  version, install location (if exposed) and package family name.
- A lighter fallback is reading package registration from the per-user AppModel
  registry/repository, but WinRT/package APIs are less brittle across updates.
- Avoid parsing PowerShell (`Get-AppxPackage`) output from the hot path: it is
  slow, localized and easy to break. If used at all, it is only a debug aid.
- The install location may be unreadable because of `WindowsApps` ACLs.
  Detection and launching must therefore not require reading game files.
- Minimum status fields fit the current `EditionStatus`:
  - `implemented = true` when the `bedrock` feature and target allow it.
  - `state = "ready"` when an installed Release package is found;
    `"not-installed"` (with install guidance) otherwise;
    `"coming-soon"` when compiled without the feature or on a non-Windows OS.
  - `version` = package version reported by Windows (for example `1.21.x.0`;
    this is the package version, not necessarily the in-game version).
  - Edition-specific fields such as `game_path` may be unavailable (ACL), so
    the UI must not depend on them. `mcVersion` is not reliably discoverable
    without reading package files.
  - Consider adding capability flags to `EditionStatus` (or a small
    `capabilities` object): `canLaunch`, `canInstall`, `canIsolate`,
    `canQuickPlay`, `canManageFiles`, `handlesAccounts`. That keeps the UI
    from growing more `edition === 'bedrock'` conditionals.

### Launching

- Windows activation is the supported path. Two implementation choices:
  - **MVP-safe:** spawn `explorer.exe shell:appsFolder\<AUMID>` with a constant,
    validated AUMID. It launches through the shell and inherits the Store
    package identity. The spawned `explorer.exe` exits immediately, so it is
    not the game process.
  - **Hardened:** call `IApplicationActivationManager::ActivateApplication` via
    COM from the `windows` crate. This returns a process id (PID) and has no
    shell process in the middle. Prefer this once the basic flow is proven.
- Do not pass arguments through the Store activation path. Launcher arguments
  such as `--name`, `--session-file`, `--width` or `--quickPlay*` are not part
  of the Store activation contract. Bedrock therefore gets no username, no
  session file, no resolution flags and no quick-play target from Lapis.
- `IApplicationActivationManager` activates an existing instance if the game
  is already running (it may not create a second process). Lapis should not
  claim to start a fresh isolated game every time.
- Running-state detection: after activation, poll for the process
  `Minecraft.Windows.exe` (for example through Toolhelp32/`sysinfo`) and keep
  the Play button in a "Running" state until that process exits, then emit the
  existing `lapis://game-exit` event. If the game was already running before
  activation, a short grace period is needed to avoid immediately reporting an
  instant exit. Do not kill the Store game when a launch task is cancelled or
  the Lapis window closes; killing a UWP game risks losing a world. That means
  `cancel_task` for Bedrock only cancels a *pre-activation* launch.

### Process abstraction in the launcher core

The current launch path returns a child-process handle (`GameProcess`) and
expects stdout/stderr/exit code. Bedrock needs a small abstraction:

- `LaunchHandle::Child(GameProcess)` for Java and Horizon (unchanged).
- `LaunchHandle::Activated { pid: Option<u32> }` for Bedrock, with an optional
  process watcher task that emits `game-exit` when the package process ends.
- `start`/`launch_with_session` in `service.rs` should branch on the edition
  before Java/Horizon-specific preparation. Bedrock skips install checks,
  Java/runtime resolution, session-file writing and argument building.
- `launch` in `BedrockEdition` never writes tokens or a session file. The
  `LaunchSession` argument is ignored.

### Instance and UI model

The existing UI assumes every instance is an isolated folder with tabs and a
Play button. For Bedrock, reuse the instance record as a **launch shortcut**:

- Creating a Bedrock instance (`edition = "bedrock"`) only stores name, icon,
  accent and group. It validates that Bedrock is installed (or explains how to
  install it from Microsoft Store) and skips `install_instance` work.
- The wizard gets a Bedrock pane mirroring the Horizon flow:
  - Not installed: a short guide ("Install Minecraft: Bedrock Edition from the
    Microsoft Store / Xbox app on Windows, then Recheck"), using the existing
    `list_editions` command and setup-pane component. No Store install call.
  - Ready: the normal Details step, Java fields hidden, summary says the
    installed Store app will be launched with its own Xbox account and worlds.
- Instance page for Bedrock:
  - Keep Overview (install/package version, note that worlds and account are
    shared with the installed game, Play button). Optionally a read-only
    "Open worlds folder" button.
  - Keep Settings only for shortcut metadata and "Remove shortcut" (never
    delete game data).
  - Hide Java/Horizon-only tabs: Mods, Resource packs, Worlds, Logs & console,
    Screenshots (unless a later read-only browser is explicitly added).
  - Quick play is hidden or disabled with an explanation.
- Home/Library show a Bedrock badge and the generic Play button. While the
  Store game is running the button reads "Running" and does not offer a kill
  action.

### Where the code goes

- `crates/launcher-core/src/editions/bedrock/` with:
  - `mod.rs`: constants, install status, platform dispatch, pure tests.
  - `windows.rs` (`#[cfg(windows)]`): package detection, activation, process
    watcher; no game-file writes.
  - `unsupported.rs` (or `cfg(not(windows))`): returns the platform/coming-soon
    status and a clear unsupported launch error.
- `crates/launcher-core/Cargo.toml`: `bedrock` feature already exists; add
  `[target.'cfg(windows)'.dependencies] windows = { ... }` gated by the feature
  if the feature can be checked in target dependencies. Keep default features
  unchanged until the integration passes manual smoke testing.
- `editions/mod.rs`: register `BedrockEdition` under `feature = "bedrock"`;
  report `implemented` and capability fields; update the feature-off status.
- `service.rs`: skip Java/Horizon setup for `bedrock` in `create_instance`,
  `install_instance`, `launch_with_session`, `game_dir`/`open_folder` (never
  point "Open game folder" at the protected WindowsApps package) and instance
  validation.
- `src-tauri`: likely no new command; reuse `list_editions`, `create_instance`,
  `launch_instance`, `list_instances`. If launch returns a detached handle,
  task/event plumbing in `src-tauri/src/state.rs` and `events.rs` needs to
  know there is no child to kill.
- `ui/`: use status/capabilities from the catalog; extend the wizard's
  details and setup panes, the instance tab gating, and the mock backend
  (`ui/src/lib/mock/mock.ts`) with an installed-Bedrock fixture for tests and
  screenshots.

## Milestones

### Phase 0 — Decisions and schema (small)

- Add capability fields to `EditionStatus`/UI types if the UI would otherwise
  need many edition-id checks, and document states (`unsupported` on non-Windows
  vs `not-installed`).
- Decide the `LaunchHandle`/detached-process shape before touching the UI.
- Keep `bedrock` Cargo feature off by default.

Acceptance: existing Java/Horizon tests and UI unchanged; compile on all three
desktop OSes.

### Phase 1 — Detection and catalog (no launching)

- Implement Windows detection and status in `editions/bedrock`; pure tests for
  status mapping and fixture-based package metadata.
- Expose Bedrock as `implemented` when the feature is enabled on Windows:
  `ready` for an installed package, `not-installed` otherwise, `coming-soon`
  or `unsupported` elsewhere.
- Wizard setup pane for not-installed with `Open Microsoft Store`? (If a link
  is added, route it through `open_external`/Store URI policy deliberately; do
  not add an unvetted URL.) Recheck uses `list_editions`.
- Mock backend gets a ready/not-installed Bedrock fixture behind a test hook so
  screenshots can cover both states.

Acceptance: on a machine with Minecraft for Windows installed, Lapis reports
ready with the package version; on a machine without it, Lapis reports the
setup instructions and never tries to install anything. Non-Windows builds
compile and keep showing an honest unsupported/coming-soon state.

### Phase 2 — Launch and lifecycle

- Implement activation (start with the `explorer.exe` AppsFolder activation,
  then harden with `IApplicationActivationManager`).
- Add the detached launch handle and process watcher; emit task and game-exit
  events; keep cancel semantics safe (no kill after activation).
- Verify launching when the game is already running, when the package was
  updated, and after reboot/sign-out. Check that no shell window stays open.

Acceptance: Play on a Bedrock shortcut opens the installed game; the button
returns to Play after the game exits; closing Lapis or cancelling never kills a
running world.

### Phase 3 — Wizard and instance UI

- Bedrock details step with name/icon/accent/group; skip Java fields,
  memory, loaders, Java/Modrinth flows.
- Instance page hides Java/Horizon-only tabs; Settings only manages shortcut
  metadata and removal. No game data is deleted or edited.
- Add the exact disclaimer/limitations note on the Bedrock pane ("Runs from
  your installed Microsoft Store copy. Worlds and Xbox sign-in are shared with
  the game.").
- Update mock data, unit tests, SMOKE_TEST.md and screenshots
  (`create-bedrock-ready.png`, etc.).

Acceptance: UI is coherent with Java/Horizon, keyboard/focus behavior works,
and mock tests cover ready and not-installed states.

### Phase 4 — Optional follow-ups (only if justified)

- Read-only "Open worlds folder" / world list (no writes).
- Store/installation repair guidance (open Microsoft Store page or Xbox app).
- Preview package selection, localization, and a CI smoke job that only
  compiles/tests detection on Windows (no Store game in CI).

## Test plan

- **Rust unit tests (all platforms):** status/capability mapping; feature-off
  catalog stays `coming-soon`; platform dispatch returns unsupported off
  Windows; parsing/validation of package metadata; no calls to Java/runtime,
  Modrinth or token/session code from the Bedrock path.
- **Windows-only tests:** detection against a real install (manual or ignored
  integration test); activation is manual — unit tests never launch the game.
- **Frontend vitest/svelte-check:** wizard renders setup/ready/coming-soon
  panes from the catalog; Bedrock instance hides Java-only tabs; mock mode
  creates and launches a Bedrock shortcut.
- **Manual smoke matrix (see SMOKE_TEST.md):**
  - Windows 10/11 with Store Release installed; not installed; Preview;
    already running; running on a secondary Windows user; Game Pass install;
    ARM64 if supported.
  - No network, signed out of Xbox in the game, signed in.
  - Close Lapis while Bedrock is running; cancel before activation.
  - macOS and Linux build/run check (no Bedrock launch; clear message).

## Risks and open questions

- **Store package APIs change.** Package family names and activation behavior
  are controlled by Microsoft; keep all Windows specifics in one module and
  treat detection failures as `not-installed`/error states, never crashes.
- **`explorer.exe` activation is simple but indirect.** If it proves flaky,
  the `IApplicationActivationManager` path is the fallback; both are user-
  initiated activation, not Store bypass.
- **No stdout/exit handle.** The process watcher is best-effort; if it cannot
  find the process, fall back to showing "Launched" and returning to Play
  without claiming the game exited.
- **No per-instance data.** Users expecting separate worlds or mods from a
  Bedrock shortcut must be told clearly that Bedrock uses its own single data
  folder and sign-in. If true isolation is requested later, it is a design
  project of its own and may conflict with how Store packages sandbox data.
- **No automatic install.** The setup pane must make the Store/Xbox app step
  clear; Lapis cannot fix a missing purchase or broken Store installation.
- **Feature flag / default.** Keep `bedrock` off by default in
  `src-tauri/Cargo.toml` until Phase 3 is signed off, so release builds do not
  advertise a half-working edition.

## Decision summary

Adopt a **Windows-only, launch-only, read-only-detection** Bedrock integration
behind the existing `bedrock` feature. It fits the edition catalog and wizard
with a small capability extension and a detached launch handle, requires no
new WebView capabilities, tokens, downloads or bundled assets, and gives
Windows users a single place to start their installed game without pretending
Lapis can manage, isolate or authenticate a Store package.
