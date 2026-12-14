export interface Statement {
    bind(...values: unknown[]): Statement;
    first<T = Record<string, any>>(): Promise<T | null>;
    all<T = Record<string, any>>(): Promise<{results:T[]}>;
    run(): Promise<{meta:{changes:number}}>;
}
export interface Database { prepare(query:string): Statement; batch(statements:Statement[]):Promise<{meta:{changes:number}}[]> }
export interface SiteEnvironment {
    ASSETS?: { fetch(request: Request): Promise<Response> };
    SOCIAL_DB: Database;
    AUTH_PEPPER?: string;
    SOCIAL_STREAM_URL?: string;
    WINDOWS_LOCAL_VERSION?: string;
    WINDOWS_LOCAL_BUILD?: string;
    OWNER_SOCIAL_ID?: string;
    CLOUDFLARE_TURN_KEY_ID?: string;
    CLOUDFLARE_TURN_API_TOKEN?: string;
    TURN_URLS?: string;
    TURN_USERNAME?: string;
    TURN_CREDENTIAL?: string;
    VOICE_ICE_SERVERS?: string;
    MICROSOFT_CLIENT_ID?: string;
    MICROSOFT_CLIENT_SECRET?: string;
    MICROSOFT_REDIRECT_URI?: string;
}
export interface SiteContext {
    request: Request;
    env: SiteEnvironment;
    params: Record<string,string>;
    waitUntil(promise:Promise<unknown>): void;
}
