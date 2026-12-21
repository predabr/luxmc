<div align="center">
  <img src="static/logo.png" alt="LuxMC Launcher" width="84" />
  <h1>LuxMC Launcher <code>v4.3.3</code></h1>
  <p><strong>Português</strong> | <a href="README.en.md">English</a> | <a href="README.es.md">Español</a></p>
  <p>
    <a href="https://github.com/predabr/luxmc/releases/latest"><img src="https://img.shields.io/github/v/release/predabr/luxmc?color=c9a227&label=release" alt="Latest release" /></a>
    <a href="https://github.com/predabr/luxmc/releases"><img src="https://img.shields.io/github/downloads/predabr/luxmc/total?color=c9a227&label=downloads" alt="Downloads" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-Luxmc%202.0%20source--available-c9a227" alt="License: Luxmc 2.0 source-available" /></a>
  </p>
</div>

Launcher gratuito e de código disponível (source-available) de Minecraft para **Windows, Linux e macOS**, construído com **Rust + Tauri 2** e **Svelte 5 + TypeScript**, com identidade visual própria em dourado sobre fundo profundo.

- **Site oficial:** https://luxmc-official-3.sldz.shop
- **Downloads (v4.3.3):** https://github.com/predabr/luxmc/releases/latest
- **Discord oficial:** https://discord.gg/8EJyMWg59e
- **Segurança:** [SECURITY.md](SECURITY.md)
- **Licença:** [Licença Luxmc 2.0 — código disponível, uso não comercial](LICENSE)

---

## O launcher

<img src="docs/assets/screenshots/home.webp" alt="Tela inicial do LuxMC Launcher" width="100%" />

<table>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/mods.webp" alt="Catálogo de mods e modpacks" width="100%" /><br /><sub>Catálogo de mods e modpacks</sub></td>
    <td width="50%"><img src="docs/assets/screenshots/servers.webp" alt="Servidores existentes" width="100%" /><br /><sub>Servidores existentes</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/assets/screenshots/friends.webp" alt="Amigos e party" width="100%" /><br /><sub>Amigos e party</sub></td>
    <td width="50%"><img src="docs/assets/screenshots/skins.webp" alt="Skins e capas" width="100%" /><br /><sub>Skins e capas</sub></td>
  </tr>
</table>

## Principais recursos

- **Instâncias isoladas:** Vanilla, Fabric, Forge, NeoForge, Quilt, Legacy Fabric e Babric, com Java, RAM e argumentos JVM independentes por instância.
- **Catálogos integrados:** Modrinth, CurseForge, FTB, ATLauncher e Technic para mods, modpacks, shaders, resource packs e mundos, além do Hangar para plugins Paper — tudo direto no launcher.
- **Servidores existentes:** aba de servidores para entrar direto, com atualização silenciosa da lista.
- **Amigos, voz e tela P2P:** party com chamadas de voz criptografadas (Opus 48 kHz), compartilhamento de tela (incluindo Wayland/PipeWire no Linux) e LAN P2P sem abrir portas no roteador.
- **Skins e capas 3D + NameMC:** seletor integrado do NameMC e sincronização de skins e capas dentro do jogo para contas Microsoft e offline.
- **Servidores locais e Crash Doctor:** gerencie servidores locais no painel e gere um relatório de crash sanitizado em um clique.
- **Atualizador automático:** verificação assinada (Ed25519 + SHA-256) com instalação limpa no Windows e Linux.

## Instalação

- **Windows:** baixe o instalador `.exe` na [última release](https://github.com/predabr/luxmc/releases/latest) ou pelo [site oficial](https://luxmc-official-3.sldz.shop).
- **Linux:** baixe o pacote `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) ou `.AppImage` na [última release](https://github.com/predabr/luxmc/releases/latest).
- **macOS:** baixe o `.dmg` universal na [última release](https://github.com/predabr/luxmc/releases/latest).

## Desenvolvimento

```bash
pnpm install
pnpm tauri dev
```

Build de produção:

```bash
pnpm check
pnpm tauri build
```

## Licença

O código original é distribuído sob a **Licença Luxmc de Código Disponível e Uso Não Comercial 2.0**: uso pessoal, estudo e forks gratuitos não comerciais são permitidos; exploração comercial por terceiros exige autorização escrita do titular. Veja [LICENSE](LICENSE) para o texto integral. Versões anteriores publicadas sob GPLv3 permanecem sob a GPL para quem as recebeu.
