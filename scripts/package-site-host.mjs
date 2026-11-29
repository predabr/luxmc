import { cp, mkdir, readdir, rm, stat } from "node:fs/promises";
import { existsSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(fileURLToPath(new URL("..", import.meta.url)));
const output = join(root, "dist", "luxmc-site-host");
const archive = join(root, "dist", "luxmc-site-host.zip");
const website = join(root, "website");
const host = join(root, "site-host");

if (!existsSync(join(website, "functions", "api", "social", "[action].js"))) {
    throw new Error("Compile o site antes: pnpm build:website");
}
if (!existsSync(join(host, "server.mjs"))) {
    throw new Error("Servidor do site não encontrado em site-host/server.mjs");
}

await rm(output, { recursive: true, force: true });
await rm(archive, { force: true });
await mkdir(output, { recursive: true });

for (const name of ["server.mjs", "package.json", "README.md", ".env.example", "Dockerfile", "docker-compose.yml", ".dockerignore"]) {
    const source = join(host, name);
    if (existsSync(source)) await cp(source, join(output, name));
}

const excluded = new Set(["wrangler.toml", "wrangler.local.toml"]);
await cp(website, join(output, "website"), {
    recursive: true,
    filter(source) {
        const parts = source.split(/[\\/]/);
        const name = parts[parts.length - 1];
        if (excluded.has(name)) return false;
        if (parts.includes("benchmarks") || parts.includes(".wrangler")) return false;
        if (name === ".DS_Store") return false;
        return true;
    }
});

async function pruneEmpty(directory) {
    for (const entry of await readdir(directory, { withFileTypes: true })) {
        if (!entry.isDirectory()) continue;
        const path = join(directory, entry.name);
        await pruneEmpty(path);
        if (!(await readdir(path)).length) await rm(path, { recursive: true, force: true });
    }
}
await pruneEmpty(output);

let files = 0;
let bytes = 0;
async function measure(directory) {
    for (const entry of await readdir(directory, { withFileTypes: true })) {
        const path = join(directory, entry.name);
        if (entry.isDirectory()) await measure(path);
        else {
            files += 1;
            bytes += (await stat(path)).size;
        }
    }
}
await measure(output);

console.log(`Pacote criado em ${output}`);
console.log(`${files} arquivos, ${(bytes / 1024 / 1024).toFixed(2)} MiB`);

const roots = await readdir(output);
let zipped = false;
if (process.platform === "win32") {
    const result = spawnSync("tar", ["-a", "-cf", archive, "-C", output, ...roots], { stdio: "inherit", windowsHide: true });
    zipped = result.status === 0;
} else {
    const result = spawnSync("zip", ["-qr", archive, ...roots], { cwd: output, stdio: "inherit" });
    zipped = result.status === 0;
}

if (zipped) console.log(`Arquivo compactado em ${archive}`);
else console.log("Não foi possível criar o .zip; envie a pasta dist/luxmc-site-host diretamente pelo painel.");

console.log("Envie o conteúdo da pasta para a raiz da aplicação e use o entrypoint: node server.mjs");
