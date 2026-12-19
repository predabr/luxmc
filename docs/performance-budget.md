# Orçamento de performance — LuxMC

Limites e regras para animação, timers e GPU no frontend. Vale para qualquer
componente novo ou alterado; `SkinViewer3D` e `LiveWallpaper` são a referência
de implementação. Os números abaixo são **tetos de orçamento** (alvos a
verificar na medição), não medições de uma máquina específica.

## Princípio

Launcher parado não pode custar como jogo rodando. Animação decorativa é a
primeira coisa a pausar e a última a justificar CPU, RAM ou contexto WebGL.

## Limites em idle

Idle = launcher aberto, sem jogo lançando/rodando, sem interação por 5 s.

| Cenário | CPU (1 núcleo) | Loops de animação ativos | RAM |
| --- | --- | --- | --- |
| Janela oculta/minimizada | ~0% | 0 RAF, 0 timers de animação | sem crescimento |
| Jogo rodando ou lançando | ~0% de animação decorativa | 0 | sem crescimento |
| Modo performance | ~0% de animação decorativa | 0 | sem crescimento |
| Home visível, wallpaper ligado | ≤ 2% sustentado | wallpaper ≤ 15 fps | sem crescimento em 10 min |
| Lista com avatares 3D compactos visíveis | ≤ 2% sustentado | 0 após o wake inicial (ver abaixo) | ≤ 8 contextos WebGL vivos |
| Viewer principal (skins) visível e focado | ≤ 8% sustentado | 1 loop, ≤ 60 fps | 1 contexto WebGL |

Crescimento de RAM: após 50 ciclos de montar/desmontar uma tela com viewer 3D
e forçar GC, o heap retido não pode crescer mais que 10 MB em relação ao
primeiro ciclo. Contexto WebGL vazado conta como falha mesmo se o heap não
crescer: navegadores limitam contextos simultâneos (ordem de 8–16) e o
excedente derruba o contexto mais antigo, quebrando viewers vivos.

## Regras de animação

1. **Um scheduler só.** Animação contínua usa `frameLoop`
   (`src/lib/utils/frameLoop.ts`), que compartilha um único RAF entre todos
   os inscritos e pausa sozinho com `document.hidden`. RAF próprio só para
   trabalho pontual (drag, resize coalescido) e sempre cancelável no cleanup.
2. **Tiers de fps.** 60 só para o viewer principal interativo e focado;
   30 para viewer compacto sob hover/interação, animação `run` ou setting
   de 30 fps; 15 para decorativo ocioso (wallpaper sem mouse por 4 s,
   compacto no wake inicial). Nada decorativo roda a 60 fps por padrão.
3. **Pausa obrigatória** quando qualquer um vale: `document.hidden`, fora da
   viewport (`IntersectionObserver`), jogo lançando/rodando, modo
   performance, `prefers-reduced-motion` respeitado. Compacto também pausa
   com a janela sem foco; wallpaper pausa no blur se
   `pauseWallpaperOnBlur` estiver ligado e durante scroll.
4. **Wake curto, depois dorme.** Viewer compacto anima por ~2,4 s ao entrar
   na tela ou carregar a skin, sob hover e em animação `run` (ex.: falando
   na call). Fora isso fica no último frame renderizado, sem loop.
5. **Pixel ratio com teto.** Compacto: `min(max(dpr, 1), 1.5)`, e 1 em modo
   limitado (performance/jogo). Nunca forçar ratio acima do dpr em avatar
   pequeno: um mini de 32×48 CSS a 2,5 gera 80×120 = 9.600 px; a 1,5 gera
   48×72 = 3.456 px (−64% de área) sem perda visível em skin pixelada.
   Viewer principal segue `skinPreviewQuality`, com teto reduzido em modo
   limitado. Wallpaper: backing store ≤ 200.000 px (~0,8 MB RGBA).
6. **Sem camada permanente à toa.** Nada de `will-change` fixo em canvas ou
   lista; camada de compositor por item multiplica RAM de GPU.
7. **Resize coalescido.** `ResizeObserver`/evento `resize` agenda no máximo
   um ajuste por frame (RAF) e só renderiza se visível e em foreground.
   Realocar drawing buffer a cada evento de resize é proibido.

## Regras de timer

1. Todo `setTimeout`/`setInterval` tem dono, é guardado em variável e é
   limpo no cleanup do `onMount`/`$effect` que o criou — não só no
   `onDestroy`.
2. Timer de animação não existe: quem anima é o `frameLoop`. Timer serve
   para debounce, wake/sleep e recuperação, com atraso ≥ 250 ms salvo
   justificativa.
3. Polling periódico só com `document.hidden` checado e intervalo ≥ 30 s,
   ou dirigido por evento do backend.
4. Listener global (`window`/`document`/`matchMedia`) é removido no mesmo
   cleanup que o registrou, com a mesma referência de função.

## Regras de cleanup (Three.js / canvas)

1. Desmontar viewer 3D dispõe, nesta ordem: texturas, materiais e geometrias
   da cena (`disposeObjectGraph` em `src/lib/utils/threeDispose.ts`,
   deduplicado e tolerante a erro), composer, controls, o `dispose()` da
   lib e o renderer. No unmount definitivo, também `forceContextLoss()`
   para devolver o contexto ao navegador; ao recriar no mesmo canvas
   (recuperação), não forçar perda de contexto.
2. Referência para objeto substituído (ex.: cloth da capa após
   `resetCape`/`loadCape`, textura antiga) é anulada no momento da troca,
   não só no unmount — closure retida segura geometria e arrays.
3. Cache em memória tem teto de tamanho: data URL de textura de fallback
   ≤ 128 px no maior lado; nada de guardar imagem HD inteira por instância.
4. Canvas 2D desmontado zera `width`/`height` para liberar o backing store
   sem esperar o GC, e cancela RAF/timers pendentes no cleanup.
5. Estado `$state` que não é lido em template nem em `$derived` vira
   variável comum: escrever `$state` dentro de `$effect` que também o lê
   re-dispara o efeito e cria trabalho fantasma.

## Como medir

1. **CPU idle:** abrir o launcher na home com wallpaper ligado, esperar
   30 s sem tocar no mouse e observar o processo do WebView
   (Gerenciador de Tarefas / `top` / `ps`) por 1 min. Repetir com a janela
   minimizada e com um jogo rodando: animação decorativa tem que ir a ~0.
2. **Loops vivos:** no DevTools do WebView, aba Performance, gravar 10 s em
   idle e contar callbacks de `requestAnimationFrame`; em idle só o
   wallpaper a ≤ 15 fps pode aparecer, e nenhum com a janela oculta.
3. **RAM e vazamento:** aba Memory, snapshot de heap; navegar
   skins → home → skins 50 vezes (ou abrir/fechar a lista de amigos com
   avatares 3D), forçar GC e tirar outro snapshot. Comparar heap retido e
   procurar `WebGLRenderingContext`/`HTMLCanvasElement` destacados.
   `performance.memory` só existe em Chromium/WebView2; no WebKitGTK
   (Linux), usar RSS do processo.
4. **Recursos GPU de um viewer:** `viewer.renderer.info` expõe
   `programs`, `geometries` e `textures` vivos; após desmontar e remontar,
   os contadores do viewer novo não podem crescer entre ciclos.
5. **Testes automatizados:** `pnpm test:run src/lib/utils/threeDispose.test.ts`
   cobre dispose deduplicado de geometria/material/textura (incl. uniforms),
   tolerância a erro e `forceContextLoss` só no dispose final;
   `frameLoop.test.ts` cobre o teto de fps e o cancelamento total do RAF.

## Fora do orçamento atual (dívida conhecida)

- Cada `SkinViewer3D` compacto vivo é um contexto WebGL próprio. O teto de
  8 simultâneos depende de quem monta `liveMini` (amigos/voz); se uma lista
  longa montar dezenas, a correção é limitar/virtualizar na tela ou reusar
  o viewer compartilhado de `character3dCache`, não afrouxar este orçamento.
- `character3dCache` mantém um viewer compartilhado e cache de renders fora
  do escopo desta frente; auditar retenção dele separadamente.
