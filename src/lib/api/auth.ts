import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
import { api } from "./client";

export async function authBegin(): Promise<{ state: string; verifier: string; url: string }> {
	return api.invoke("auth_begin");
}

export async function authLogin(): Promise<{
	id: string;
	username: string;
	uuid: string;
	accessToken: string;
	refreshToken: string;
	expiresAt: number;
	skinUrl?: string;
	skinVariant?: string;
	capeUrl?: string;
}> {
	return api.invoke("auth_login");
}

export async function authComplete(code: string, state: string, verifier: string): Promise<{
	id: string;
	username: string;
	uuid: string;
	accessToken: string;
	refreshToken: string;
	expiresAt: number;
	skinUrl?: string;
	skinVariant?: string;
	capeUrl?: string;
}> {
	return api.invoke("auth_complete", { code, stateToken: state, verifier });
}

export async function authRefresh(refreshToken: string): Promise<{
	id: string;
	username: string;
	uuid: string;
	accessToken: string;
	refreshToken: string;
	expiresAt: number;
	skinUrl?: string;
	skinVariant?: string;
	capeUrl?: string;
}> {
	return api.invoke("auth_refresh", { refreshToken });
}

export async function authAccounts(): Promise<Array<{
	id: string;
	username: string;
	uuid: string;
	refreshToken: string;
	accessToken: string | null;
	expiresAt: string | null;
	createdAt: string;
	updatedAt: string;
}>> {
	return api.invoke("auth_accounts");
}

export async function authRemove(uuid: string): Promise<void> {
	return api.invoke("auth_remove", { uuid });
}

export interface AuthAccount {
	id: string;
	username: string;
	uuid: string;
	accessToken: string;
	refreshToken: string;
	expiresAt: number;
	skinUrl?: string;
	skinVariant?: string;
	capeUrl?: string;
}

export async function authRestoreMicrosoft(uuid: string, accessToken: string): Promise<AuthAccount> {
    return api.invoke("auth_restore_microsoft", { uuid, accessToken });
}

export async function authDevLogin(): Promise<AuthAccount> {
	return api.invoke("auth_dev_login");
}

export async function authOfflineLogin(username: string): Promise<AuthAccount> {
	return api.invoke("auth_offline_login", { username });
}

export async function authRenameOffline(id: string, username: string): Promise<void> {
    return api.invoke("auth_rename_offline", { id, username });
}

export async function authSwitchAccount(uuid: string): Promise<AuthAccount> {
	return api.invoke("auth_switch_account", { uuid });
}

export async function authGetClientId(): Promise<string> {
	return api.invoke("auth_get_client_id");
}

export async function authGetTenantId(): Promise<string> {
	return api.invoke("auth_get_tenant_id");
}

export async function authSetClientId(clientId: string): Promise<void> {
	return api.invoke("auth_set_client_id", { clientId });
}

export async function authChangeSkin(uuid: string, variant: string, skinUrl: string): Promise<void> {
	return api.invoke("auth_change_skin", { uuid, variant, skinUrl });
}

export async function authSetAccountCape(uuid: string, capeUrl: string | null): Promise<void> {
	return api.invoke("auth_set_account_cape", { uuid, capeUrl });
}


export async function authSaveAppearance(uuid: string, skinUrl: string, variant: "classic" | "slim", capeUrl: string | null): Promise<void> {
    return api.invoke("auth_save_appearance", { uuid, skinUrl, variant, capeUrl });
}

const textureRequests = new Map<string, { at: number; promise: Promise<string> }>();
export function invalidateTextureCache(urlSubstring?: string): void {
	if (!urlSubstring) {
		textureRequests.clear();
		return;
	}
	const needle = urlSubstring.toLowerCase();
	for (const key of textureRequests.keys()) {
		if (key.toLowerCase().includes(needle)) textureRequests.delete(key);
	}
}
export function authResolveTexture(url: string): Promise<string> {
    const existing = textureRequests.get(url);
    if (existing && Date.now() - existing.at < 30000) return existing.promise;
    if (textureRequests.size >= 16) textureRequests.delete(textureRequests.keys().next().value!);
    const request = api.invoke<string>("auth_resolve_texture", { url }).then(data => {
        if (!data?.startsWith("data:image/png;base64,")) throw new Error(uiText("ui.148b815ec3c7b49a"));
        return data;
    }).catch(error => { textureRequests.delete(url); throw error; });
    textureRequests.set(url, { at: Date.now(), promise: request });
    return request;
}

export function authReadLocalTexture(path: string): Promise<string> {
    return api.invoke<string>("auth_read_local_texture", { path });
}

export function authReadLocalImage(path: string): Promise<string> {
    return api.invoke<string>("auth_read_local_image", { path });
}
