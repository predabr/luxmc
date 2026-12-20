<div align="center">
  <img src="static/logo.png" alt="LuxMC Launcher" width="84" />
  <h1>LuxMC Launcher <code>v4.3.2</code></h1>
  <p><strong>Português</strong> | <a href="README.en.md">English</a> | <a href="README.es.md">Español</a></p>
</div>

Launcher gratuito e de código disponível (source-available) de Minecraft para **Windows, Linux e macOS**, construído com **Rust + Tauri 2** e **Svelte 5 + TypeScript**.

- **Site oficial:** https://luxmc-official-3.sldz.shop
- **Downloads (v4.3.2):** https://github.com/predabr/luxmc/releases/latest
- **Discord oficial:** https://discord.gg/8EJyMWg59e
- **Segurança:** [SECURITY.md](SECURITY.md)
- **Licença:** [Licença Luxmc 2.0 — código disponível, uso não comercial](LICENSE)

---

## Principais recursos

- **Instâncias isoladas:** suporte a Vanilla, Fabric, Forge, NeoForge, Quilt, Legacy Fabric e Babric, com Java, RAM e argumentos JVM independentes.
- **Modrinth & CurseForge integrados:** baixe mods, modpacks (`.mrpack` e CurseForge), shaders, resource packs e mundos direto no launcher, com atualização manual sob demanda.
- **Chat de Voz HD & Transmissão de Tela:** chamadas P2P criptografadas (Opus 48 kHz), supressor de ruído estilo Krisp e compartilhamento de tela (incluindo suporte nativo a Wayland/PipeWire no Linux).
- **Skins e Capas 3D + NameMC:** seletor integrado do NameMC e sincronização de skins e capas dentro do jogo para contas Microsoft e offline.
- **Salas LAN P2P & Servidores:** jogue com amigos sem abrir portas no roteador e gerencie servidores locais no painel.
- **Atualizador automático:** verificação assinada (Ed25519 + SHA-256) com instalação limpa no Windows e Linux.

## Instalação

- **Windows:** baixe o instalador `.exe` na [última release](https://github.com/predabr/luxmc/releases/latest) ou pelo [site oficial](https://luxmc-official-3.sldz.shop).
- **Linux:** baixe o pacote `.deb`, `.rpm`, `.pkg.tar.zst` (Arch) ou `.AppImage` na [última release](https://github.com/predabr/luxmc/releases/latest).
- **macOS:** baixe o `.dmg` na [última release](https://github.com/predabr/luxmc/releases/latest).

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
