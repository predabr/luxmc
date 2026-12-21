import { detectBrowserLocale } from "$lib/i18n/locale";
import type { SeasonalThemeMode } from "$lib/utils/seasonalTheme";

export type ThemeName = "default-dark" | "default-light" | "oled" | "system";
export type AccentTheme = "gold" | "cyan" | "emerald" | "rose" | "violet" | "orange" | "blue" | "purple";

export interface AppSettings {
	settingsSavedAt?: number;
	theme: ThemeName;
	density: "compact" | "comfortable" | "spacious";
	animations: boolean;
    motionStyle?: "subtle" | "expressive";
    motionSpeed?: "fast" | "balanced";
    preloadContentIcons?: boolean;
    catalogPageSize?: 24 | 36 | 48;
    catalogCompactCards?: boolean;
    catalogViewMode?: "grid" | "compact" | "large" | "interactive";
    catalogViewShape?: "square" | "row";
    gifQuality?: "balanced" | "high";
    respectReducedMotion?: boolean;
	blur: boolean;
	sidebarPosition: "left" | "right";
	language: "en" | "pt-BR" | "es";
	languageMode?: "system" | "manual";
	accentTheme: AccentTheme;
	activeProfileId: string | null;
	javaPath?: string;
    rightSidebarWidth?: 280 | 320 | 360;
    pauseSkinWhileGaming?: boolean;
    skinPreviewQuality?: "economy" | "balanced" | "high";
    skinPreviewFps?: 30 | 60;
    shareCustomAvatar?: boolean;
    publishGameActivity?: boolean;
	maxRamMb?: number;
	minRamMb?: number;
	closeOnLaunch?: boolean;
	showCrashLogs?: boolean;
	autoCheckUpdates?: boolean;
	discordRpc?: boolean;
    discordClientId?: string;
	hideDiscordDetails?: boolean;
	telemetryOptIn?: boolean;
	performanceMode?: boolean;
	wallpaperFps?: 15 | 24 | 30 | 60;
	wallpaperWidth?: 960 | 1280 | 1920;
	pauseWallpaperOnBlur?: boolean;
	animatedWallpaperBlur?: boolean;
    interfaceOpacity?: number;
    wallpaperDim?: number;
    capePhysics?: boolean;
    capeWindStrength?: number;
	customBackground?: string;
	customWallpaperUrl?: string;
	customWallpaperType?: "image" | "video";
	wallpaperLibrary?: Array<{ url: string; type: "image" | "video"; name: string }>;
	jvmArgs?: string;
	gamemode?: boolean;
	mangohud?: boolean;
	waylandNative?: boolean;
	hugeTlb?: boolean;
	autoBackup?: boolean;
	backupRetentionCount?: number;
    backupLimitGb?: number;
	streamerMode?: boolean;
	sfxVolume?: number;
	soundEnabled?: boolean;
	liveWallpaper?: boolean;
	soundscapesEnabled?: boolean;
	soundscapeVolume?: number;
	launcherActionOnLaunch?: "keep_open" | "hide_reopen" | "close";
	releaseChannel?: "stable" | "beta";
	concurrentDownloads?: number;
	closeWarningOnGameRunning?: boolean;
    closeToTray?: boolean;
	showLogsOnLaunch?: "never" | "on_crash" | "always";
	defaultResWidth?: number;
	defaultResHeight?: number;
	startFullscreen?: boolean;
	activeAccountId?: string | null;
	signedOut?: boolean;
	onboardingCompleted?: boolean;
	githubStarPromptSeen?: boolean;
	discordInvitePromptSeen?: boolean;
	autoGamemode?: boolean;
	highProcessPriority?: boolean;
	openLogsOnCrash?: boolean;
	uiSoundsEnabled?: boolean;
	animatedNativeWallpaper?: boolean;
	seasonalThemeMode?: SeasonalThemeMode;
}

const defaults: AppSettings = {
	theme: "default-dark",
	density: "comfortable",
	animations: true,
    motionStyle: "expressive",
    motionSpeed: "balanced",
    preloadContentIcons: true,
    catalogPageSize: 36,
    catalogCompactCards: false,
    gifQuality: "high",
    skinPreviewQuality: "high",
    skinPreviewFps: 60,
    pauseSkinWhileGaming: true,
	blur: false,
	sidebarPosition: "left",
	language: detectBrowserLocale(),
	languageMode: "system",
	accentTheme: "emerald",
    soundEnabled: true,
    sfxVolume: 0.5,
	activeProfileId: null,
	pauseWallpaperOnBlur: true,
	telemetryOptIn: false,
	autoCheckUpdates: true,
    closeToTray: true,
	liveWallpaper: false,
	soundscapesEnabled: false,
	soundscapeVolume: 0.2,
	launcherActionOnLaunch: "hide_reopen",
	releaseChannel: "stable",
	concurrentDownloads: 24,
	closeWarningOnGameRunning: true,
	showLogsOnLaunch: "on_crash",
	defaultResWidth: 1920,
	defaultResHeight: 1080,
	startFullscreen: true,
	autoGamemode: true,
	highProcessPriority: true,
	openLogsOnCrash: true,
	uiSoundsEnabled: false,
	animatedNativeWallpaper: true,
	seasonalThemeMode: "off",
};

let onSettingsChanged: (() => void) | null = null;
export function registerSettingsListener(fn: () => void) {
	onSettingsChanged = fn;
}

function createSettingsStore() {
	let value = $state<AppSettings>({ ...defaults });

	return {
		get value() {
			return value;
		},
		set value(next: AppSettings) {
			value = next;
			if (onSettingsChanged) onSettingsChanged();
		},
		patch(p: Partial<AppSettings>) {
			value = { ...value, ...p };
			if (onSettingsChanged) onSettingsChanged();
		},
		reset() {
			value = { ...defaults };
			if (onSettingsChanged) onSettingsChanged();
		}
	};
}

export const settings = createSettingsStore();
