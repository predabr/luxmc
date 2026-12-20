export interface ProfileRow {
    importedNew?: boolean;
	favorite?: boolean;
	notes?: string | null;
	lastPlayed?: string | null;
	launchCount?: number;
	modCount?: number;
	diskUsage?: number;
	instanceGroup?: string | null;
	id: string;
	name: string;
	icon: string;
	mcVersion: string;
	loader: string;
	loaderVersion: string | null;
	javaPath: string | null;
	jvmArgs: string | null;
	resolutionW: number | null;
	resolutionH: number | null;
	fullscreen: boolean;
	gameDir: string;
	ramMb?: number | null;
	autoOptimize?: boolean;
	useVulkan?: boolean;
	useGamemode?: boolean;
	useMangohud?: boolean;
	forceDedicatedGpu?: boolean;
	useGamescope?: boolean;
	gamescopeWidth?: number | null;
	gamescopeHeight?: number | null;
	gamescopeFsr?: boolean;
	forceFullVerification?: boolean;
	preLaunchHook?: string | null;
	postExitHook?: string | null;
	createdAt: string;
	updatedAt: string;
}

export interface ModpackVersionDiff {
	available: boolean;
	added: string[];
	removed: string[];
	updated: string[];
	risks?:string[];
	configuration?:string[];
	dependencies?:string[];
	targetMinecraft?:string|null;
	targetLoader?:string|null;
	worlds?:number;
}

export interface DownloadSpeed {
	bytesPerSecond: number;
	totalDownloaded: number;
	elapsedMs: number;
}

export interface DownloadProgress {
	phase: string;
	total: number;
	completed: number;
	currentFile: string;
	bytesDownloaded: number;
	totalBytes: number;
	speed: DownloadSpeed | null;
}

export interface ModSearchResultItem {
	slug: string;
	title: string;
	description: string;
	downloads: number;
	iconUrl: string | null;
	bannerUrl: string | null;
	author: string | null;
	categories: string[];
	versions: string[];
	source: string;
	sourceId: string;
	followers?: number | null;
	updatedAt?: string | null;
	clientSide?: string | null;
	serverSide?: string | null;
}

export interface ModFile {
	url: string;
	filename: string;
	size: number;
	sha1: string;
	sha256?: string;
}

export interface ModVersion {
    gameVersions?: string[];
    releaseType?: string | null;
    publishedAt?: string | null;
    loaders?: string[];
	id: string;
	name: string;
	versionNumber: string;
	files: ModFile[];
}

export interface ModGalleryImage {
	url: string;
	thumbnailUrl?: string | null;
	title?: string | null;
	description?: string | null;
}

export interface ModAuthor {
	name: string;
	avatarUrl?: string | null;
	role?: string | null;
}

export interface ModProjectDetails {
	id: string;
	slug: string;
	title: string;
	description: string;
	body: string;
	bodyType: "markdown" | "html";
	iconUrl: string | null;
	downloads: number;
	followers?: number | null;
	categories: string[];
	loaders: string[];
	gameVersions: string[];
	latestVersion?: string | null;
	updatedAt?: string | null;
	createdAt?: string | null;
	source: string;
	sourceUrl?: string | null;
	issuesUrl?: string | null;
	discordUrl?: string | null;
	wikiUrl?: string | null;
	donationUrl?: string | null;
	author?: ModAuthor | null;
	gallery: ModGalleryImage[];
}

export interface ServerStatus {
	online: boolean;
	version: string;
	playersMax: number;
	playersOnline: number;
	motd: string;
	favicon?: string;
	latencyMs?: number;
}

export interface EnvIssue {
	code: string;
	message: string;
	fix: string;
}

export interface EnvCheckResult {
	ok: boolean;
	issues: EnvIssue[];
}

export interface GameLogEntry {
	stream: string;
	message: string;
}

export interface GameExitEvent {
    sessionId?: string | null;
    pid?: number;
	versionId: string;
	code: number;
	success: boolean;
	errorMessage?: string | null;
}

export interface HealthCheckResult {
	clientJar: boolean;
	natives: boolean;
	modsOk: boolean;
	issues: string[];
	offline: {
		ready: boolean;
		versionMetadata: boolean;
		clientJar: boolean;
		librariesCached: number;
		librariesTotal: number;
		assetIndex: boolean;
		assetsCached: number;
		assetsTotal: number;
		java: boolean;
		loaderProfile: boolean;
		loaderLibrariesCached: number;
		loaderLibrariesTotal: number;
	};
}

export interface FileTreeEntry {
    managed?: boolean;
    iconKey?: string;
    iconResolved?: boolean;
	name: string;
	path: string;
	isDir: boolean;
	size: number;
	icon?: string | null;
}

export interface LaunchLogSummary {
	id: number;
	profileId: string | null;
	versionId: string;
	startedAt: string;
	endedAt: string | null;
	exitCode: number | null;
	summary: string | null;
	errorClassification: string | null;
	lineCount: number;
}

export interface LaunchLogLine {
	id: number;
	logId: number;
	stream: string;
	level: string;
	message: string;
	ts: string;
}

export interface JvmValidationResult {
	valid: boolean;
	rejected: string[];
	normalized: string;
	suggestions: string[];
}

export interface JavaRuntimeInfo {
	available: boolean;
	major: number;
	path: string | null;
	version: string | null;
}

export interface CrashSummary {
	category: string;
	probableCause: string;
	hint: string;
}

export interface StorageBreakdown {
	category: string;
	bytes: number;
	path: string;
}

export interface InstanceStorageInfo {
	id: string;
	name: string;
	mcVersion: string;
	loader: string;
	icon: string;
	bytes: number;
	path: string;
}

export interface DriveInfo {
	path: string;
	label: string;
	freeBytes: number;
	totalBytes: number;
}

export interface DownloadRootInfo {
	path: string;
	configured: boolean;
}

export interface StorageFullReport {
	totalBytes: number;
	categories: StorageBreakdown[];
	instances: InstanceStorageInfo[];
	logsBytes: number;
	cacheBytes: number;
	warnings?: string[];
	diskFreeBytes?: number;
	diskTotalBytes?: number;
	reclaimableBytes?: number;
	downloadRoot?: string;
}

export interface StorageOptimizeResult {
	freedBytes: number;
	deduplicatedFiles: number;
	removedOrphans: number;
	trimmedBackups: number;
	clearedWorkerBytes: number;
	databaseCompacted: boolean;
}

export interface ChangelogEntry {
	version: string;
	date: string;
	title: string;
	highlights: string[];
}

export interface P2PConnectionInfo {
	ip: string;
	port: number;
}

export interface P2PMessagePayload {
	sender: string;
	text: string;
	timestamp: string;
}

export interface HostLinkInfo {
	localIp: string;
	publicIp?: string | null;
	port: number;
	shareLink: string;
	directAddress: string;
	publicAddress?: string | null;
	shareCode: string;
	motd?: string | null;
}

export interface WorldPlayerItem {
	slot: number;
	id: string;
	count: number;
}

export interface WorldDetail {
	name: string;
	folderName: string;
	iconBase64: string | null;
	lastPlayed: number | null;
	gameMode: string | null;
	sizeBytes: number;
	seed?: number | null;
	spawnX?: number | null;
	spawnY?: number | null;
	spawnZ?: number | null;
	versionName?: string | null;
	difficulty?: string | null;
	hardcore?: boolean | null;
	playerHealth?: number | null;
	playerLevel?: number | null;
	dayCount?: number | null;
	snapshotsCount?: number | null;
	playerInventory?: WorldPlayerItem[] | null;
}

export interface WorldSnapshotInfo {
	id: string;
	filename: string;
	folderName: string;
	label: string;
	createdAt: number;
	sizeBytes: number;
}

export interface ShieldThreat {
	code?: string;
	fileName: string;
	filePath: string;
	severity: string;
	threatType: string;
	description: string;
}

export interface ShieldScanResult {
	totalScanned: number;
	isClean: boolean;
	threats: ShieldThreat[];
	scanTimeMs: number;
	purged?: boolean;
	instanceName?: string | null;
}

export interface InstanceMinecraftOptions {
	gamma: number;
	fov: number;
	renderDistance: number;
	simulationDistance: number;
	maxFps: number;
	guiScale: number;
	fullscreen: boolean;
	vsync: boolean;
	autoJump: boolean;
	bobView: boolean;
	soundMaster: number;
	soundMusic: number;
}

export interface ConfigFileInfo {
	relativePath: string;
	content: string;
	language: string;
}

export interface GameTelemetrySummary {
	profileId: string;
	profileName: string;
	versionId: string;
	durationSeconds: number;
	peakRamMb: number;
	exitCode: number;
	cleanExit: boolean;
	timestamp: string;
}

export interface DiscordActivityOptions {
	details?: string;
	state?: string;
	largeText?: string;
	largeImage?: string;
	smallText?: string;
	smallImage?: string;
	startTime?: number;
	inGame?: boolean;
	clientId?: string;
	buttons?: { label: string; url: string }[];
}

export interface GpuInfo {
	vendor: string;
	renderer: string;
	driver: string;
	supportsZink: boolean;
}

export interface PerformanceModEntry {
	slug: string;
	title: string;
	description: string;
}

export interface PerformancePackInfo {
	available: boolean;
	loader: string;
	mcVersion: string;
	reason?: string | null;
	mods: PerformanceModEntry[];
}

export interface JavaInstallStatus {
	major: number;
	installed: boolean;
	path: string | null;
	versionString: string | null;
	isSystem: boolean;
}

export interface JavaScanResult {
	runtimes: JavaInstallStatus[];
}

export interface MissingDep {
	slug: string;
	name: string;
	projectId: string;
	reason: string;
}

export interface DepCheckResult {
	missing: MissingDep[];
	allOk: boolean;
}

export interface ModpackUpdateInfo {
	hasUpdate: boolean;
	currentVersion: string | null;
    currentVersionId?: string | null;
	latestVersion: string | null;
	changelog: string | null;
	source: string;
	projectId: string | null;
	versionId: string | null;
}

export interface InstalledPlugin {
	projectId: string;
	versionId: string;
	fileName: string;
	sha256: string;
	source: string;
	installedAt: string;
}

export interface PluginServerTarget {
	id: string;
	name: string;
	mcVersion: string;
	loader: string;
	running: boolean;
	installed: InstalledPlugin[];
}
