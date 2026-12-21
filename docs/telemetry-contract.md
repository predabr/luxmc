# Telemetria opt-in mínima — contrato cliente/backend

Objetivo: saber **onde o LuxMC quebra** (tipo de falha + categoria), sem identificar ninguém.

## Consentimento

- Desligado por padrão (`telemetryOptIn` ausente ou `false` = nada é enviado).
  A chave é nova de propósito: o toggle antigo nascia ligado na tela, então
  nenhum consentimento anterior é reaproveitado — todo mundo começa desligado
  e só envia quem ligar de novo vendo o texto atual.
- O usuário liga em Configurações → Privacidade. Desligar para o envio imediatamente:
  o comando Rust relê a configuração persistida antes de cada envio, então nem um
  frontend com estado velho consegue enviar depois do desligamento.
- Sem prompt, sem toast, sem envio em segundo plano fora dos dois eventos abaixo.

## Eventos (únicos)

| Evento | Quando |
| --- | --- |
| `launch_failed` | `launchGame` falha ao abrir o Minecraft |
| `game_crashed` | Crash Doctor diagnostica um crash do jogo |

## Payload (exatamente estes 6 campos)

```json
{
  "schemaVersion": 1,
  "event": "game_crashed",
  "category": "mod_conflict",
  "appVersion": "4.3.1",
  "os": "linux",
  "arch": "x86_64"
}
```

- `category` é sempre um valor da allowlist fixa: `authentication`, `network_dns`,
  `network_refused`, `network_mod_mismatch`, `mod_conflict`, `out_of_memory`,
  `jvm_option`, `java_version`, `missing_dependency`, `driver_issue`,
  `version_mismatch`, `unknown`. Qualquer outro valor vira `unknown` no cliente;
  mensagem de erro livre nunca sai da máquina.
- Nunca vai: conta, username, e-mail, caminho de arquivo, nome/id de instância,
  log, stack trace, token, IP no payload, nem identificador de instalação.
  Sem ID persistente, a contagem é de **eventos**, não de usuários.
- Limites no cliente: máximo 20 eventos por sessão do launcher e o mesmo
  evento+categoria no máximo 1 vez a cada 5 minutos. Timeout de 5s, falha silenciosa.

## Endpoint esperado do backend

`POST {portal}/api/telemetry/events` — sem autenticação (não mandar token de conta).

O backend (repo privado, fora deste repo) precisa, antes de qualquer release
anunciar coleta:

1. Aceitar só os 6 campos acima, validando `event`/`category` contra a allowlist
   e rejeitando campo extra; corpo máximo de 1 KB; responder `204`.
2. **Não armazenar IP nem User-Agent** e não logar corpo/headers desta rota
   (desligar access log dela). IP só pode ser usado de forma transitória para
   rate limit (ex.: 60 req/hora) e descartado.
3. Guardar só agregados: contagem por dia × evento × categoria × appVersion ×
   os × arch. Sem linha por evento com timestamp preciso.
4. Retenção dos agregados: 90 dias. Painel do dono mostra só os agregados.

Enquanto o endpoint não existir no servidor, o cliente recebe erro/404 e
descarta o evento em silêncio — nada fica fila nem é reenviado depois.
