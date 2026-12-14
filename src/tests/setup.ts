import "@testing-library/jest-dom";
import { beforeAll } from "vitest";
import { preloadAllLocales } from "$lib/i18n/useTranslation.svelte";

beforeAll(async () => {
	await preloadAllLocales();
});
