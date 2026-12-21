# Smoke test

Two parts: **A** runs in a browser with fake data and no Java (about 5 minutes). **B** runs the desktop app with the real backend and needs Java plus network access.

## A. Mock mode (no Java, no sign-in)

```bash
cd ui
npm install
npm run mock
```

Open <http://localhost:1420>. Check each item:

| # | Step | Expected |
| --- | --- | --- |
| A1 | Watch the first load | Splash with the gem, title, loading bar; "Demo data · VITE_MOCK=1" note; splash fades out into Home |
| A2 | Home | Welcome with `LapisPlayer`, "Continue Playing" hero for Fabulous World, Play button, "Jump back in" row, "At a glance" numbers, accounts card |
| A3 | Click Play on the hero | Button enters busy state, task center shows "Launching Fabulous World" with progress; button shows Running when done |
| A4 | Sidebar → Tasks | Drawer opens with the launch task; "Open console" jumps to the instance console |
| A5 | Library | 7 instances; search "neo" leaves only NeoForge Lab; filters (Favorites, Modded, Survival, Vanilla) work; grid/list toggle works |
| A6 | Open Fabulous World | Instance page with tabs; Overview shows Quick play, About, Details, Group, Tags; Play button in the header |
| A7 | Instance tabs | Mods (7 items, search, enable/disable switch, remove), Resource packs, Worlds, Screenshots, Logs & console, Settings (memory, resolution, Java, quick play) all render without errors |
| A8 | Create wizard | Pick version and loader, set name and folder, finish; the new instance opens or appears in Library |
| A9 | Discover | Mods list with Filters, version/loader/category, sort; switch to Resource packs and Shaders; click a card → project drawer with description, versions and Install |
| A10 | Discover → Install on an instance | Button changes to Installing, toast confirms, mods tab shows the new mod (mods) or pack (resource packs/shaders) |
| A11 | Accounts → Add offline account | Dialog shows the 4 offline warnings; Add button is disabled until the "I understand" switch is on; username validation rejects short names and bad characters |
| A12 | Accounts → Microsoft sign-in | Dialog with code `K7Q9-XP2M`; in mock mode it completes and adds "CraftedByAlex" |
| A13 | Settings → each section | General, Appearance, Java, Downloads, Paths, Advanced, About all show their content; theme buttons switch Lapis / Midnight / Ember / Daylight instantly |
| A14 | Appearance → Animations | Full, Reduced, Off; Off removes transitions; Reduced shows shorter ones; a demo row shows the difference |
| A15 | Keyboard | Tab through the sidebar and a dialog; Escape closes dialogs, drawers and the task panel |
| A16 | Deep links | `#/settings?section=about` opens the About section directly; `#/instance/inst-fabulous?tab=mods` opens the Mods tab |
| A17 | Browser console | No errors or uncaught exceptions |

## B. Desktop app (real backend)

Prerequisites: Java 17 or 21 installed (or allow the launcher to download one), network access, and for sign-in a client ID in `LAPIS_MS_CLIENT_ID`.

```bash
# from the repository root, so Tauri finds src-tauri/tauri.conf.json
ui/node_modules/.bin/tauri dev          # bash, macOS, Linux
.\ui\node_modules\.bin\tauri.cmd dev    # Windows PowerShell
```

| # | Step | Expected |
| --- | --- | --- |
| B1 | First start | Native window "Lapis Launcher" opens with splash and Home; demo note is absent |
| B2 | Settings → Paths | Shows real data directory paths; they exist on disk (`lapis.db`, `instances`, `shared`, `runtimes`) |
| B3 | Accounts → Add Microsoft account | Device code and link are shown; after sign-in the account appears with "Owns Minecraft" |
| B4 | Restart the app | The Microsoft account is still present (tokens came from keychain or encrypted file) |
| B5 | Accounts → Add offline account | Now unlocked; add `Tester`; account shows UUID `OfflinePlayer:`-based v3 UUID |
| B6 | Create → Vanilla 1.21.1 | Instance is created; Play downloads Java (if needed), libraries, assets and client, then the game window opens |
| B7 | Play running instance | Console tab shows game output; Task center shows Running with PID; closing the game reports exit |
| B8 | Create → Fabric 1.21.1 | Loader installs; launch shows the Fabric loader in game |
| B9 | Discover → install a mod | Real download from Modrinth; toast; file appears in instance `mods/` |
| B10 | Instance → Export, then Import | Zip export succeeds; importing makes a second instance with the same worlds and mods |
| B11 | Kill the game from the task center | Game process ends; task marked cancelled/killed |
| B12 | Close the window while a download runs | Tasks are cancelled; no orphan process remains |
