# Changelog

Notable changes to Lapis Launcher. This project follows [Keep a Changelog](https://keepachangelog.com/) and [Semantic Versioning](https://semver.org/). The current release is an **alpha**.

## [0.1.0] - 2026-12-22

First public alpha release.

### Added

- Java Edition instances with isolated game directories and Fabric, Quilt, NeoForge and Forge support.
- Microsoft device-code sign-in, with tokens kept in the OS keychain (or an encrypted file when no keychain is available).
- Offline accounts behind the ownership gate, with the standard `OfflinePlayer:<name>` UUID scheme.
- Automatic Java detection and per-version runtime downloads.
- Modrinth browsing and installation of mods, resource packs, shaders and modpacks.
- Instance tools: import/export, worlds, screenshots, logs, live console and crash analysis.
- Horizon edition: direct launch of an existing prepared Horizon install as `horizon-client`.
- Bedrock Edition on Windows: launch-only shortcut for the installed Microsoft Store package, with no Lapis account required.
- Four themes (Lapis, Midnight, Ember, Daylight), accent colours, and Full/Reduced/Off motion settings.
- Browser mock mode (`VITE_MOCK=1`) for trying the whole UI without a backend.

### Notes

- Alpha: a full Java launch with a real Microsoft sign-in has not been verified end to end yet.
- The Windows executable is unsigned; Windows SmartScreen may warn.
- Lapis cannot install, patch or sign in to Bedrock. Ownership and trial limits are handled by Minecraft and the Microsoft account.
