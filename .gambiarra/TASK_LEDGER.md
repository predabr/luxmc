# TAREFA ATIVA - LUXMC

Ordem original: arquivo D:\Luxmc-official\CLAUDE_FAZ_TUDO.md. Ler inteiro e executar tudo, em ordem.

## Checklist obrigatoria — NAO RESPONDER ANTES DE TUDO [x]
- [x] 1. Capa/arte do modpack bugada — corrigir e validar
- [ ] 2. Download com pausas/travamentos/demora — corrigir e validar
- [ ] 3. Graficos de velocidade/escrita parados em zero — corrigir e validar
- [ ] 4. Demora para iniciar modpack/instancia — corrigir e validar
- [ ] 5. Cartao de conclusao que nao some sozinho — corrigir e validar
- [ ] 6. Concluidos recentemente com arquivos indesejados — corrigir e validar
- [ ] 7. Design e otimizacao da aba de downloads — corrigir e validar
- [ ] 8. Erro de chat sem uso — investigar recursos compartilhados antes de mexer
- [ ] 9. Rota /painel-luxmc e /painel-luxmc.html — confirmado e corrigido
- [ ] 10. Verificacoes: vitest, svelte-check, cargo check --lib, vite build, tauri build — rodadas e passadas
- [ ] 11. Instalador NSIS reconstruido — reconstruido com sucesso

## Arquivos alterados
- src/lib/components/instances/InstanceHero.svelte — banner resolve via resolveProfileBanner em vez de usar banner cru; corrige banner preso ao trocar de modpack.

## Arquivo removido
- src/lib/components/downloads/SpeedMonitor.svelte — duplicava monitor ja presente em +page.svelte.

## Proxima acao
- Item 2: verificar download loop em src-tauri/src/core/mods/pack_download.rs