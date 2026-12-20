<div align="center">
  <img src="static/logo.png" alt="LuxMC Launcher" width="84" />
  <h1>LuxMC Launcher <code>v4.3.2</code></h1>
  <p><a href="README.md">Português</a> | <strong>English</strong> | <a href="README.es.md">Español</a></p>
</div>

Free, open-source Minecraft launcher for **Windows, Linux, and macOS**, built with **Rust + Tauri 2** and **Svelte 5 + TypeScript**.

- **Official website:** https://luxmc-official-3.sldz.shop
- **Downloads (v4.3.2):** https://github.com/predabr/luxmc/releases/latest
- **Official Discord:** https://discord.gg/8EJyMWg59e
- **Security:** [SECURITY.md](SECURITY.md)
- **License:** [Luxmc License 2.0 — source-available, noncommercial use](LICENSE)

---

## Key Features

- **Isolated instances:** supports Vanilla, Fabric, Forge, NeoForge, Quilt, Legacy Fabric, and Babric with per-instance Java, RAM, and JVM arguments.
- **Built-in Modrinth & CurseForge:** browse and install mods, modpacks (`.mrpack` and CurseForge), shaders, resource packs, and worlds directly in the launcher with manual on-demand updates.
- **HD Voice Chat & Screen Sharing:** encrypted P2P voice calls (Opus 48 kHz), Krisp-style noise suppression, and screen sharing (including native Linux Wayland/PipeWire support).
- **3D Skins & Capes + NameMC:** built-in NameMC browser and in-game skin/cape sync for both Microsoft and offline accounts.
- **P2P LAN Rooms & Local Servers:** play with friends without port forwarding and manage local servers from the dashboard.
- **Auto-updater:** signed updates (Ed25519 + SHA-256) with clean installation on Windows and Linux.

## Installation

- **Windows:** download the `.exe` installer from the [latest release](https://github.com/predabr/luxmc/releases/latest) or the [official website](https://luxmc-official-3.sldz.shop).
- **Linux:** download the `.deb`, `.rpm`, `.pkg.tar.zst` (Arch), or `.AppImage` package from the [latest release](https://github.com/predabr/luxmc/releases/latest).
- **macOS:** download the `.dmg` from the [latest release](https://github.com/predabr/luxmc/releases/latest).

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

Original code is distributed under the **Luxmc Source-Available Noncommercial License 2.0**: personal use, study and free noncommercial forks are allowed; commercial exploitation by third parties requires written authorization from the rights holder. See [LICENSE](LICENSE) for the full text (in Portuguese). Earlier versions published under GPLv3 remain under the GPL for their recipients.
