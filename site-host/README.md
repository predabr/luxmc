# Luxmc Site Host

Servidor Node.js autossuficiente para publicar o site completo do Luxmc em `https://luxmc-official-3.sldz.shop/`, sem Cloudflare Pages, Workers ou D1.

O pacote inclui:

- `server.mjs`: HTTP, arquivos estáticos, rotas `/api/*`, `/download/*`, cabeçalhos, redirecionamentos e WebSocket de presença.
- `website/`: páginas, assets, funções compiladas e migrações SQL.
- Banco SQLite local via `node:sqlite`, compatível com as migrações existentes.
- Aplicação automática das migrações na primeira inicialização.

## Requisitos

- Node.js **22.13 ou superior** (o módulo nativo `node:sqlite` é obrigatório).
- Um banco SQLite da hospedagem ou um caminho de arquivo com permissão de escrita.
- Variável `AUTH_PEPPER` com pelo menos 32 caracteres.

Se o painel oferecer mais de uma runtime, escolha **Node 22** ou mais recente. Em Node 20 ou anterior o servidor encerra com uma mensagem explicando o requisito.

## Gerar o pacote

Na raiz do repositório:

```bash
pnpm install
pnpm deploy:website
```

O comando executa `pnpm build:website` e gera:

- `dist/luxmc-site-host/` — pasta pronta para upload.
- `dist/luxmc-site-host.zip` — arquivo compactado equivalente, quando o compactador do sistema está disponível.

A pasta contém `server.mjs`, `package.json`, `website/` e os arquivos de apoio. Não é necessário executar `npm install`: o projeto não usa dependências externas em produção.

## Publicar no painel sldzhosp

1. Abra o painel da hospedagem e crie uma aplicação do tipo **Web Application**.
2. Nome sugerido: `luxmc`.
3. Entrypoint: `node server.mjs`.
4. Memória: pelo menos 512 MB.
5. Envie o conteúdo de `dist/luxmc-site-host/` para a raiz da aplicação, mantendo `server.mjs` e `website/` lado a lado. Use o envio de pasta do painel (Commit/Snapshot) ou o gerenciador de arquivos.
6. Na tela **Bancos de Dados**, crie ou conecte um banco SQLite para a aplicação. Ao conectar, o painel grava `DATABASE_URL`, `SQLITE_PATH` e `DB_PATH` no `.env` da aplicação; o servidor reconhece qualquer uma dessas variáveis. Se preferir configurar manualmente, use `DB_PATH=/caminho/absoluto/luxmc.sqlite`.
7. Na tela **Env**, configure as variáveis da seção abaixo.
8. Inicie a aplicação e confira os logs. A primeira execução cria as tabelas e registra as migrações em `luxmc_schema_migrations`.
9. Abra `https://luxmc-official-3.sldz.shop/__luxmc/health`. A resposta deve conter `"ok": true` e `"migrations"` com as migrações aplicadas.
10. Na tela de domínios, aponte `luxmc-official-3.sldz.shop` para essa aplicação e emita o certificado TLS.

## Variáveis de ambiente

| Variável | Obrigatória | Descrição |
| --- | --- | --- |
| `PORT` | não | Porta HTTP da aplicação. Padrão `3000`. |
| `HOST` | não | Interface de escuta. Padrão `0.0.0.0`. |
| `PUBLIC_ORIGIN` | recomendada | `https://luxmc-official-3.sldz.shop`. Usada em URLs públicas, cookies e OAuth. |
| `DB_PATH` / `SQLITE_PATH` / `DATABASE_URL` | sim | Caminho do banco SQLite. O painel injeta uma delas ao conectar o banco. |
| `DATA_DIR` | não | Diretório base quando nenhum caminho de banco é informado. Padrão: pasta do servidor. |
| `AUTH_PEPPER` | sim | Segredo com no mínimo 32 caracteres. **Nunca troque depois que houver contas**, ou as senhas deixarão de conferir. |
| `OWNER_SOCIAL_ID` | opcional | ID social da conta do dono, para liberar o painel administrativo. |
| `MICROSOFT_CLIENT_ID` | opcional | ID do aplicativo Microsoft Entra. |
| `MICROSOFT_CLIENT_SECRET` | opcional | Segredo do aplicativo Microsoft Entra. |
| `MICROSOFT_REDIRECT_URI` | opcional | `https://luxmc-official-3.sldz.shop/api/microsoft/callback`. |
| `SOCIAL_STREAM_URL` | opcional | `wss://luxmc-official-3.sldz.shop/connect`. Requer WebSocket no proxy da hospedagem. |
| `DISABLE_LIVE_STREAM` | opcional | `1` desativa o WebSocket; o launcher continua atualizando por polling REST. |
| `GITHUB_TOKEN` | opcional | Token somente leitura para elevar o limite da API do GitHub usada em `/api/latest-release` e `/download/*`. |
| `WINDOWS_LOCAL_VERSION` | opcional | Versão do instalador local em `website/releases/Lux MC Launcher.exe`. Sem ele, o download usa a release pública do GitHub. |
| `WINDOWS_LOCAL_BUILD` | opcional | Identificador de build do instalador local. |

Gere o segredo com:

```bash
node -e "console.log(require('node:crypto').randomBytes(40).toString('hex'))"
```

## Banco de dados

- O servidor lê `DB_PATH`, `SQLITE_PATH` ou `DATABASE_URL`, nessa ordem.
- Formatos aceitos: caminho comum, `sqlite:///caminho/banco.sqlite`, `file:///caminho/banco.sqlite` e `:memory:` para testes.
- As migrações de `website/migrations/` são aplicadas em ordem alfabética dentro de transações.
- Um banco já migrado, sem a tabela de controle, é reconhecido pela presença de `lux_dedicated_servers` e recebe o registro das migrações sem reexecutá-las.
- Faça backup do arquivo `.sqlite` periodicamente pelo painel ou copiando o arquivo com a aplicação parada.

## Login Microsoft

No portal Microsoft Entra, registre a URL de redirecionamento exata:

```text
https://luxmc-official-3.sldz.shop/api/microsoft/callback
```

Depois preencha `MICROSOFT_CLIENT_ID`, `MICROSOFT_CLIENT_SECRET` e `MICROSOFT_REDIRECT_URI`. Sem essas variáveis, o login Microsoft fica desativado e o restante do site continua funcionando.

## Conta do dono

1. Crie a conta pelo site em `/conta`.
2. Com a sessão aberta, acesse `/api/session` e copie o campo `user.id`.
3. Defina `OWNER_SOCIAL_ID` com esse valor no painel e reinicie a aplicação.
4. A central do dono fica em `/painel-luxmc`.

## WebSocket de presença

O servidor implementa o mesmo protocolo do antigo worker: o launcher pede um ticket em `/api/social/stream_ticket` e conecta em `/connect?ticket=...`. O servidor envia o snapshot de amigos a cada 5 segundos quando há mudança.

Se o proxy da hospedagem não encaminhar `Upgrade: websocket`, defina `DISABLE_LIVE_STREAM=1`. O launcher continua funcionando com o polling REST normal.

## Desenvolvimento local

```bash
pnpm preview:website
```

Abre `http://127.0.0.1:8790` com banco em memória. Para usar um banco persistente:

```bash
DB_PATH=./data/local.sqlite AUTH_PEPPER=dev-segredo-com-mais-de-32-caracteres node site-host/server.mjs
```

## Docker

```bash
cp site-host/.env.example site-host/.env
docker compose -f site-host/docker-compose.yml up -d --build
```

O volume `site-host/data/` guarda o banco SQLite.

## Diagnóstico

- `GET /__luxmc/health` ou `GET /healthz`: estado do processo, versão do Node e migrações.
- Logs do painel: mensagens prefixadas com `[luxmc]`.
- Erro `node:sqlite`: a runtime do painel está abaixo de Node 22.13.
- Erro de migração: confira permissões do arquivo SQLite e restaure o backup antes de tentar novamente.
