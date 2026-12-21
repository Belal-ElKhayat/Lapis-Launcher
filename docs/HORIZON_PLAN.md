# Horizon edition: findings and plan

Status: planned, not implemented. Horizon and Bedrock currently appear in the UI as
"coming soon" (create wizard edition picker).

## What Horizon is

- **Horizon** is Minecraft 26.4.1 rewritten from scratch in Rust by the Horizon Team
  (<https://github.com/horizon-rust/horizon>, <https://playhorizon.dev>).
- Licence: **GNU LGPL v3 or later** for Horizon's own code (older merged code stays MIT).
  The original brief said MIT; use LGPL in any future notices.
- It ships **no Minecraft files**. It needs your own Java Edition install: install
  version 26.4.1 and start it once, then Horizon builds its resources from that.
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

## Implementation plan (after research)

1. **Detection** (`editions/horizon.rs` behind the `horizon` cargo feature):
   locate an existing Horizon install and the game executable; return versions through
   the `Edition` trait. Report a friendly "install Horizon once" state when missing.
2. **Launch**: build arguments from the detected install, reuse the existing Microsoft
   account session (Horizon requires an account that owns Java), spawn the game, stream
   stdout/stderr into the console view, report exit codes.
3. **Resources**: if the one-time resource build can be invoked headlessly, run it as a
   cancellable task with progress; otherwise detect the "not built yet" state and point
   the user at the one-time Horizon launcher setup.
4. **UI**: flip the Horizon card from "coming soon" to available when the backend says
   so; add Horizon-specific tabs (no Java memory/loader settings, no Modrinth), edition
   badges and wizard fields (existing Java install picker).
5. **Tests**: fixtures for install layout and argument building; a fake game executable
   for the process tests; manual smoke test on the user's machine.

## Risks

- Horizon is a moving target; its internal launch path is not a public contract.
- LGPL: do not commit Horizon binaries to this repository. Local binaries stay ignored
  (`.gitignore` already excludes `horizon-launcher-*.zip` and `horizon-*.exe`).
- We must not execute downloaded binaries during development. The user runs the Horizon
  launcher; we only inspect its files and source.
