# Brief de redesign — linguagem visual LuxMC

Referência: Modrinth App. Objetivo: sair do visual "gamer genérico" (dourado, glow, glass, cards altos)
para superfícies sólidas, bordas finas, tipografia contida e verde como único acento.

## Tokens já disponíveis (NÃO alterar `src/app.css`, `tailwind.config.ts` nem `src/lib/stores/theme.svelte.ts`)

| Token | Uso |
| --- | --- |
| `bg-bg` | fundo da página (#16181c) |
| `bg-bg-elevated` | superfície de card (#26292f) |
| `bg-bg-subtle` | inset, input, trilho de tabs (#1e2127) |
| `border-border` / `border-border-strong` | hairline padrão / hover |
| `text-fg` / `text-fg-muted` / `text-fg-subtle` | hierarquia de texto |
| `bg-brand-500` `text-brand-500` | acento verde Modrinth |
| `rounded-md` (8px) / `rounded-lg` (12px) / `rounded-xl` (14px) / `rounded-full` | raios |
| `shadow-elevated` | somente overlays (menu, modal, popover) |

## Regras

1. **Proibido** `rounded-[Npx]` arbitrário, `rounded-2xl`, `rounded-3xl`, `shadow-2xl`, `shadow-glow`,
   `backdrop-blur` em cards, gradientes decorativos, `bg-gradient-to-*` em superfícies, texto com gradiente.
2. Card padrão: `rounded-lg border border-border bg-bg-elevated`. Sem sombra. Hover troca só a borda.
3. Botões: usar `$lib/components/ui/Button.svelte` ou o helper `$lib/components/ui/button`.
   - ação principal da tela → `variant="primary"`
   - ação positiva secundária (Instalar/Adicionar) → `variant="brandOutline"`
   - neutra → `variant="secondary"`; ícone solto → `variant="ghost" size="iconSm"`.
   - Não criar botão com classe inline nova; se precisar de ícone+texto pequeno use `size="sm"`.
4. Tipografia: título da tela `text-xl font-bold tracking-tight`; subtítulo `text-sm text-fg-muted`;
   rótulo de seção `text-xs font-semibold uppercase tracking-wide text-fg-subtle`; item de lista
   `text-[13px] font-semibold`; meta `text-xs text-fg-muted`.
5. Espaçamento: seções separadas por `gap-6`/`space-y-6`; nada de `gap-1` entre blocos grandes.
6. Acento verde só em: ação principal, estado ativo, indicador "online"/sucesso, foco. Nunca em
   decoração de fundo. Remover usos de dourado/brass/amber/copper como cor de destaque estrutural.
7. Transições: `transition-colors duration-150`. Sem `active:scale`, sem `hover:-translate-y`, sem shimmer.
8. Manter 100% da lógica: não remover handlers, stores, chamadas de API, chaves de i18n (`uiText`/`t`),
   atributos de acessibilidade (`role`, `aria-*`), nem `data-*` usados por CSS/testes.
9. Manter textos exatamente como estão (i18n). Não trocar strings visíveis.
10. NÃO rodar `vite build`, `svelte-check` nem `pnpm` — a verificação é feita centralmente.

## Padrões obrigatórios

### Lista de itens (padrão Modrinth "Discover")

Um painel único `rounded-lg border border-border bg-bg-elevated divide-y divide-border`, com linhas:

```
<row class="flex items-start gap-3 px-4 py-3 transition-colors hover:bg-fg/[0.03]">
  <icon 56x56 rounded-md border border-border bg-bg-subtle object-cover />
  <content class="min-w-0 flex-1">
    <title class="text-[13px] font-semibold text-fg">…</title>
    <desc class="mt-0.5 line-clamp-1 text-xs text-fg-muted">…</desc>
    <tags class="mt-2 flex flex-wrap gap-1.5">  pills hairline 11px </tags>
  </content>
  <meta class="shrink-0 text-right text-xs text-fg-muted">…</meta>
  <action />
</row>
```

Pill/tag: `inline-flex items-center gap-1 rounded-full border border-border bg-bg-subtle px-2 py-0.5 text-[11px] font-medium text-fg-muted`.

### Cabeçalho de tela

```
<header class="flex flex-wrap items-start justify-between gap-3">
  <div>
    <h1 class="text-xl font-bold tracking-tight text-fg">Título</h1>
    <p class="mt-0.5 text-sm text-fg-muted">Subtítulo</p>
  </div>
  <div class="flex items-center gap-2"> ações </div>
</header>
```

### Barra de filtros

`flex flex-wrap items-center gap-2` com campo de busca `h-9 rounded-md border border-border bg-bg-subtle`
e selects no mesmo padrão. Sem caixas aninhadas com borda dupla.

### Tabs em pílula

`inline-flex gap-1 rounded-lg border border-border bg-bg-subtle p-1` + item
`rounded-md px-3 py-1.5 text-[13px] font-medium`; ativo `bg-bg-elevated text-fg shadow-sm`, inativo `text-fg-muted hover:text-fg`.

### Estado vazio

`flex flex-col items-center gap-3 py-16 text-center` + ícone 40px `text-fg-subtle` + título
`text-sm font-semibold` + descrição `text-xs text-fg-muted` + CTA primário.

### Linha de configuração (settings)

```
<div class="flex items-start justify-between gap-6 border-t border-border/60 py-4 first:border-t-0">
  <div class="min-w-0">
    <div class="text-[13px] font-semibold text-fg">Rótulo</div>
    <div class="mt-0.5 text-xs text-fg-muted">Descrição</div>
  </div>
  <div class="shrink-0"> controle </div>
</div>
```
