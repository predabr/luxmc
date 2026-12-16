<script lang="ts">
import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
	import { onMount } from "svelte";
	import { LogOut, LogIn, User, Settings, CircleCheck, Users, Plus, Check, Trash2 } from "lucide-svelte";
	import Button from "./Button.svelte";
	import MicrosoftLogo from "./MicrosoftLogo.svelte";
	import AccountLoginModal from "$lib/components/profile/AccountLoginModal.svelte";
	import { account, saveCurrentAccount } from "$lib/stores/account.svelte";
	import { activeSkinStore } from "$lib/stores/skin.svelte";
	import { useTranslation } from "$lib/i18n/useTranslation.svelte";
	import { appRestart, authAccounts, authRemove, authSwitchAccount } from "$lib/api";
	import { toast } from "$lib/stores/toasts.svelte";

	const { t } = useTranslation();

	let showMenu = $state(false);
	let showLoginModal = $state(false);
	let savedAccounts = $state<Array<{
		id: string;
		username: string;
		uuid: string;
		accessToken: string | null;
		expiresAt: string | null;
	}>>([]);

	let skinUrl = $derived(
		activeSkinStore.current.avatarUrl ||
		account.value?.avatarUrl ||
		(account.value?.username 
			? `https://mc-heads.net/avatar/${account.value.username}/64` 
			: "/grass_block.png")
	);

	type AccountStatus = "online" | "offline";

	function computeStatus(): AccountStatus {
		const a = account.value;
		if (!a) return "offline";
		if (!a.minecraftToken || a.minecraftToken.startsWith("luxmc-") || a.id.startsWith("offline_") || a.id.startsWith("offline-")) return "offline";
		return "online";
	}

	const accountStatus = $derived(computeStatus());

	const statusConfig = $derived.by(() => {
		switch (accountStatus) {
			case "online":
				return { color: "rgb(var(--success))", label: t("accountIndicator.online"), Icon: CircleCheck };
			case "offline":
				return { color: "rgb(95, 105, 130)", label: t("accountIndicator.offline"), Icon: User };
		}
	});

	async function loadAccounts() {
		try {
			savedAccounts = await authAccounts().catch(() => []);
		} catch {
			savedAccounts = [];
		}
	}

	onMount(() => {
		void loadAccounts();
		const openLogin = () => {
			showMenu = false;
			showLoginModal = true;
		};
		window.addEventListener("luxmc:open-account-login", openLogin);
		return () => window.removeEventListener("luxmc:open-account-login", openLogin);
	});

	function handleLogout() {
		account.clear();
		showMenu = false;
		toast(uiText("ui.9d8b8ef2c83318b4"), "info");
	}

	async function handleRemoveAccount(uuid: string) {
		try {
			await authRemove(uuid);
			await loadAccounts();
			toast("Conta removida do launcher.", "success");
		} catch (error) {
			toast(`Não foi possível remover a conta: ${String(error)}`, "error");
		}
	}

	function toggleMenu() {
		showMenu = !showMenu;
		if (showMenu) {
			void loadAccounts();
		}
	}

	const isMicrosoft = $derived(
		Boolean(
			account.value?.minecraftToken &&
			!account.value.minecraftToken.startsWith("luxmc-") &&
			account.value.minecraftToken.length > 50 &&
			!account.value.id.startsWith("offline_") &&
			!account.value.id.startsWith("offline-")
		)
	);

	function handleSkinError(e: Event) {
		const img = e.target as HTMLImageElement;
		const fallback = account.value?.username ? `https://mc-heads.net/avatar/${account.value.username}/64` : "/grass_block.png";
		if (img.src !== fallback) {
			img.src = fallback;
		} else {
			img.src = "/grass_block.png";
		}
	}

	async function handleSwitchAccount(acc: { id: string; username: string; uuid: string; accessToken: string | null; expiresAt: string | null }) {
		if (acc.id === account.value?.id || acc.uuid === account.value?.uuid) return;
		try {
			const switched = await authSwitchAccount(acc.uuid);
			const fallbackExpiry = acc.expiresAt ? new Date(acc.expiresAt).getTime() : 0;
			const newAcc = {
				id: switched.id || acc.id,
				username: switched.username || acc.username,
				uuid: switched.uuid || acc.uuid,
				minecraftToken: switched.accessToken || acc.accessToken || "",
				expiresAt: switched.expiresAt ? (switched.expiresAt < 1e11 ? switched.expiresAt * 1000 : switched.expiresAt) : fallbackExpiry,
				skinUrl: switched.skinUrl,
				skinVariant: switched.skinVariant,
				capeUrl: switched.capeUrl
			};
			await saveCurrentAccount(newAcc);
			showMenu = false;
			toast(`Conta alterada para ${newAcc.username}. Reiniciando o Luxmc…`, "success");
			await appRestart();
		} catch (error) {
			toast(`Não foi possível trocar de conta: ${String(error)}`, "error");
		}
	}
</script>

<div class="relative">
	{#if account.value}
		{@const status = statusConfig}
		<button
			onclick={toggleMenu}
			class={launcherButton({ variant: "secondary", size: "sm", class: "flex items-center gap-2" })}
			title={account.value.username}
		>
			<span class="relative inline-flex">
				<img loading="lazy" decoding="async"
					src={skinUrl}
					alt={account.value.username}
					class="w-6 h-6 rounded-md border border-fg/10 object-cover bg-bg-overlay/40"
					onerror={handleSkinError}
				/>
				<span
					class="absolute -bottom-0.5 -right-0.5 inline-block h-2 w-2 rounded-full ring-2 ring-border"
					style="background: {status.color};"
					aria-label={status.label}
				></span>
			</span>
			<span class="text-xs font-bold text-fg truncate max-w-[120px]">{account.value.username}</span>
			{#if isMicrosoft}
				<MicrosoftLogo size={12} class="opacity-90" />
			{/if}
		</button>

		{#if showMenu}
			<div class="absolute top-11 right-0 w-64 rounded-2xl bg-bg-elevated border border-fg/10 shadow-2xl z-50 animate-fade-in overflow-hidden">
				<div class="p-3.5 border-b border-fg/5 bg-bg-elevated/80">
					<div class="flex items-center justify-between">
						<span class="text-[10px] text-fg/40 uppercase tracking-wider font-extrabold">{t("accountIndicator.account")}</span>
						{#if isMicrosoft}
							<span class="text-[9px] font-black uppercase px-2 py-0.5 rounded-full bg-emerald-500/10 text-emerald-400 border border-emerald-500/20 flex items-center gap-1">
								<MicrosoftLogo size={10} />
								Microsoft
							</span>
						{:else}
							<span class="text-[9px] font-black uppercase px-1.5 py-0.5 rounded-full bg-fg/5 text-fg/60">
								{uiText("servers.offline")}
							</span>
						{/if}
					</div>
					<div class="flex items-center gap-2.5 mt-2">
						<img loading="lazy" decoding="async" 
							src={skinUrl} 
							alt={account.value.username} 
							class="w-8 h-8 rounded-lg border border-fg/10 object-cover bg-bg-overlay/30"
							onerror={handleSkinError}
						/>
						<div class="min-w-0">
							<p class="text-xs text-fg font-black truncate">{account.value.username}</p>
							<div class="flex items-center gap-1.5 text-[10px] mt-0.5" style="color: {status.color};">
								<status.Icon size={12} />
								<span>{status.label}</span>
							</div>
						</div>
					</div>
				</div>

				<!-- Saved accounts list -->
				{#if savedAccounts.length > 0}
					<div class="p-2 border-b border-fg/5 max-h-36 overflow-y-auto custom-scrollbar">
						<div class="text-[9px] font-extrabold text-fg/40 uppercase px-2 py-1">{uiText("settings.switchAccount")}</div>
						{#each savedAccounts as acc}
							{@const isActive = acc.id === account.value.id || acc.uuid === account.value.uuid}
							<!-- svelte-ignore a11y_no_static_element_interactions -->
							<div
								role="button"
								tabindex="0"
								class="w-full flex items-center justify-between px-2.5 py-1.5 rounded-xl text-xs transition-[color,background-color,border-color,box-shadow,transform,opacity] cursor-pointer {isActive ? 'bg-brand-500/10 text-brand-500 font-bold border border-brand-500/20' : 'text-fg/60 hover:text-fg hover:bg-fg/5'}"
								onclick={() => void handleSwitchAccount(acc)}
								onkeydown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); void handleSwitchAccount(acc); } }}
							>
								<div class="flex items-center gap-2 min-w-0">
									<img loading="lazy" decoding="async" 
										src={`https://mc-heads.net/avatar/${acc.username}/32`} 
										alt={acc.username} 
										class="w-5 h-5 rounded object-cover"
										onerror={handleSkinError}
									/>
									<span class="truncate">{acc.username}</span>
								</div>
								{#if isActive}
									<Check class="w-3.5 h-3.5 text-brand-500" />
								{:else}
									<span
										role="button"
										tabindex="0"
										aria-label={`Remover conta ${acc.username}`}
										class="ml-2 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-fg/40 hover:bg-danger/10 hover:text-danger"
										onclick={(event) => { event.stopPropagation(); void handleRemoveAccount(acc.uuid); }}
										onkeydown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); event.stopPropagation(); void handleRemoveAccount(acc.uuid); } }}
									><Trash2 class="w-3 h-3" /></span>
								{/if}
							</div>
						{/each}
					</div>
				{/if}

				<div class="p-2 space-y-1">
					<button
						type="button"
						class={launcherButton({ variant: "secondary", size: "sm", class: "w-full flex items-center gap-2 text-left" })}
						onclick={() => {
							showMenu = false;
							showLoginModal = true;
						}}
					>
						<Plus size={14} class="text-brand-500" />
						{uiText("ui.d0a53bcd69b4b631")}
					</button>
					<a
						href="/settings"
						class="flex items-center gap-2 px-3 py-2 rounded-xl text-xs font-bold text-fg/70 hover:text-fg hover:bg-fg/5 transition-colors"
						onclick={() => (showMenu = false)}
					>
						<Settings size={14} />
						{t("accountIndicator.settings")}
					</a>
					<button
						onclick={handleLogout}
						class={launcherButton({ variant: "danger", size: "sm", class: "w-full flex items-center gap-2" })}
					>
						<LogOut size={14} />
						{t("accountIndicator.logout")}
					</button>
				</div>
			</div>
		{/if}
	{:else}
		<button 
			type="button"
			onclick={() => showLoginModal = true}
			class={launcherButton({ variant: "primary", size: "sm", class: "flex items-center gap-1.5" })}
		>
			<LogIn size={14} />
			<span>{uiText("home.loginTab")}</span>
		</button>
	{/if}

	<AccountLoginModal 
		bind:isOpen={showLoginModal} 
		onClose={() => showLoginModal = false} 
		onAccountAdded={() => void loadAccounts()} 
	/>
</div>
