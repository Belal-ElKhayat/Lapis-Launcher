# Horizon edition: findings and plan

Status: **implemented** (2026-12-22). Lapis detects the user's prepared Horizon
install and starts `horizon-client` directly, without opening the Horizon launcher.
Bedrock has its own launch-only Windows integration; see [BEDROCK_PLAN.md](BEDROCK_PLAN.md).

## What Horizon is

- **Horizon** is Minecraft rewritten in Rust by the Horizon Team
  (<https://github.com/horizon-rust/horizon>, <https://playhorizon.dev>). The current
  install target is **Minecraft 26.3**, read from `research-lock.json` →
  `minecraft.version`.
- Licence: **GNU LGPL v3 or later** for Horizon's own code (older merged code stays MIT).
  The original brief said MIT; use LGPL in any future notices.
- It ships **no Minecraft files**. It needs your own Java Edition install: install
  the matching Java version and start it once, then Horizon prepares its resources.
- It has its **own mod system** and shader packs, not Java mods, and its own launcher
  and CLI.
- Platforms: Windows x64/ARM64, macOS 12+, Linux x86-64.

## Why the provided zip is not enough

`horizon-launcher-windows-x64.zip` contains exactly one file:
`horizon-launcher.exe` (28 MB). That is the **launcher**, not the game.

The recent GitHub releases are split into Launcher, Nightly and Mod SDK builds; the
latest 40 releases contained **0 standalone Horizon game builds** (the releases page
shows a "Horizon 0" tab). The launcher is what installs, updates and starts the game,
so there is no game executable to simply drop next to `lapis-launcher.exe`.

## What already exists on this machine

A search of `%APPDATA%` found a Horizon launcher install with game versions already
downloaded:

```
%APPDATA%\horizon-launcher\versions\v0.2.97\
  horizon-client.exe    (70.8 MB, the game)
  horizon-ctl.exe       (terminal/script control: launch, state, mcp)
  horizon-prepare.exe   (one-time resource preparation)
  horizon-server.exe
  PLAY.txt              (documents the workflow)
%APPDATA%\horizon\      game data: saves, options.txt, logs, .horizon-cache,
                        horizon-player.txt, horizon-graphics.txt
```

Older version `v0.2.48` is also installed. The launcher keeps `settings.json`,
`linked-minecraft`, `minecraft` and `server-jars` under
`%APPDATA%\horizon-launcher`.

`PLAY.txt` states the manual contract:

- first prepare: `horizon-prepare --prepare --server-jar PATH/TO/server.jar`
  (needs Minecraft Java 26.3 played once and a Java 25 runtime), then optionally
  `horizon-prepare sounds`;
- play: run `horizon-client` / `horizon-client.exe` (`--help` lists the options);
- scripting: `horizon-ctl launch --world Test --wait`, `horizon-ctl state`,
  `horizon-ctl help`; `horizon-ctl mcp` is an MCP server for agents;
- server: `horizon-server --dir my-server init|start|status|...`.

So the game can be launched without the Horizon launcher UI. The integration target
is `horizon-client.exe` directly, with `horizon-ctl` as the automation/state layer.

## Goal

Lapis Launcher should start **Rust Minecraft (Horizon)** directly, without the Horizon
launcher window. Where the game binary comes from is the open question.

## Options

| # | Approach | Pros | Cons |
| --- | --- | --- | --- |
| A | User installs Horizon once with its launcher; Lapis detects the installed game executable and launches it directly | No Horizon launcher at play time, matches the goal | Needs the user to install once; depends on Horizon's game arguments and data layout |
| B | Lapis invokes `horizon-launcher.exe` headlessly (CLI/API) | Supported entry point | Still runs the Horizon launcher process; the user explicitly does not want that |
| C | Build Horizon from source and ship the game binary | Full control | Huge, licence and asset implications, resource build still needs the user's Java copy |

Recommendation for tomorrow: **A** is confirmed viable by `PLAY.txt`; use the
installed `horizon-client.exe` (newest version folder with an `.installed` marker).
Use `horizon-ctl` for state/automation if its output is machine-readable, and keep
the Horizon launcher out of the Play path.

## Research tasks (first, read-only)

1. Read the Horizon repository's `launcher/` crate, `docs/native-client.md`,
   `docs/README.md` and the Launcher API docs (<https://playhorizon.dev/docs/api/launcher>).
2. Find, from source and the documented CLIs rather than by running binaries:
   - `horizon-client --help` options (user can run this and paste the output),
   - `horizon-ctl help` commands and whether `state` prints JSON,
   - the CLI arguments for game directory, world, account/session and graphics options,
   - how accounts work (`horizon\horizon-player.txt` holds only a player name; check
     how the client authenticates and never read or log tokens),
   - how the resource build is triggered and detected (`.horizon-cache`),
   - which folder wins when several versions are installed.
3. Decide which of the two processes (`horizon-launcher` vs the game) is the long-term
   integration target.

## Implemented

- [x] **Detection** (`editions/horizon.rs`, `horizon` feature on by default): scans
  `<launcher home>/versions/<tag>`, requires `.installed` + `horizon-client[.exe]`,
  numeric version ordering, `research-lock.json` Minecraft version (fallback `26.3`),
  prepared-resources marker `<version>/.local/horizon-client/<mc>/horizon-resources.json`.
  Picks the newest prepared install; reports ready / needs-setup / not-installed.
- [x] **Launch** (`service.rs`, `launch/process.rs`): spawns `horizon-client` directly
  with `--resources`, `--name`, optional `--width/--height`, quick-play
  singleplayer/multiplayer (Realms rejected), and a short-lived `--session-file` for
  Microsoft accounts only (private perms, removed on spawn failure or after 120 s).
  Offline accounts pass `--name` only. cwd and `HORIZON_HOME` point at the Horizon
  game home; stdout/stderr stream to the console and exit codes go through the crash
  analysis path.
- [x] **Resources**: not built by Lapis. The readiness check requires the marker written
  by Horizon's own one-time preparation and points the user at the Horizon launcher
  when it is missing.
- [x] **Instances**: Horizon instances force Vanilla, use the detected Minecraft
  version, skip Java downloads and resolve saves/logs/crash reports/files through the
  shared Horizon game home.
- [x] **UI**: edition cards come from the structured backend catalog and show Ready /
  Setup needed / Coming soon / Experimental badges. A ready Horizon goes straight to
  the Details step with detected install paths and creates without a Java install;
  Java-only memory/preset/loader fields and instance tabs (Mods, Modrinth, memory/JVM)
  are hidden. Settings lists edition states; Horizon instances show Horizon metadata.
- [x] **Mock + screenshots**: mock catalog marks Horizon ready (v0.2.97, Minecraft
  26.3), simulates a direct Horizon launch, and ships a mock Horizon instance.
  `create-horizon.png` captures the ready Details step; `create-bedrock.png` captures
  Bedrock's coming-soon pane.
- [x] **Setup guide**: the wizard's setup-needed pane walks through the four steps
  (own and open Java Edition, run the Horizon launcher, press Play once, press
  Recheck), opens <https://playhorizon.dev> through the `open_external` allow-list,
  and re-scans editions via `list_editions` without restarting Lapis. A written
  guide lives in [HORIZON_SETUP.md](HORIZON_SETUP.md).
- [x] **Tests**: unit tests for detection, numeric ordering, fallback, readiness,
  session-file shape/permissions and argument building; catalog tests; service smoke
  test against the local v0.2.97 install launched `horizon-client.exe` directly and
  rendered its first frame.

## Known Horizon limits

- `--fullscreen` is not passed yet; set fullscreen in Horizon's own options.
- All Horizon instances share one Horizon game home (no per-instance isolation yet).
- Horizon's native mod format is not managed by Lapis; Modrinth stays Java-only.
- Realms quick play is rejected.

## Risks

- Horizon is a moving target; its internal launch path is not a public contract.
- LGPL: do not commit Horizon binaries to this repository. Local binaries stay ignored
  (`.gitignore` already excludes `horizon-launcher-*.zip` and `horizon-*.exe`).
- We must not execute downloaded binaries during development. The user runs the Horizon
  launcher; we only inspect its files and source.
