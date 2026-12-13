<div align="center">
  <img src="static/logo.png" alt="LuxMC Launcher" width="84" />
  <h1>LuxMC Launcher <code>v4.1.5</code></h1>
  <p><a href="README.md">Português</a> | <a href="README.en.md">English</a> | <strong>Español</strong></p>
</div>

Launcher gratuito y de código abierto de Minecraft para **Windows, Linux y macOS**, desarrollado con **Rust + Tauri 2** y **Svelte 5 + TypeScript**.

- **Sitio oficial:** https://luxmc-official-3.sldz.shop
- **Descargas (v4.1.5):** https://github.com/predabr/luxmc/releases/latest
- **Discord oficial:** https://discord.gg/MYd7HspVYv
- **Seguridad:** [SECURITY.md](SECURITY.md)
- **Licencia:** [GNU GPLv3](LICENSE)

---

## Características principales

- **Instancias aisladas:** soporte para Vanilla, Fabric, Forge, NeoForge, Quilt, Legacy Fabric y Babric, con Java, RAM y argumentos JVM por instancia.
- **Modrinth y CurseForge integrados:** instala mods, modpacks (`.mrpack` y CurseForge), shaders, paquetes de recursos y mundos directamente desde el launcher, con actualizaciones manuales bajo demanda.
- **Chat de Voz HD y Pantalla compartida:** llamadas P2P cifradas (Opus 48 kHz), supresión de ruido estilo Krisp y transmisión de pantalla (con soporte nativo para Wayland/PipeWire en Linux).
- **Skins y Capas 3D + NameMC:** navegador integrado de NameMC y sincronización de skins y capas dentro del juego para cuentas Microsoft y offline.
- **Salas LAN P2P y Servidores:** juega con amigos sin abrir puertos en el router y gestiona servidores locales desde el panel.
- **Actualizador automático:** actualizaciones firmadas (Ed25519 + SHA-256) con instalación limpia en Windows y Linux.

## Instalación

- **Windows:** descarga el instalador `.exe` en la [última release](https://github.com/predabr/luxmc/releases/latest) o en el [sitio oficial](https://luxmc-official-3.sldz.shop).
- **Linux:** descarga el paquete `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) o `.AppImage` en la [última release](https://github.com/predabr/luxmc/releases/latest).
- **macOS:** descarga el `.dmg` en la [última release](https://github.com/predabr/luxmc/releases/latest).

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

Distribuido bajo la licencia **GNU General Public License v3.0 (GPLv3)**. Consulta [LICENSE](LICENSE) para más detalles.
