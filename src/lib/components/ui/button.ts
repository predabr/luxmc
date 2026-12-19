import { type VariantProps, tv } from "tailwind-variants";

const primary = "launcher-button--primary border border-transparent bg-brand-500 hover:bg-brand-400 active:scale-[0.98] text-brand-foreground font-semibold rounded-[10px]";
const secondary = "launcher-button--secondary border border-fg/[0.10] bg-fg/[0.07] hover:bg-fg/[0.12] hover:border-fg/[0.18] active:scale-[0.98] text-fg rounded-[10px]";
const brandOutline = "launcher-button--brand-outline border border-brand-500/45 bg-brand-500/[0.10] text-brand-400 hover:bg-brand-500/[0.16] hover:border-brand-400/70 active:scale-[0.98] rounded-[10px]";

export const button = tv({
    base: "launcher-button relative inline-flex shrink-0 items-center justify-center gap-2 overflow-hidden rounded-[10px] font-sans font-semibold leading-none whitespace-nowrap transition-[background-color,border-color,color,opacity,transform] duration-[120ms] ease-[cubic-bezier(0.22,1,0.36,1)] touch-manipulation select-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400/70 focus-visible:ring-offset-2 focus-visible:ring-offset-[rgb(var(--surface-content))] disabled:pointer-events-none disabled:opacity-45 aria-disabled:pointer-events-none aria-disabled:opacity-45 motion-reduce:transition-none",
    variants: {
        variant: {
            solid: primary,
            primary,
            secondary,
            ghost: "launcher-button--ghost border border-transparent text-fg-muted hover:bg-fg/[0.08] hover:text-fg active:scale-[0.98] rounded-[10px]",
            outline: "launcher-button--outline border border-fg/[0.12] bg-transparent hover:bg-fg/[0.07] hover:border-fg/[0.2] active:scale-[0.98] text-fg rounded-[10px]",
            brandOutline,
            ghostDanger: "launcher-button--danger border border-transparent text-danger hover:bg-danger/12 hover:border-danger/25 active:scale-[0.98] rounded-[10px]",
            danger: "launcher-button--danger border border-danger/35 bg-danger/10 text-danger hover:bg-danger/[0.18] hover:border-danger/50 active:scale-[0.98] rounded-[10px]",
            ghostBrand: "text-brand-400 hover:bg-brand-500/12 hover:text-brand-300 active:scale-[0.98] rounded-[10px]",
            tinted: "border border-brand-500/30 bg-brand-500/[0.10] text-brand-400 hover:bg-brand-500/[0.16] hover:border-brand-400/50 active:scale-[0.98] rounded-[10px]",
            microsoft: "launcher-button--microsoft border border-fg/[0.12] bg-fg/[0.055] text-fg hover:bg-fg/[0.10] hover:border-fg/[0.18] active:scale-[0.98] rounded-[10px]",
            play: "launcher-button--play border border-transparent bg-brand-500 hover:bg-brand-400 active:scale-[0.98] text-brand-foreground font-semibold rounded-[10px]"
        },
        size: {
            sm: "h-[34px] px-3 text-[13px] rounded-[10px]",
            md: "h-[38px] px-4 text-sm rounded-[10px]",
            lg: "h-11 px-5 text-sm rounded-[10px]",
            xl: "h-12 px-5 text-[15px] rounded-[10px]",
            pill: "h-[34px] px-3.5 text-[13px] rounded-full",
            hero: "h-11 px-6 text-sm rounded-[10px]",
            icon: "h-[38px] w-[38px] p-0 rounded-[10px]",
            iconSm: "h-[34px] w-[34px] p-0 rounded-[10px]"
        },
        block: { true: "w-full" }
    },
    defaultVariants: { variant: "secondary", size: "md" }
});
export type ButtonVariant = VariantProps<typeof button>["variant"];
export type ButtonSize = VariantProps<typeof button>["size"];
