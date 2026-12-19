# Publicação do Luxmc

O site oficial é publicado em `https://luxmc-official-3.sldz.shop/` na hospedagem sldzhosp. O backend é o servidor Node autossuficiente em `site-host/`, com banco SQLite persistente; não há dependência de Cloudflare Pages, Workers ou D1.

O guia completo de instalação, variáveis de ambiente, banco, login Microsoft e diagnóstico está em [`site-host/README.md`](../site-host/README.md).

## Validar localmente

Na raiz do repositório:

```sh
pnpm check
pnpm test:run
pnpm test:website
pnpm build
pnpm electron:compile
```

Em `src-tauri/`:

```sh
cargo check
cargo test --lib
```

A chave padrão original do CurseForge está preservada como fallback. As configurações pessoais no keyring e em `CURSEFORGE_API_KEY` continuam disponíveis. O teste de integração usa a API real e exige acesso à rede; pode ser executado isoladamente:

```sh
cargo test --lib test_curseforge_api_search_and_file_details
```

Os testes do website exercitam o SQL das migrações com SQLite, autenticação, consentimento, privacidade, expiração de presença, downloads, inicialização do servidor e o stream ao vivo via WebSocket. Exigem Node 22.13+ com `node:sqlite`.

## Gerar o pacote de publicação

```sh
pnpm deploy:website
```

O comando valida os tipos, compila as funções e o cliente do site e gera:

- `dist/luxmc-site-host/` — conteúdo raiz da aplicação.
- `dist/luxmc-site-host.zip` — mesma pasta compactada, quando o compactador do sistema está disponível.

## Publicar na hospedagem

1. No painel sldzhosp, crie uma aplicação web com entrypoint `node server.mjs` e runtime Node 22 ou superior.
2. Envie o conteúdo de `dist/luxmc-site-host/` para a raiz da aplicação. `server.mjs` e `website/` precisam ficar lado a lado.
3. Crie/conecte um banco SQLite da hospedagem. O painel injeta `DB_PATH`, `SQLITE_PATH` ou `DATABASE_URL`; o servidor aceita qualquer um deles.
4. Configure `AUTH_PEPPER` com pelo menos 32 caracteres, `PUBLIC_ORIGIN=https://luxmc-official-3.sldz.shop` e, se desejar login Microsoft, `MICROSOFT_CLIENT_ID`, `MICROSOFT_CLIENT_SECRET` e `MICROSOFT_REDIRECT_URI`.
5. Inicie a aplicação. As 21 migrações em `website/migrations/` são aplicadas automaticamente na primeira inicialização e registradas em `luxmc_schema_migrations`.
6. Aponte o domínio `luxmc-official-3.sldz.shop` para a aplicação e emita o certificado TLS.
7. Confira `https://luxmc-official-3.sldz.shop/__luxmc/health`: o campo `ok` deve ser `true` e `migrations.applied` deve listar as migrações.

Se o proxy não encaminhar WebSocket, defina `DISABLE_LIVE_STREAM=1`. O launcher continua atualizando a presença por polling REST.

O launcher usa `https://luxmc-official-3.sldz.shop/api/social/` em `src-tauri/src/commands/social.rs`. A API não exige token global embutido: cada instalação cria sua credencial aleatória e o banco armazena apenas o hash.

## Conferir a publicação

- `/api/latest-release` deve retornar a versão e os assets da release pública do GitHub.
- `/download/linux` e `/download/windows` devem redirecionar para assets da release. Se não houver asset adequado ou o GitHub estiver indisponível, o endpoint abre a página oficial de releases, sem baixar arquivo de outra plataforma.
- Abra o launcher em duas instalações, conecte a rede social, procure o nickname e confirme também o código do amigo. Envie e aceite um convite; verifique presença, remoção e expiração depois de fechar uma instalação.
- Compartilhe um mundo LAN com UPnP e teste a entrada pela outra máquina. O roteador precisa oferecer UPnP e IP público acessível; CGNAT não é resolvido por esta implementação. Não há relay de tráfego.
- Teste importação e lançamento de um pack CurseForge e de um `.mrpack`, incluindo cancelamento e reparo de arquivo ausente.

Sem banco configurado, a API retorna 503 com mensagem de configuração pendente. A interface mantém o launcher utilizável e informa o erro de conexão.

## Dados e recuperação

Nicknames e skins são identificadores visuais; não constituem autenticação Microsoft. Convites só passam a compartilhar presença e endereço do mundo depois da aceitação pelo destinatário. A presença expira em 75 segundos; o launcher consulta a cada 25 segundos quando o stream não está ativo. Credenciais permanecem no diretório de dados nativo `social/` e nunca são retornadas ao frontend. Não remova esse diretório se quiser manter a identidade social da instalação.

A atualização de modpacks prepara os arquivos em outra pasta, valida downloads e preserva dados pessoais antes de trocar o caminho da instância em uma transação SQLite. A pasta anterior permanece no disco como backup. Não a remova antes de testar o novo pack. Alterações manuais com o jogo aberto devem ser evitadas.

Antes de atualizar o código do servidor, faça backup do arquivo SQLite pelo painel da hospedagem ou copie o arquivo com a aplicação parada. O backup contém dados de usuários e hashes de credenciais: mantenha-o fora do repositório. Restaurar o código não reverte migrações já aplicadas ao banco.

## Testes locais completos antes de publicar

Execute:

```sh
cargo build --manifest-path src-tauri/Cargo.toml
node tests/native-smoke.mjs --launch
```

O teste nativo é para Linux, usa perfis e banco exclusivos em `/tmp`, baixa o Fabulously Optimized 5.4.1 publicado em ambos os provedores, verifica hashes, arquivos desativados, reparo, importação aninhada, cancelamento e inicialização do Minecraft. Fecha somente os processos de jogo que ele próprio iniciou. Precisa de rede e sessão gráfica; os logs ficam na pasta temporária informada.

Para conferir a API social em HTTP com dois clientes independentes, inicie a prévia local e rode o teste:

```sh
pnpm preview:website
node tests/social-http.mjs http://127.0.0.1:8790
```

O workflow CI valida frontend, website, Rust e build em Linux e Windows, com lockfiles congelados.
