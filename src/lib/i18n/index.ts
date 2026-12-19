import { setActiveLocale, translateUi, type Locale } from "./useTranslation.svelte";

export type { Locale };

export function setupI18n(initial: Locale = "pt-BR"): void {
	setActiveLocale(initial);
}

export function notifyLocaleChange(locale: Locale): void {
	setActiveLocale(locale);
}

export function t(key: string, params?: Record<string, unknown>): string {
	return translateUi(key, params);
}
