<div align="center">
  <img src="static/logo.png" alt="LuxMC Launcher" width="84" />
  <h1>LuxMC Launcher <code>v4.3.2</code></h1>
  <p><a href="README.md">Português</a> | <a href="README.en.md">English</a> | <strong>Español</strong></p>
  <p>
    <a href="https://github.com/predabr/luxmc/releases/latest"><img src="https://img.shields.io/github/v/release/predabr/luxmc?color=c9a227&label=release" alt="Latest release" /></a>
    <a href="https://github.com/predabr/luxmc/releases"><img src="https://img.shields.io/github/downloads/predabr/luxmc/total?color=c9a227&label=downloads" alt="Downloads" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Luxmc%202.0%20source--available-c9a227" alt="License: Luxmc 2.0 source-available" /></a>
  </p>
</div>

Launcher gratuito y de código disponible (source-available) de Minecraft para **Windows, Linux y macOS**, desarrollado con **Rust + Tauri 2** y **Svelte 5 + TypeScript**, con identidad visual propia en dorado sobre fondo profundo.

- **Sitio oficial:** https://luxmc-official-3.sldz.shop
- **Descargas (v4.3.2):** https://github.com/predabr/luxmc/releases/latest
- **Discord oficial:** https://discord.gg/8EJyMWg59e
- **Seguridad:** [SECURITY.md](SECURITY.md)
- **Licencia:** [Licencia Luxmc 2.0 — código disponible, uso no comercial](LICENSE)

---

## El launcher

<img src="docs/assets/screenshots/home.webp" alt="Pantalla inicial de LuxMC Launcher" width="100%" />

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/mods.webp" alt="Catálogo de mods y modpacks" width="100%" /><br /><sub>Catálogo de mods y modpacks</sub></td>
    <td width="50%"><img src="docs/assets/screenshots/servers.webp" alt="Servidores existentes" width="100%" /><br /><sub>Servidores existentes</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/friends.webp" alt="Amigos y party" width="100%" /><br /><sub>Amigos y party</sub></td>
    <td width="50%"><img src="docs/assets/screenshots/skins.webp" alt="Skins y capas" width="100%" /><br /><sub>Skins y capas</sub></td>
  </tr>
</table>

## Características principales

- **Instancias aisladas:** Vanilla, Fabric, Forge, NeoForge, Quilt, Legacy Fabric y Babric, con Java, RAM y argumentos JVM por instancia.
- **Catálogos integrados:** Modrinth, CurseForge, FTB, ATLauncher y Technic para mods, modpacks, shaders, paquetes de recursos y mundos, además de Hangar para plugins Paper, todo dentro del launcher.
- **Servidores existentes:** pestaña de servidores para entrar directo, con la lista actualizada en silencio.
- **Amigos, voz y pantalla P2P:** party con llamadas de voz cifradas (Opus 48 kHz), pantalla compartida (incluido Wayland/PipeWire en Linux) y LAN P2P sin abrir puertos en el router.
- **Skins y capas 3D + NameMC:** navegador integrado de NameMC y sincronización de skins y capas dentro del juego para cuentas Microsoft y offline.
- **Servidores locales y Crash Doctor:** gestiona servidores locales desde el panel y genera un informe de crash sanitizado en un clic.
- **Actualizador automático:** actualizaciones firmadas (Ed25519 + SHA-256) con instalación limpia en Windows y Linux.

## Instalación

- **Windows:** descarga el instalador `.exe` en la [última release](https://github.com/predabr/luxmc/releases/latest) o en el [sitio oficial](https://luxmc-official-3.sldz.shop).
- **Linux:** descarga el paquete `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) o `.AppImage` en la [última release](https://github.com/predabr/luxmc/releases/latest).
- **macOS:** descarga el `.dmg` universal en la [última release](https://github.com/predabr/luxmc/releases/latest).

## Desarrollo

```bash
pnpm install
pnpm tauri dev
```

Compilación de producción:

```bash
pnpm check
pnpm tauri build
```

## Licencia

El código original se distribuye bajo la **Licencia Luxmc de Código Disponible y Uso No Comercial 2.0**: se permiten el uso personal, el estudio y los forks gratuitos no comerciales; la explotación comercial por terceros requiere autorización escrita del titular. Consulta [LICENSE](LICENSE) para el texto completo (en portugués). Las versiones anteriores publicadas bajo GPLv3 permanecen bajo la GPL para quienes las recibieron.
