import { type VariantProps, tv } from "tailwind-variants";

const primary = "launcher-button--primary border border-transparent bg-brand-500 hover:bg-brand-400 active:scale-[0.98] text-brand-foreground font-semibold rounded-lg shadow-[0_1px_2px_rgb(0_0_0/0.24)]";
const secondary = "launcher-button--secondary border border-fg/[0.10] bg-fg/[0.065] hover:bg-fg/[0.11] hover:border-fg/[0.18] active:scale-[0.98] text-fg rounded-lg";
const brandOutline = "launcher-button--brand-outline border border-brand-500/60 bg-brand-500/[0.12] text-brand-300 hover:bg-brand-500/[0.2] hover:border-brand-400 active:scale-[0.98] rounded-lg";

export const button = tv({
    base: "launcher-button relative inline-flex shrink-0 items-center justify-center gap-2 overflow-hidden rounded-lg font-sans font-semibold leading-none whitespace-nowrap transition-[background-color,border-color,color,transform] duration-150 ease-[cubic-bezier(0.2,0,0,1)] touch-manipulation select-none cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-brand-400 focus-visible:ring-offset-2 focus-visible:ring-offset-bg disabled:pointer-events-none disabled:opacity-45 aria-disabled:pointer-events-none aria-disabled:opacity-45 motion-reduce:transition-none",
    variants: {
        variant: {
            solid: primary,
            primary,
            secondary,
            ghost: "launcher-button--ghost border border-transparent text-fg-muted hover:bg-fg/[0.075] hover:text-fg active:scale-[0.98] rounded-lg",
            outline: "launcher-button--outline border border-fg/[0.12] bg-transparent hover:bg-fg/[0.07] hover:border-fg/[0.22] active:scale-[0.98] text-fg rounded-lg",
            brandOutline,
            ghostDanger: "launcher-button--danger border border-transparent text-danger hover:bg-danger/12 hover:border-danger/25 active:scale-[0.98] rounded-lg",
            danger: "launcher-button--danger border border-danger/35 bg-danger/12 text-danger hover:bg-danger/[0.22] hover:border-danger/50 active:scale-[0.98] rounded-lg",
            ghostBrand: "text-brand-300 hover:bg-brand-500/14 hover:text-brand-200 active:scale-[0.98] rounded-lg",
            tinted: "border border-brand-500/30 bg-brand-500/[0.12] text-brand-300 hover:bg-brand-500/[0.2] hover:border-brand-400/50 active:scale-[0.98] rounded-lg",
            microsoft: "launcher-button--microsoft border border-fg/[0.12] bg-fg/[0.065] text-fg hover:bg-fg/[0.11] hover:border-fg/[0.2] active:scale-[0.98] rounded-lg",
            play: "launcher-button--play border border-transparent bg-brand-500 hover:bg-brand-400 active:scale-[0.98] text-brand-foreground font-bold rounded-lg shadow-[0_1px_2px_rgb(0_0_0/0.24)]"
        },
        size: {
            sm: "h-9 px-3.5 text-xs rounded-lg",
            md: "h-9 px-4 text-[13px] rounded-lg",
            lg: "h-11 px-5 text-sm rounded-lg",
            xl: "h-11 px-6 text-sm rounded-lg",
            pill: "h-9 px-4 text-xs rounded-full",
            hero: "h-11 px-7 text-sm rounded-lg",
            icon: "h-9 w-9 p-0 rounded-lg",
            iconSm: "h-8 w-8 p-0 rounded-lg"
        },
        block: { true: "w-full" }
    },
    defaultVariants: { variant: "secondary", size: "md" }
});
export type ButtonVariant = VariantProps<typeof button>["variant"];
export type ButtonSize = VariantProps<typeof button>["size"];
