import { type VariantProps, tv } from "tailwind-variants";

const primary = "launcher-button--primary border border-brand-400/40 bg-brand-500 hover:bg-brand-400 active:bg-brand-600 text-brand-foreground rounded-md";
const secondary = "launcher-button--secondary border border-fg/[0.13] bg-fg/[0.06] hover:bg-brand-500/[0.12] hover:border-brand-400/35 active:bg-brand-500/[0.18] text-fg rounded-md";
const brandOutline = "launcher-button--brand-outline border border-brand-400/45 bg-brand-500/[0.08] text-brand-300 hover:bg-brand-500/[0.16] hover:border-brand-400/70 active:bg-brand-500/[0.22] rounded-md";

export const button = tv({
    base: "launcher-button relative inline-flex shrink-0 items-center justify-center gap-2 overflow-hidden rounded-md font-sans font-semibold leading-none whitespace-nowrap transition-[background-color,border-color,color,box-shadow,transform] duration-150 ease-out touch-manipulation select-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400 focus-visible:ring-offset-2 focus-visible:ring-offset-bg disabled:pointer-events-none disabled:opacity-50 aria-disabled:pointer-events-none aria-disabled:opacity-50 motion-reduce:transition-none",
    variants: {
        variant: {
            solid: primary,
            primary,
            secondary,
            ghost: "launcher-button--ghost border border-transparent text-fg-muted hover:bg-brand-500/[0.1] hover:border-brand-400/20 hover:text-fg active:bg-brand-500/[0.16]",
            outline: "launcher-button--outline border border-fg/[0.14] bg-transparent hover:bg-brand-500/[0.1] hover:border-brand-400/35 text-fg",
            brandOutline,
            ghostDanger: "launcher-button--danger border border-transparent text-danger hover:bg-danger/12 hover:border-danger/25",
            danger: "launcher-button--danger border border-danger/30 bg-danger/12 text-danger hover:bg-danger/[0.2] hover:border-danger/45",
            ghostBrand: "text-brand-300 hover:bg-brand-500/12 hover:text-brand-200",
            tinted: "border border-brand-400/20 bg-brand-500/[0.1] text-brand-300 hover:bg-brand-500/[0.18] hover:border-brand-400/35",
            microsoft: "launcher-button--microsoft border border-fg/[0.2] bg-fg/[0.08] text-fg hover:bg-brand-500/[0.14] hover:border-brand-400/35",
            play: "launcher-button--play border border-brand-300/45 bg-brand-500 hover:bg-brand-400 active:bg-brand-600 text-brand-foreground rounded-md"
        },
        size: {
            sm: "h-9 px-3.5 text-xs rounded-md",
            md: "h-9 px-4 text-[13px] rounded-md",
            lg: "h-11 px-5 text-sm rounded-md",
            xl: "h-11 px-6 text-sm rounded-md",
            pill: "h-9 px-4 text-xs rounded-md",
            hero: "h-12 px-8 text-sm rounded-md",
            icon: "h-9 w-9 p-0 rounded-md",
            iconSm: "h-8 w-8 p-0 rounded-md"
        },
        block: { true: "w-full" }
    },
    defaultVariants: { variant: "secondary", size: "md" }
});
export type ButtonVariant = VariantProps<typeof button>["variant"];
export type ButtonSize = VariantProps<typeof button>["size"];
