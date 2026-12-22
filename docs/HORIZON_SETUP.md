# Setting up Horizon for Lapis Launcher

Horizon is a separate fan project that rewrites Minecraft: Java Edition in Rust.
Lapis does **not** bundle, download or redistribute Horizon. It only detects a
Horizon install you prepared with the Horizon launcher, and then starts the game
executable (`horizon-client`) directly. The Horizon launcher does not need to be
open while you play.

If this is your first time, follow the steps below once. After that, creating and
playing Horizon instances in Lapis takes one click.

## Before you start

- You need your own copy of **Minecraft: Java Edition** installed and started at
  least once in the Minecraft launcher. Horizon prepares its resources from those
  files and ships no Minecraft assets of its own.
- Horizon currently targets **Minecraft 26.3** (Lapis reads the exact version from
  the installed Horizon build).
- Horizon prepares its resources with **Java 25**. If Horizon asks for Java while
  preparing, install Java 25 and run the Horizon launcher again.
- Horizon supports Windows (x64/ARM64), macOS 12+ and Linux (x86-64).

## One-time setup

1. **Open the Horizon launcher download page:** <https://playhorizon.dev>.
   In Lapis, the Horizon setup screen also has an **Open playhorizon.dev** button.
2. **Download and run the Horizon launcher.**
3. **Press Play once in the Horizon launcher.** The first run downloads the
   Horizon game build and prepares its resources from your Minecraft: Java Edition
   files. Wait until the game window opens, then you can close both the game and
   the Horizon launcher. Preparation can take a few minutes the first time.
4. **Open Lapis Launcher and go to New Instance.**
5. **Select Horizon in the edition strip.** If the card says *Setup needed*, press
   **Recheck** on the Horizon setup screen after step 3 is finished.
6. Once Horizon shows **Ready**, create the instance. Lapis skips Java downloads
   and uses the detected Minecraft version. Press **Play** to start
   `horizon-client` directly.

The Horizon launcher can stay closed from then on. Lapis never launches it.

## What Lapis looks for

By default on Windows, Lapis checks:

```text
%APPDATA%\horizon-launcher\versions\<tag>\
  .installed
  horizon-client.exe
  research-lock.json
  .local\horizon-client\<minecraft version>\horizon-resources.json
```

- A build counts as installed when `.installed` and `horizon-client(.exe)` exist.
- A build counts as ready when `horizon-resources.json` exists in the matching
  `.local\horizon-client\<version>\` folder.
- When several builds are installed, Lapis picks the newest **prepared** build.
- Game data (saves, logs, screenshots, options, crash reports) stays in
  `%APPDATA%\horizon\`.

Advanced users can override the locations before starting Lapis:

| Variable | Purpose | Default (Windows) |
| --- | --- | --- |
| `HORIZON_LAUNCHER_HOME` | Folder containing Horizon's `versions\<tag>` installs | `%APPDATA%\horizon-launcher` |
| `HORIZON_HOME` | Horizon game data folder | `%APPDATA%\horizon` |

## Troubleshooting

| What you see | What to do |
| --- | --- |
| Horizon card says **Setup needed** and an installed version is listed | Open the Horizon launcher, press Play once so it prepares the resources, close it, then press **Recheck** in Lapis. |
| Horizon card says **Setup needed** with no version listed | Horizon is not in the folder Lapis checks. Install it with the Horizon launcher. If you moved or customised the install folder, set `HORIZON_LAUNCHER_HOME`. |
| The Horizon launcher is not installed on this PC | Lapis cannot download Horizon. Install it once from <https://playhorizon.dev>, press Play, then come back. |
| Resources exist but the game build is old | Lapis uses the newest prepared build. Let the Horizon launcher update and press Play once in it to prepare the new version. |
| No Microsoft sign-in / offline account | Horizon receives only `--name` for offline accounts. Microsoft accounts pass a short-lived `--session-file`; the token is never written to logs. |

## Good to know

- Lapis does not manage Horizon's native mods or shader packs yet; Modrinth mods
  remain Java-only.
- Realms quick play is rejected with a clear error. Singleplayer and multiplayer
  quick play work.
- All Horizon instances currently share one game home (`%APPDATA%\horizon`).
- Horizon is LGPL-3.0-or-later. No Horizon binaries are included in this
  repository; the user installs them through the Horizon project.
