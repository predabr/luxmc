# Luxmc — fluxo de downloads e inicialização

## Progresso contínuo

O progresso de instalação não usa mais quatro degraus de 25%. A função
`installationProgressPercent` em `src/lib/utils/installProgress.ts` mapeia cada
fase para uma faixa contígua:

| Fase | Faixa |
| --- | --- |
| `package` | 0–16% |
| `preparing` | 16–24% |
| `downloading`, `files`, `mods`, `overrides` | 24–76% |
| `extracting` | 76–84% |
| `validation` | 84–95% |
| `indexing` | 95–99.5% |
| `complete` | 100% |

O valor é interpolado dentro da faixa. Não existe patamar fixo em 25%, 50% ou
75%. `progressSmoother.ts` aproxima a barra do alvo em passos de 100 ms e nunca
retrocede durante a mesma instalação, mesmo quando o backend reporta avanço em
arquivos inteiros. O download do pacote emite um evento `download-progress` no
instante em que a transferência começa, antes da primeira leitura de rede. A aba
de downloads usa `downloadActivity` como fonte única para Minecraft, Java,
bibliotecas, assets e modpacks.

Os gráficos são amostrados a cada 600 ms a partir do delta real de bytes,
independente do campo `speed` do evento. Isso mantém “Baixar” e “Escrever”
vivos mesmo quando o provedor não informa velocidade. Ao trocar de transferência
os contadores são zerados; ao concluir, a barra é travada em 100% e a fase
seguinte de instalação não reinicia o percentual.

## Animações — restrições documentadas

- A barra `SnakeProgress` anima somente `transform` e `opacity`. A largura da
  barra muda apenas quando um evento real de progresso chega.
- O corpo da cobra usa listras em `translate3d` de 0.9 s, lineares e contínuas.
  A onda de brilho cobre 1.1 s e a cabeça oscila em 0.9 s. Nenhum ciclo passa
  de 1.2 s.
- Em `prefers-reduced-motion: reduce`, as três animações e a transição de
  largura são desligadas. O valor numérico e o `aria-valuenow` continuam exatos.
- Os gráficos de velocidade e escrita guardam no máximo 26 amostras, atualizadas
  a cada 600 ms. O caminho SVG é recalculado, mas nunca animado por CSS.
- O único pulso nos gráficos afeta `opacity` do marcador final; nenhum filtro ou
  deslocamento de caminho é animado.
- O cartão de instalação e a aba de downloads compartilham o mesmo componente de
  barra, para que a linguagem visual seja idêntica nos dois lugares.

## Destino de download

`core/download_root.rs` persiste a raiz escolhida em `download-root.json` dentro
do diretório de dados padrão. A preferência sobrevive ao reinício e aponta para
um diretório existente. A lista de discos vem de `sysinfo::Disks` e inclui todos
os pontos de montagem com espaço total maior que zero.

A raiz configurada é usada por:

- `versions_download` e `versions_check_installed`;
- `launch_game` para `DownloadManager` e `JavaRuntimeManager`;
- `java_scan`, `java_install` e `java_uninstall`;
- cache de pacotes em `mods_download_to_temp`;
- criação de instâncias a partir de CurseForge, Modrinth e FTB;
- `storage_full_report`, que mede o disco que realmente contém a raiz.

Instâncias já existentes mantêm o `gameDir` gravado no banco. A troca afeta
novos downloads e novas instalações; o botão “Usar padrão” remove a preferência.
Caminhos canonicalizados no Windows têm o prefixo `\\?\` removido antes de
persistir ou comparar, evitando divergência entre o cache gravado e a validação
do pacote.

## Escopo da aba de downloads

`downloadActivityFilter.ts` aceita eventos de modpacks, mods, cliente, recursos,
bibliotecas e Java. Eventos com fase `chat`, `p2p`, `receipt` ou `comprovante`,
além de nomes que contenham marcadores de chat/anexo ou terminem em `.chat`, são
ignorados. O histórico persistido é filtrado na leitura, então anexos antigos
não reaparecem.

## Instalação de modpacks

`modpackFileSelection.ts` escolhe o arquivo instalável em qualquer versão
retornada por Modrinth, CurseForge, FTB ou catálogo compatível. A seleção prefere
`.mrpack` em Modrinth e `.zip` em CurseForge, aceita o outro formato como
fallback, ignora entradas de servidor e URLs vazias, e normaliza hashes que não
sejam SHA-1 para evitar falha na validação. A versão escolhida é usada para
registrar o link do pacote e para atualizar o modulo de updates.

O validador de pacotes aceita tanto o cache da raiz configurada quanto o cache
legado. Download e verificação usam a mesma raiz, inclusive quando o usuário
move os dados para outro disco. A lista de hosts de download cobre os CDNs de
CurseForge/Forge, Modrinth, FTB/Modpacks.ch e Technic.

## Inicialização do Minecraft

O percurso visual de três etapas (`Preparação`, `Java e bibliotecas`,
`Abrindo o jogo`) foi removido da página da instância. O componente
`LaunchProgress.svelte` não é mais renderizado por `InstanceHero.svelte`.

Características documentadas da análise de resistência à detecção:

- A interface não expõe mais a sequência de estágios nem o texto
  `Aguardando a janela do Minecraft...` durante a abertura do jogo.
- `windowReady` continua como sonda interna em `launcherLifecycle.ts` para
  concluir a sessão de launch. O resultado não é desenhado na página.
- Os eventos `launch-stage` continuam atualizando o estado interno apenas para
  diagnóstico e logs; nenhum cartão de progresso é montado a partir deles.
- Não há temporizador visível, barra ou contador que revele o ritmo de espera
  pela janela do Minecraft na interface da instância.

## Cancelamento

Ao cancelar uma instalação, o job ativo é removido da fila em memória e
persistido sem ele. `downloadActivity.cancelActive()` limpa a transferência
associada, o rótulo de origem e o histórico pendente daquele download. A fila
não mostra mais entradas com status cancelado.
