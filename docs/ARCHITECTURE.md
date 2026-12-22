# Architecture

Lapis Launcher is split into three layers. The UI never talks to the file system, the network or game processes directly. It calls Tauri commands; the commands call one Rust library.

```mermaid
flowchart LR
    subgraph UI["ui/ — Svelte 5 + TypeScript"]
        Screens["Screens\nHome · Library · Instance · Create · Discover · Accounts · Settings"]
        Stores["Stores\nrouter · app · toasts"]
        Api["Domain API modules\naccounts · instances · modrinth · system"]
        Mock["Mock backend\n(VITE_MOCK=1)"]
        Screens --> Stores
        Screens --> Api
        Api -. "mock mode" .-> Mock
    end

    subgraph Tauri["src-tauri/ — thin Tauri 2 shell"]
        Commands["commands.rs\nTauri commands"]
        Events["events.rs\nlapis://progress · console · game-exit · task · data-changed"]
        State["state.rs\nAppState · TaskRegistry · cancel tokens"]
        Shell["lib.rs\nwindow, plugins, close handling"]
        Commands --- State
        Events --- State
    end

    subgraph Core["crates/launcher-core/ — zero-UI Rust library"]
        Service["Launcher service facade"]
        Accounts["accounts\nMicrosoft device code · offline accounts · keyring"]
        Versions["versions\nMojang / Fabric / Quilt / NeoForge / Forge metadata"]
        Downloads["download\nhash-verified queue · archive extraction"]
        Loaders["loaders\ninstall + launch arguments"]
        Java["java\nruntime detection · Adoptium download"]
        Instances["instances\nSQLite metadata · instance folders"]
        Modrinth["modrinth\nsearch, project, version, install"]
        Launch["launch\nprocess spawn, log streaming, exit"]
        Editions["editions\nEdition trait · Java · Horizon (direct launch) · Bedrock stub"]
        Service --> Accounts & Versions & Downloads & Loaders & Java & Instances & Modrinth & Launch & Editions
    end

    Api -- "invoke()" --> Commands
    Events -- "listen()" --> Api
    Commands --> Service
    Service --> DB[("SQLite\nlapis.db")]
    Service --> FS[("Data dirs\ninstances · shared · runtimes")]
    Accounts --> Keychain[("OS keychain or encrypted file")]
    Downloads --> Net(("Mojang · Fabric · NeoForge\nAdoptium · Modrinth"))
    Modrinth --> Net
```

## Responsibilities

### `crates/launcher-core`

- **`service.rs`** — the `Launcher` facade. It owns the paths, the database and every subsystem. All heavier work lives here so it can be tested without Tauri.
- **`accounts/`** — Microsoft device-code flow, Xbox Live and Minecraft authentication, account storage. Refresh and access tokens go to the keyring; if the keyring is unavailable, they are sealed with XChaCha20-Poly1305 in a local file. Tokens are never logged. Offline accounts require an "owns Minecraft" flag from a verified Microsoft account.
- **`versions/`** — version manifests, loader metadata and version ids.
- **`download/`** — a concurrent download queue with SHA-1/SHA-256 checks and safe zip extraction (path traversal and symlink checks).
- **`loaders/`** — Fabric, Quilt, NeoForge and Forge installation and their launch arguments.
- **`java/`** — runtime discovery plus download of the required Java version.
- **`instances/`** — instance records in SQLite, isolated folders, zip import/export, worlds, screenshots, mods, resource packs.
- **`modrinth/`** — Modrinth API models and installation of projects into an instance.
- **`launch/`** — builds the JVM command line, spawns the game, streams output and reports exit.
- **`editions/`** — the `Edition` trait and structured edition catalog. `JavaEdition` is fully wired. `HorizonEdition` detects an installed, prepared Horizon game under `horizon-launcher/versions/<tag>` and launches `horizon-client` directly (own args, optional short-lived session file, shared game home); see [HORIZON_PLAN.md](HORIZON_PLAN.md). `BedrockEdition` detects the Microsoft Store package through the per-user package registry and activates it by AUMID on Windows (launch-only, no arguments or account handling); see [BEDROCK_PLAN.md](BEDROCK_PLAN.md).
- **`paths.rs`** — data directories. If a `portable` file sits next to the executable, data lives in `./data`; otherwise the OS app-data directories are used.
- **`brand.rs`** — the product name, version and disclaimer in one place.

### `src-tauri`

- Registers commands in `lib.rs`, keeps shared state in `state.rs`.
- Long tasks (install, launch, mod install, import/export) register in the `TaskRegistry` with a cancellation token. Cancelling a task stops its work; cancelling a launch kills the game process.
- Emits events on the `lapis://` channels for progress, console output, game exit, task changes and data changes. The UI refreshes affected views on `data-changed`.
- External links go through `open_external`, which only accepts HTTPS URLs on an allow-list (Microsoft, Minecraft, Modrinth, GitHub, playhorizon.dev). `open_data_file` only opens paths inside the data directory.
- On window close, running tasks are cancelled and the game process is terminated.

### `ui/`

- **Screens** map one-to-one to hash routes: `#/home`, `#/library`, `#/instance/<id>?tab=…`, `#/create`, `#/discover`, `#/accounts`, `#/settings?section=…`.
- **API modules** (`lib/api/*.ts`) wrap each Tauri command with typed arguments and camelCase conversions.
- **Mock backend** (`lib/mock/mock.ts`) implements the same commands and events in memory, with fake instances, accounts, Modrinth results and download progress. `VITE_MOCK=1` switches `lib/api/ipc.ts` to it.
- **i18n** — all visible strings come from `lib/i18n/en.ts`.

## Security model

```mermaid
flowchart TB
    Webview["WebView\nstrict CSP: no remote scripts, allow-list images"] -->|"Tauri commands only"| Host["Rust host process"]
    Host -->|"HTTPS, verified hashes"| CDN["Mojang / Modrinth / Adoptium"]
    Host -->|"allow-list"| Browser["System browser via open_external"]
    Host --> Secrets["Keychain / encrypted file\nnever logged"]
    Host --> Archive["Zip extraction\nsanitized paths"]
```

- Strict Content Security Policy in `tauri.conf.json`.
- No secrets in the database, logs, front end or repository.
- Every downloaded file that has a known hash is verified before use.
- Zip extraction rejects absolute paths, `..` components and unsafe symlinks.
- Capabilities grant only the default core permissions plus file dialogs.

## Data flow: launching a game

```mermaid
sequenceDiagram
    participant U as User
    participant UI as Svelte UI
    participant T as Tauri command
    participant C as launcher-core
    participant G as Game process

    U->>UI: Click Play
    UI->>T: launch_instance(id)
    alt Java edition
        T->>C: install missing files, resolve Java, build JVM args
    else Horizon edition
        T->>C: detect prepared horizon-client, build native args (no downloads)
    end
    C-->>T: progress / console events
    T-->>UI: lapis://progress, lapis://console, lapis://task
    C->>G: spawn
    T-->>UI: task done with pid
    G-->>C: stdout/stderr lines
    C-->>T: log events
    T-->>UI: lapis://game-exit (code)
    UI->>UI: show crash dialog on non-zero exit
```

## Data locations

| OS | Default data directory |
| --- | --- |
| Windows | `%APPDATA%\dev\LapisLauncher\LapisLauncher\data` |
| macOS | `~/Library/Application Support/dev.LapisLauncher.LapisLauncher` (config and data per `directories`) |
| Linux | `~/.local/share/lapislauncher` (XDG data dir) |

Portable mode: create an empty file named `portable` next to the executable. Data then lives in `./data`, with `config`, `cache` and `lapis.db` inside it. The Settings → Paths screen shows the exact paths in use.
