<div align="center">
  <img src="static/logo.png" alt="LuxMC Launcher" width="84" />
  <h1>LuxMC Launcher <code>v4.3.3</code></h1>
  <p><a href="README.md">Português</a> | <strong>English</strong> | <a href="README.es.md">Español</a></p>
  <p>
    <a href="https://github.com/predabr/luxmc/releases/latest"><img src="https://img.shields.io/github/v/release/predabr/luxmc?color=c9a227&label=release" alt="Latest release" /></a>
    <a href="https://github.com/predabr/luxmc/releases"><img src="https://img.shields.io/github/downloads/predabr/luxmc/total?color=c9a227&label=downloads" alt="Downloads" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Luxmc%202.0%20source--available-c9a227" alt="License: Luxmc 2.0 source-available" /></a>
  </p>
</div>

Free, source-available Minecraft launcher for **Windows, Linux, and macOS**, built with **Rust + Tauri 2** and **Svelte 5 + TypeScript**, with its own gold-on-deep-black visual identity.

- **Official website:** https://luxmc-official-3.sldz.shop
- **Downloads (v4.3.3):** https://github.com/predabr/luxmc/releases/latest
- **Official Discord:** https://discord.gg/8EJyMWg59e
- **Security:** [SECURITY.md](SECURITY.md)
- **License:** [Luxmc License 2.0 — source-available, noncommercial use](LICENSE)

---

## The launcher

<img src="docs/assets/screenshots/home.webp" alt="LuxMC Launcher home screen" width="100%" />

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/mods.webp" alt="Mod and modpack catalog" width="100%" /><br /><sub>Mod and modpack catalog</sub></td>
    <td width="50%"><img src="docs/assets/screenshots/servers.webp" alt="Existing servers" width="100%" /><br /><sub>Existing servers</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/friends.webp" alt="Friends and party" width="100%" /><br /><sub>Friends and party</sub></td>
    <td width="50%"><img src="docs/assets/screenshots/skins.webp" alt="Skins and capes" width="100%" /><br /><sub>Skins and capes</sub></td>
  </tr>
</table>

## Key features

- **Isolated instances:** Vanilla, Fabric, Forge, NeoForge, Quilt, Legacy Fabric, and Babric, with per-instance Java, RAM, and JVM arguments.
- **Built-in catalogs:** Modrinth, CurseForge, FTB, ATLauncher, and Technic for mods, modpacks, shaders, resource packs, and worlds, plus Hangar for Paper plugins — all inside the launcher.
- **Existing servers:** a servers tab to jump straight in, with the list refreshed silently.
- **Friends, voice, and screen over P2P:** party with encrypted voice calls (Opus 48 kHz), screen sharing (including Wayland/PipeWire on Linux), and P2P LAN without port forwarding.
- **3D skins and capes + NameMC:** built-in NameMC browser and in-game skin/cape sync for Microsoft and offline accounts.
- **Local servers and Crash Doctor:** manage local servers from the dashboard and generate a sanitized crash report in one click.
- **Auto-updater:** signed updates (Ed25519 + SHA-256) with clean installation on Windows and Linux.

## Installation

- **Windows:** download the `.exe` installer from the [latest release](https://github.com/predabr/luxmc/releases/latest) or the [official website](https://luxmc-official-3.sldz.shop).
- **Linux:** download the `.deb`, `.rpm`, `.pkg.tar.zst` (Arch), or `.AppImage` package from the [latest release](https://github.com/predabr/luxmc/releases/latest).
- **macOS:** download the universal `.dmg` from the [latest release](https://github.com/predabr/luxmc/releases/latest).

## Development

```bash
pnpm install
pnpm tauri dev
```

Production build:

```bash
pnpm check
pnpm tauri build
```

## License

Original code is distributed under the **Luxmc Source-Available Noncommercial License 2.0**: personal use, study, and free noncommercial forks are allowed; commercial exploitation by third parties requires written authorization from the rights holder. See [LICENSE](LICENSE) for the full text (in Portuguese). Earlier versions published under GPLv3 remain under the GPL for their recipients.
