const browser = typeof window !== "undefined";
import { detectBrowserLocale, isSupportedLocale } from "./locale";
import ptBR from "./pt-BR.json";

export type Locale = "en" | "pt-BR" | "es";

const dictionaries: Partial<Record<Locale, Record<string, any>>> = {
	"pt-BR": ptBR
};

const pendingLoads: Partial<Record<Locale, Promise<void>>> = {};
let activeLocale = $state<Locale>(detectBrowserLocale());
let dictRevision = $state(0);

function loadLocaleDictionary(loc: Locale): Promise<void> {
	if (dictionaries[loc]) return Promise.resolve();
	if (pendingLoads[loc]) return pendingLoads[loc]!;
	const promise = (
		loc === "en"
			? import("./en.json")
			: loc === "es"
				? import("./es.json")
				: Promise.resolve({ default: ptBR })
	)
		.then((mod) => {
			dictionaries[loc] = mod.default;
			dictRevision += 1;
		})
		.catch(() => {})
		.finally(() => {
			delete pendingLoads[loc];
		});
	pendingLoads[loc] = promise;
	return promise;
}

export async function preloadAllLocales(): Promise<void> {
	await Promise.all([loadLocaleDictionary("en"), loadLocaleDictionary("es")]);
}

if (browser) {
	try {
		const saved = localStorage.getItem("luxmc.locale") as Locale | null;
		if (isSupportedLocale(saved)) {
			activeLocale = saved;
		} else {
			activeLocale = detectBrowserLocale();
		}
	} catch {}
	if (activeLocale !== "pt-BR") {
		void loadLocaleDictionary(activeLocale);
	}
}

export function setActiveLocale(loc: Locale) {
	if (loc === "en" || loc === "pt-BR" || loc === "es") {
		activeLocale = loc;
		if (!dictionaries[loc]) {
			void loadLocaleDictionary(loc);
		}
		if (browser) {
			document.documentElement.lang = loc;
			try {
				localStorage.setItem("luxmc.locale", loc);
			} catch {}
		}
	}
}

function lookup(dict: Record<string, any> | undefined, parts: string[]): string | undefined {
	let val: any = dict;
	for (const p of parts) {
		if (val && typeof val === "object" && p in val) {
			val = val[p];
		} else {
			return undefined;
		}
	}
	return typeof val === "string" ? val : undefined;
}

export function useTranslation() {
	return {
		t(key: string, params?: Record<string, unknown>): string {
			// Subscribe to dictRevision so async locale chunks trigger instant reactive re-renders.
			void dictRevision;
			const loc = activeLocale;
			const parts = key.split(".");
			let val =
				lookup(dictionaries[loc], parts) ??
				lookup(dictionaries["pt-BR"], parts) ??
				lookup(dictionaries.en, parts) ??
				key;

			if (params && typeof val === "string") {
				let res = val;
				for (const [k, v] of Object.entries(params)) {
					res = res.replace(new RegExp(`{{${k}}}`, "g"), String(v));
				}
				return res;
			}
			return val;
		},
		get currentLanguage(): Locale {
			return activeLocale;
		}
	};
}

export function translateUi(key: string, params?: Record<string, unknown>): string {
	return useTranslation().t(key, params);
}

export function currentUiLocale(): Locale {
	return activeLocale;
}
