import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { fileURLToPath } from "node:url";

const port = Number(process.env.LUXMC_SITE_PORT || 8790);
const server = fileURLToPath(new URL("../site-host/server.mjs", import.meta.url));
const root = fileURLToPath(new URL("..", import.meta.url));
const website = fileURLToPath(new URL("../website", import.meta.url));

const child = spawn(process.execPath, [server], {
    cwd: root,
    env: {
        ...process.env,
        PORT: String(port),
        HOST: "127.0.0.1",
        SITE_ROOT: website,
        DB_PATH: ":memory:",
        AUTH_PEPPER: randomBytes(40).toString("hex"),
        DISABLE_LIVE_STREAM: "1",
        PUBLIC_ORIGIN: ""
    },
    stdio: "inherit"
});

console.log(`LuxMC website: http://127.0.0.1:${port}\nBanco temporário em memória. Nenhum serviço de produção é alterado.`);

for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => child.kill(signal));
child.on("exit", code => process.exit(code ?? 0));
