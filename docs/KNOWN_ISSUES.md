# Known issues

## Limitations in this build

1. **Not verified against live services on the build machine.** The machine used to build this had no Java runtime and no Microsoft client ID. These flows are implemented and unit-tested with fixtures, but have not been run end-to-end here: real game launch, live Mojang file downloads, live Modrinth downloads, Forge/NeoForge installers, Microsoft sign-in and OS keychain storage. Use [SMOKE_TEST.md](SMOKE_TEST.md) to check them.

2. **Microsoft sign-in needs an Azure client ID.** Without `LAPIS_MS_CLIENT_ID` (or `ms_client_id` in `config.local.toml`) the sign-in button shows a setup message and offline accounts stay locked. This is by design; see `docs/DECISIONS.md` D18.

3. **Settings → General: snapshots** only affect the version picker display filter; snapshot installs are not offered in the Create wizard yet.

4. **English only.** The i18n module is in place, but only `en.ts` exists.

5. **Horizon requires the user's own prepared install.** Lapis does not download or install Horizon; it detects `horizon-client` under the Horizon launcher's `versions/<tag>` folder and needs the resources marker produced by Horizon's one-time preparation. If that is missing the wizard shows setup instructions. Horizon instances currently share one Horizon game home (no per-instance isolation), fullscreen stays in Horizon's own options, Realms quick play is not supported, and Horizon's native mod format is not managed by Lapis.

6. **Bedrock is launch-only and Windows-only.** Lapis does not install, download or sign in to Bedrock. It detects the installed Microsoft Store package and activates it; the game keeps its own Xbox account, worlds and data folder, so Bedrock shortcuts are not isolated and have no quick play, mod or log management. Stopping a running Bedrock game from Lapis is deliberately disabled (close it in the game to avoid losing a world). See [BEDROCK_PLAN.md](BEDROCK_PLAN.md).

7. **Edit fields for some instance settings save on blur or Enter.** Clicking away is needed before the value is persisted in a few places (About box, group, tags).

8. **Forge and NeoForge installers require Java on the machine** to run the official installer jar. The launcher does not bundle a JRE for the installer step.

9. **Portable builds need `WebView2Loader.dll` beside the executable.** On the Windows GNU toolchain the WebView2 loader is linked dynamically, so moving only `lapis-launcher.exe` to another machine fails with "WebView2Loader.dll was not found". The release zip includes the DLL; keep both files together. The WebView2 Runtime itself must also be installed (it ships with Windows 11 and most Windows 10 systems).

## Warnings that do not affect behaviour

- `svelte-check` reports deprecation warnings for `class:` directives and `{@const}` tags (Svelte 5.63 marks them deprecated in favour of `class` expressions). There are zero errors.
- `vite build` prints the same Svelte deprecation notices while compiling. The build succeeds.
- ESLint rule `svelte/valid-compile` is disabled because it reports those deprecations as errors (see `docs/DECISIONS.md` D10).
- The main JS bundle is about 700 kB (about 140 kB gzip). Code splitting has not been added.
- On the Windows GNU toolchain the linker prints `.rsrc merge failure: multiple non-default manifests` while linking the Tauri binary. The binary is produced and runs; the warning comes from Tauri's resource embedding.

## Cosmetic

- Extra `src-tauri/icons/android`, `src-tauri/icons/ios` folders and Windows store logos remain from icon generation; they are unused by the desktop bundle.

## Reporting

Please open an issue at <https://github.com/Belal-ElKhayat/Lapis-Launcher/issues> with the OS, launcher version, steps to reproduce and any relevant log lines. Do not paste tokens or account credentials.
