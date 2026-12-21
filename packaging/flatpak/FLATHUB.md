# LuxMC no Flathub — avaliação (2026-12-20)

Documento interno de orientação. **Não é arquivo de submissão** e não deve ir
para o PR do Flathub. Nada foi submetido.

Fontes oficiais consultadas em 2026-12-20:
- https://docs.flathub.org/docs/for-app-authors/requirements
- https://docs.flathub.org/docs/for-app-authors/submission
- https://docs.flathub.org/docs/for-app-authors/metainfo-guidelines

## Veredito curto

A licença **não** bloqueia o Flathub por si só. O que bloqueia hoje é
packaging: app ID inválido, build com rede, runtime EOL, metainfo incompleto
e a política de IA do Flathub sobre o manifest. É viável, mas é um projeto
de packaging de verdade, não um PR rápido.

## Licença: source-available não comercial pode entrar

- O Flathub aceita app proprietário/comercial e source-available. Não exige
  licença open source nem aprovada pela OSI.
- Exige: tudo que o Flathub hospeda precisa permitir **redistribuição legal**,
  e a licença precisa estar correta no metainfo e bater com a do fonte.
  Fonte não redistribuível usa `extra-data` (download no cliente). Como a
  submissão seria do próprio autor, a permissão de redistribuição é implícita.
- A Luxmc Source-Available Noncommercial 2.0 permite distribuir cópias
  gratuitamente para fins não comerciais, incluindo o código-fonte
  correspondente (seção 4). O Flathub distribui grátis, então cabe — mas
  vale deixar explícito no PR que o autor autoriza a redistribuição pelo
  Flathub/mirrors/CDN, porque a licença restringe exploração comercial e o
  Flathub é uma organização com infraestrutura de terceiros.
- No metainfo, licença customizada usa `LicenseRef-<id>`; o formato atual
  `LicenseRef-Luxmc-Noncommercial-2.0` é aceitável, mas melhor apontar para o
  texto: `LicenseRef-proprietary=https://github.com/predabr/luxmc/blob/main/LICENSE`
  ou manter o ID próprio com link. Decidir e manter consistente com o LICENSE.
- Instalar os arquivos de licença em
  `$FLATPAK_DEST/share/licenses/$FLATPAK_ID` no build (LICENSE +
  THIRD_PARTY_NOTICES.md + licenças de dependências vendorizadas).

## Bloqueios atuais (nesta ordem)

### 1. App ID `io.github.luxmc.Luxmc` é inválido para o Flathub
ID de code hosting calcula a URL do repo: `io.github.luxmc.Luxmc` aponta para
`github.com/luxmc/Luxmc`, que não existe publicamente. O repo real é
`github.com/predabr/luxmc`. Opções:
- `io.github.predabr.Luxmc` (simples, verificável pela conta GitHub), ou
- domínio próprio do projeto (ex.: `shop.sldz.luxmc...` não serve; precisa ser
  domínio sob controle do Pedro, relacionado ao projeto, com HTTPS e token de
  verificação em `/.well-known/org.flathub.VerifiedApps.txt`).
Trocar o ID mexe em: nome dos arquivos de packaging, `identifier` do Tauri,
pasta de dados do Flatpak (`~/.var/app/<id>`), single-instance e deep link.
É decisão do Pedro e deve ser feita **antes** de qualquer submissão, porque
renomear depois exige resubmissão. Não foi alterado nesta avaliação.

### 2. Build precisa ser 100% offline e a partir do fonte
- "All source available submissions must be built entirely from source code"
  e não há rede durante o build. O manifest atual usa `type: dir`, roda
  `pnpm install` e `cargo build` com rede e `corepack prepare pnpm@latest`
  (não fixado). Isso não passa.
- Precisa: fonte `type: git` fixada (url + tag + commit da release pública),
  fontes de dependências geradas (`flatpak-cargo-generator` para o Cargo.lock
  e `flatpak-node-generator` para o pnpm-lock.yaml), build com `--offline`,
  pnpm na versão do `packageManager` (10.30.3), sem binário pré-compilado no PR.
- Atenção a binários já versionados no repo que entrariam no build: JAR do
  client-agent (gerado de fonte Java + ASM), `WebView2Loader.dll` e `.exe`
  em `docs/validation/` não podem fazer parte do artefato Linux; o build
  precisa gerar o JAR a partir do fonte ou justificar/excluir.
- Runtime atual do manifest é GNOME 47, já EOL (o estável atual é 50/51).
  Submissão com runtime EOL é recusada. Tauri/WebKitGTK precisa ser testado
  no runtime novo; se o runtime não trouxer webkit2gtk-4.1, vira módulo extra.

### 3. Política de IA do Flathub (crítico)
- Manifest do Flathub **não pode conter conteúdo gerado ou assistido por IA**.
  Disclosure não isenta o manifest dessa regra.
- Agente de IA não pode abrir/automatizar o PR de submissão nem gerar commit,
  descrição ou respostas de review.
- Código/documentação/packaging gerado por IA incluído no app precisa ser
  **declarado** no PR (partes afetadas e extensão aproximada); reviewer pode
  recusar pelo tamanho/papel desse material.
Consequência prática: o manifest final precisa ser escrito pelo Pedro
(pode usar a doc oficial e manifests públicos de outros apps como referência
de estudo), o PR precisa ser aberto e respondido por ele, e o uso de IA no
desenvolvimento do LuxMC precisa ser declarado com honestidade. Por isso esta
avaliação não editou o manifest.

### 4. Metainfo incompleto/desatualizado
Passa no `appstreamcli validate` local, mas falta para o Flathub:
- Screenshot(s) obrigatória(s) em URL pública estável (tag/commit, não branch).
  `static/screenshot.png` é antiga (set/2026); usar prints atuais da 4.3.x.
- Release atual: metainfo diz 4.2.4 com changelog placeholder; repo público
  está na v4.3.2. Atualizar versão/data/notas reais a cada release.
- URLs: homepage atual é o subdomínio sldz; adicionar `bugtracker` e
  `vcs-browser` do GitHub público. Homepage ideal é domínio do projeto.
- Monetização: planos Plus/Pro pagos precisam de divulgação clara e upfront
  na descrição do metainfo e OARS correto (compra dentro/fora do app).
  Reviewer precisa conseguir testar a funcionalidade completa se pedir.
- Disclaimer forte e visível: produto não oficial, não aprovado nem associado
  à Mojang/Microsoft, e que é preciso ter o Minecraft comprado. Já existe uma
  frase; reforçar no formato que as Minecraft Usage Guidelines pedem.
- Branding color, keywords e developer name consistentes são recomendados.

### 5. Assets Mojang versionados (skins/ícones)
- Regra do Flathub: tudo hospedado precisa permitir redistribuição legal;
  nome/ícone não podem violar trademark.
- As ~139 texturas reais de Minecraft e skins padrão são conteúdo da Mojang:
  o EULA não permite distribuir o que eles fizeram sem permissão. No GitHub
  isso já é risco conhecido e decisão do Pedro; no Flathub o reviewer pode
  barrar ou pedir remoção/`extra-data`, e uma denúncia pode derrubar o app.
- Caminhos: (a) baixar os assets em runtime dos servidores oficiais, como o
  jogo já faz; (b) substituir por arte própria; (c) submeter como está e
  aceitar risco de recusa/remoção. Recomendado decidir antes do PR.
- Mesmo cuidado com logos oficiais de providers (Modrinth/CurseForge/etc.) e
  capas de modpacks embutidas, se houver.

### 6. Permissões da sandbox
- `--filesystem=home` é o ponto mais provável de exigência de redução.
  Precedente: o Prism Launcher no Flathub não usa `filesystem=home`; usa
  `xdg-download:ro`, pastas específicas `:ro`, `--device=all`, rede e
  pulseaudio. Mirar nisso: dados próprios em `~/.var/app/<id>`, importação
  via portal/file chooser ou pastas `:ro` pontuais (`~/.minecraft:ro`).
- Justificar cada `finish-args` no PR. Voz/screen share/P2P podem pedir
  portais (PipeWire/screencast) em vez de permissão estática.
- Java e o jogo rodam dentro da sandbox: testar download de Java/Minecraft,
  natives, GLFW/Wayland-X11, áudio e GPU num build Flatpak real antes do PR.
  App que não funciona bem na sandbox é recusado.

### 7. Outros pontos de review
- Histórico: projeto source-available precisa de histórico de commits
  sustentado e releases com tag — o LuxMC tem (v4.3.2 pública). Bom.
- Inglês completo na UI/metainfo/desktop: já existe i18n en. Conferir.
- Conta offline (login só com username): não anunciar; avaliar travar atrás
  de conta Microsoft dona do jogo, como launchers estabelecidos fazem, para
  não parecer facilitação de pirataria para reviewer/Mojang.
- Atualização: dentro do Flathub quem atualiza é o Flathub; qualquer
  auto-update do binário precisa ficar desligado na build Flatpak.
- 2FA no GitHub é obrigatório para aceitar o convite do repo do app após
  aprovação (aceitar em até 1 semana).
- Só x86_64 via `flathub.json` está ok, declarar no PR.

## Ordem sugerida de trabalho (Pedro decide cada passo)

1. Decidir app ID novo e aplicar a troca completa (Tauri + packaging + dados).
2. Decidir o destino dos assets Mojang na build Flatpak.
3. Escrever o manifest final à mão, offline, runtime atual, fonte git fixada
   na tag pública, fontes cargo/pnpm geradas, licenças instaladas.
4. Build local com `org.flatpak.Builder`, rodar, jogar uma instância de
   verdade dentro da sandbox, rodar o linter (`flatpak-builder-lint`
   manifest + repo + appstream) até zerar erro/aviso.
5. Metainfo final: screenshots atuais em URL de tag, release real, URLs,
   monetização divulgada, disclaimer, OARS.
6. Abrir o PR pessoalmente (fork de flathub/flathub, branch a partir de
   `new-pr`, título "Add <app-id>"), declarando uso de IA no app, justificando
   permissões e a redistribuição não comercial autorizada pelo autor.
7. Responder review pessoalmente; `bot, build` para build de teste quando
   pedirem.

## O que foi feito nesta avaliação

- Pesquisa nas docs oficiais atuais do Flathub e auditoria do packaging local
  e do repo público (v4.3.2). Nenhuma submissão, push ou build pesado.
- Backup do packaging em `~/backups/flatpak-2026-12-20-pre-flathub-avaliacao`
  (na conta `muse` deste PC).
- Correção da afirmação errada no README do packaging (Flathub não exige
  licença OSI) e deste documento. Manifest/metainfo/desktop não foram
  editados de propósito (política de IA + decisão de app ID pendente).
