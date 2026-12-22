use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::SystemTime;

static RE_OPTIFINE_CREATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(com\.simibubi\.create[^\n\r]*optifine|optifine[^\n\r]*com\.simibubi\.create|dev\.engine_room\.flywheel[^\n\r]*optifine|com\.jozufozu\.flywheel[^\n\r]*optifine|\bflywheel\b[^\n\r]*\boptifine\b|net\.coderbot\.iris[^\n\r]*\boptifine\b|\bcreate\s+and\s+optifine\b|\boptifine\s+and\s+create\b)").unwrap()
});
static RE_OPTIFINE_SODIUM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\bsodium\b[^\n\r]*\boptifine\b|\boptifine\b[^\n\r]*\bsodium\b)").unwrap()
});
static RE_EMBEDDIUM_RUBIDIUM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\brubidium\b[^\n\r]*\bembeddium\b|\bembeddium\b[^\n\r]*\brubidium\b)").unwrap()
});
static RE_NATIVE_OOM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(insufficient memory for the Java Runtime|os::commit_memory|Native memory allocation|paging file is too small|Failed to reserve shared memory)").unwrap()
});
static RE_OOM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(java\.lang\.OutOfMemoryError|GC overhead limit exceeded)").unwrap()
});
static RE_JVM_OPT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)Unrecognized VM option '([^']+)'").unwrap()
});
static RE_JAVA_VER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)UnsupportedClassVersionError: .* has been compiled by a more recent version of the Java Runtime \(class file version (\d+)").unwrap()
});
static RE_JPMS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)java\.lang\.module\.ResolutionException: Modules ([^\s]+) and ([^\s]+) export package ([^\s]+)").unwrap()
});
static RE_FORGE_DEP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)Mod ID: '([^']+)', Requested by: '([^']+)', Expected range: '[^']*', Actual version: '\[MISSING\]'").unwrap()
});
static RE_DEP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:ModResolutionException|Missing or unsupported mandatory dependencies:).*?requires (?:mod |version )?([a-zA-Z0-9_\-]+)").unwrap()
});
static RE_MIXIN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)MixinApplyError:.*?from mod ([a-zA-Z0-9_\-]+)").unwrap()
});
static RE_GPU: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(GLFW error 65542|WGL: The driver does not appear to support OpenGL|org\.lwjgl\.opengl|vkCreateInstance failed|Mesa:.*error)").unwrap()
});
static RE_BAD_CTOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)Invalid class .+ no constructor taking").unwrap()
});
static RE_CAUGHT_FROM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)Caught exception from (.+?) \(").unwrap()
});
static RE_CAUSE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^Caused by: ([^\n\r]+)").unwrap()
});
static RE_EXCEPTION_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*(?:Caused by:\s*)?([a-zA-Z_$][\w$]*(?:\.[\w$]+)+(?:Exception|Error))(?::\s*([^\n\r]*))?").unwrap()
});

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashDiagnosis {
    pub has_error: bool,
    pub title: String,
    pub message: String,
    pub solution: String,
    pub category: String,
    pub offending_mod: Option<String>,
    pub recommended_action: Option<String>,
    pub log_snippet: Option<String>,
}

impl Default for CrashDiagnosis {
    fn default() -> Self {
        Self {
            has_error: false,
            title: "Nenhum Erro Detectado".to_string(),
            message: "O jogo fechou normalmente ou não foram encontrados erros nos relatórios recentes.".to_string(),
            solution: "Tudo parece em ordem. Você pode iniciar o jogo novamente.".to_string(),
            category: "none".to_string(),
            offending_mod: None,
            recommended_action: None,
            log_snippet: None,
        }
    }
}

pub fn analyze_crash_text(log: &str) -> CrashDiagnosis {
    let trimmed = log.trim();
    if trimmed.is_empty() {
        return CrashDiagnosis::default();
    }

    if trimmed.to_ascii_lowercase().contains("rejected their server side version number during listping") {
        return CrashDiagnosis {
            has_error: true,
            title: "Incompatibilidade de canais de mods".to_string(),
            message: "Durante a consulta a um servidor, canais de rede de mods foram recusados. Isso costuma indicar versões diferentes de Minecraft, loader ou mods entre cliente e servidor, mas essa mensagem sozinha não identifica o mod responsável nem confirma a causa do encerramento.".to_string(),
            solution: "Compare a versão do Minecraft, o loader e as versões dos mods/modpack no cliente e no servidor. Se isso ocorreu apenas ao atualizar a lista de servidores, tente entrar novamente; não remova mods aleatoriamente. Se o jogo continuar fechando, confira o latest.log e o relatório de crash.".to_string(),
            category: "network_mod_mismatch".to_string(),
            offending_mod: None,
            recommended_action: Some("open_folder".to_string()),
            log_snippet: extract_snippet(trimmed, "rejected their server side version number"),
        };
    }

    for (needle, title, message, solution, category) in [
        ("Invalid session", "Sessão de jogo inválida", "O servidor solicitou uma sessão oficial e a sessão enviada não foi aceita.", "Em uma sala privada Luxmc, atualize e reinicie o Minecraft dos dois participantes. Em servidores oficiais, entre novamente com a conta Microsoft que possui o jogo.", "authentication"),
        ("Client shutdown from post-main", "O jogo terminou, mas o processo não fechou", "O watchdog detectou threads ainda abertas depois do encerramento do Minecraft.", "Atualize o launcher e os mods. Abra o relatório de threads para identificar o componente que mantém o processo ativo.", "shutdown"),
        ("UnknownHostException", "Endereço do servidor não resolvido", "O computador não conseguiu resolver o nome do servidor no DNS.", "Confira o endereço e a conexão. Não desative IPv6 automaticamente; teste o domínio e verifique os registros DNS/SRV do servidor.", "network_dns"),
        ("Connection refused", "O destino recusou a conexão", "Não havia um servidor aceitando conexões no endereço e porta usados.", "Abra o mundo em LAN novamente e aguarde a atualização da sala. Verifique se o hospedeiro continua conectado e se a versão e o modpack são compatíveis.", "network_refused"),
    ] {
        if trimmed.to_ascii_lowercase().contains(&needle.to_ascii_lowercase()) {
            return CrashDiagnosis { has_error: true, title: title.into(), message: message.into(), solution: solution.into(), category: category.into(), offending_mod: None, recommended_action: Some("open_folder".into()), log_snippet: extract_snippet(trimmed, needle) };
        }
    }

    if RE_OPTIFINE_CREATE.is_match(trimmed) {
        return CrashDiagnosis {
            has_error: true,
            title: "Incompatibilidade: Create & OptiFine".to_string(),
            message: "O mod Create (e seu motor gráfico Flywheel) é incompatível com o OptiFine. O OptiFine quebra a renderização moderna e causa fechamento imediato do jogo.".to_string(),
            solution: "Desative o OptiFine na lista de mods. Instale o Embeddium (no Forge) ou Sodium (no Fabric) + Oculus/Iris caso queira suporte a shaders.".to_string(),
            category: "mod_conflict".to_string(),
            offending_mod: Some("OptiFine".to_string()),
            recommended_action: Some("disable_optifine".to_string()),
            log_snippet: extract_snippet(trimmed, "OptiFine"),
        };
    }

    if RE_OPTIFINE_SODIUM.is_match(trimmed) {
        return CrashDiagnosis {
            has_error: true,
            title: "Conflito: Sodium & OptiFine".to_string(),
            message: "Sodium e OptiFine realizam modificações concorrentes no motor gráfico e não podem ser usados juntos.".to_string(),
            solution: "Desative o OptiFine e instale o mod Iris Shaders para ter shaders com máximo FPS.".to_string(),
            category: "mod_conflict".to_string(),
            offending_mod: Some("OptiFine".to_string()),
            recommended_action: Some("disable_optifine".to_string()),
            log_snippet: extract_snippet(trimmed, "optifine"),
        };
    }

    if RE_EMBEDDIUM_RUBIDIUM.is_match(trimmed) {
        return CrashDiagnosis {
            has_error: true,
            title: "Mods Duplicados: Rubidium & Embeddium".to_string(),
            message: "Rubidium e Embeddium são versões conflitantes da mesma biblioteca de renderização.".to_string(),
            solution: "Desative o Rubidium na lista de mods e mantenha apenas o Embeddium ativo.".to_string(),
            category: "mod_conflict".to_string(),
            offending_mod: Some("Rubidium".to_string()),
            recommended_action: Some("disable_mod".to_string()),
            log_snippet: extract_snippet(trimmed, "rubidium"),
        };
    }

    if RE_NATIVE_OOM.is_match(trimmed) {
        return CrashDiagnosis {
            has_error: true,
            title: "Memória do Sistema / Paginação Insuficiente (hs_err)".to_string(),
            message: "O sistema operacional não conseguiu reservar a memória pedida pelo Java. Aumentar a RAM alocada (ex: 10–13 GB) PIORA este erro quando há pouca RAM livre ou quando o arquivo de paginação (swap) do Windows está desativado ou pequeno.".to_string(),
            solution: "Reduza a RAM da instância para 4 GB–6 GB (ou use o ajuste seguro abaixo), feche navegadores/programas pesados e ative 'Gerenciar automaticamente o tamanho do arquivo de paginação' na Memória Virtual do Windows.".to_string(),
            category: "native_memory".to_string(),
            offending_mod: None,
            recommended_action: Some("reduce_ram".to_string()),
            log_snippet: extract_snippet(trimmed, "insufficient memory"),
        };
    }

    if RE_OOM.is_match(trimmed) {
        return CrashDiagnosis {
            has_error: true,
            title: "Memória RAM Esgotada (Out of Memory)".to_string(),
            message: "O Minecraft encerrou porque a memória RAM alocada para esta instância esgotou durante o carregamento de texturas e modelos.".to_string(),
            solution: "Aumente a quantidade de RAM nas configurações da instância para pelo menos 6 GB ou 8 GB (ou utilize o Lux Boost para otimizar o consumo).".to_string(),
            category: "out_of_memory".to_string(),
            offending_mod: None,
            recommended_action: Some("increase_ram".to_string()),
            log_snippet: extract_snippet(trimmed, "OutOfMemoryError"),
        };
    }

    if let Some(caps) = RE_JVM_OPT.captures(trimmed) {
        let opt = caps.get(1).map(|m| m.as_str()).unwrap_or("desconhecida");
        return CrashDiagnosis {
            has_error: true,
            title: format!("Opção JVM Inválida: '{opt}'"),
            message: format!("A máquina virtual Java encerrou pois não reconhece a opção '{opt}' nesta versão do Java."),
            solution: "O Luxmc removeu a flag incompatível dos argumentos para você.".to_string(),
            category: "jvm_option".to_string(),
            offending_mod: Some(opt.to_string()),
            recommended_action: Some("fix_jvm_args".to_string()),
            log_snippet: extract_snippet(trimmed, "Unrecognized VM option"),
        };
    }

    if let Some(caps) = RE_JAVA_VER.captures(trimmed) {
        let version_code = caps.get(1).map(|m| m.as_str()).unwrap_or("65");
        let (needed, current) = match version_code {
            "69" => ("Java 25", "Java 21 ou inferior"),
            "68" => ("Java 24", "Java 21 ou inferior"),
            "66" | "67" => ("Java 22/23", "Java 21 ou inferior"),
            "65" => ("Java 21", "Java 17 ou inferior"),
            "61" => ("Java 17", "Java 8 ou 11"),
            "60" => ("Java 16", "Java 8 ou 11"),
            "55" => ("Java 11", "Java 8"),
            "52" => ("Java 8", "Java 7 ou inferior"),
            _ => ("Java mais recente", "versão antiga do Java"),
        };
        return CrashDiagnosis {
            has_error: true,
            title: "Versão do Java Incompatível".to_string(),
            message: format!("Um dos mods requer {needed}, mas a instância está executando com {current}."),
            solution: format!("Altere a versão do Java nas configurações da instância para {needed}."),
            category: "java_version".to_string(),
            offending_mod: None,
            recommended_action: Some("install_java".to_string()),
            log_snippet: extract_snippet(trimmed, "UnsupportedClassVersionError"),
        };
    }

    if let Some(caps) = RE_JPMS.captures(trimmed) {
        let m1 = caps.get(1).map(|m| m.as_str()).unwrap_or("A");
        let m2 = caps.get(2).map(|m| m.as_str()).unwrap_or("B");
        let pkg = caps.get(3).map(|m| m.as_str()).unwrap_or("net.minecraft");
        return CrashDiagnosis {
            has_error: true,
            title: "Conflito de Arquivos Duplicados (JPMS)".to_string(),
            message: format!("Dois arquivos ({m1} e {m2}) exportam simultaneamente o pacote {pkg}."),
            solution: "Verifique a pasta de mods da instância e remova arquivos .jar duplicados ou redundantes.".to_string(),
            category: "mod_conflict".to_string(),
            offending_mod: None,
            recommended_action: Some("open_folder".to_string()),
            log_snippet: extract_snippet(trimmed, "ResolutionException"),
        };
    }

    if let Some(caps) = RE_FORGE_DEP.captures(trimmed) {
        let missing_mod = caps.get(1).map(|m| m.as_str()).unwrap_or("desconhecido");
        let requested_by = caps.get(2).map(|m| m.as_str()).unwrap_or("um mod");
        return CrashDiagnosis {
            has_error: true,
            title: "Mod Faltando no Modpack".to_string(),
            message: format!("O mod '{requested_by}' requer o mod '{missing_mod}', mas ele não foi encontrado na pasta de mods."),
            solution: format!("Use a opção 'Reparar Modpack' na instância ou instale '{missing_mod}' na aba de Mods."),
            category: "missing_dependency".to_string(),
            offending_mod: Some(missing_mod.to_string()),
            recommended_action: Some("repair_modpack".to_string()),
            log_snippet: extract_snippet(trimmed, "MISSING"),
        };
    }

    if let Some(caps) = RE_DEP.captures(trimmed) {
        let dep = caps.get(1).map(|m| m.as_str()).unwrap_or("dependência");
        return CrashDiagnosis {
            has_error: true,
            title: "Mod de Dependência Ausente".to_string(),
            message: format!("Um dos mods instalados requer o mod '{dep}' para funcionar corretamente."),
            solution: format!("Acesse a aba de Mods e instale '{dep}' para resolver a pendência."),
            category: "missing_dependency".to_string(),
            offending_mod: Some(dep.to_string()),
            recommended_action: Some("install_mod".to_string()),
            log_snippet: extract_snippet(trimmed, "requires"),
        };
    }

    if let Some(caps) = RE_MIXIN.captures(trimmed) {
        let mod_name = caps.get(1).map(|m| m.as_str()).unwrap_or("desconhecido");
        return CrashDiagnosis {
            has_error: true,
            title: format!("Falha no Mod '{mod_name}' (Mixin)"),
            message: format!("O mod '{mod_name}' falhou ao injetar suas modificações de código no Minecraft."),
            solution: format!("Desative o mod '{mod_name}' pelo interruptor liga/desliga ou procure por uma versão atualizada."),
            category: "mod_conflict".to_string(),
            offending_mod: Some(mod_name.to_string()),
            recommended_action: Some("disable_mod".to_string()),
            log_snippet: extract_snippet(trimmed, "MixinApplyError"),
        };
    }

    if RE_GPU.is_match(trimmed) {
        return CrashDiagnosis {
            has_error: true,
            title: "Falha de Driver Gráfico (OpenGL / Vulkan)".to_string(),
            message: "O motor gráfico não conseguiu inicializar o contexto de vídeo através do driver atual.".to_string(),
            solution: "Desative a opção de aceleração Vulkan (Zink) nas configurações da instância ou atualize os drivers da sua placa de vídeo.".to_string(),
            category: "driver_issue".to_string(),
            offending_mod: None,
            recommended_action: Some("disable_vulkan".to_string()),
            log_snippet: extract_snippet(trimmed, "GLFW"),
        };
    }

    if RE_BAD_CTOR.is_match(trimmed) {
        let mod_label = RE_CAUGHT_FROM
            .captures(trimmed)
            .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()))
            .unwrap_or_else(|| "um dos mods instalados".to_string());
        return CrashDiagnosis {
            has_error: true,
            title: "Mod incompatível com a versão do Minecraft".to_string(),
            message: format!(
                "O mod \"{mod_label}\" travou ao registrar suas entidades. Isso ocorre quando o .jar foi compilado para outra versão do Minecraft (ou outro loader) daquela configurada nesta instância."
            ),
            solution: "Confira a versão escrita no nome do arquivo do mod (ex.: ...-1.12.2-forge...) e edite a instância para essa mesma versão do Minecraft, ou substitua o .jar por um build compatível com a versão atual.".to_string(),
            category: "version_mismatch".to_string(),
            offending_mod: Some(mod_label),
            recommended_action: Some("fix_mc_version".to_string()),
            log_snippet: extract_snippet(trimmed, "no constructor taking"),
        };
    }

    let legacy_fml_sort_crash = (trimmed.contains("ConcurrentModificationException")
        || trimmed.contains("Comparison method violates its general contract"))
        && (trimmed.contains("ForgeModLoader")
            || trimmed.contains("cpw.mods.fml")
            || trimmed.contains("[FML]"));
    if legacy_fml_sort_crash {
        return CrashDiagnosis {
            has_error: true,
            title: "Forge antigo incompatível com o Java 8 atual".to_string(),
            message: "O Forge Mod Loader antigo (1.6.4/1.7.2 e builds iniciais do 1.7.10) quebra na ordenação de tweakers/coremods com Java 8 update 20 ou mais novo. Não é o modpack: é a combinação Forge antigo + Java 8 moderno.".to_string(),
            solution: "Atualize o LuxMC: ele aplica o LegacyJavaFixer automaticamente nessas versões. Se continuar, coloque legacyjavafixer-1.0.jar na pasta mods da instância ou use Forge 1.6.4 build 1345.".to_string(),
            category: "legacy_forge_java8".to_string(),
            offending_mod: None,
            recommended_action: Some("open_folder".to_string()),
            log_snippet: extract_snippet(trimmed, "ConcurrentModificationException")
                .or_else(|| extract_snippet(trimmed, "Comparison method violates")),
        };
    }

    if trimmed.contains("Exception") || trimmed.contains("Error") || trimmed.contains("FATAL") {
        let summary = stack_summary(trimmed);
        let caught_from = RE_CAUGHT_FROM
            .captures(trimmed)
            .and_then(|c| c.get(1).map(|m| m.as_str().trim().to_string()));
        let (title, message, category) = match &summary {
            Some((exception, detail, frame)) => {
                let short = exception.rsplit('.').next().unwrap_or(exception.as_str());
                let mut message = exception.clone();
                if let Some(detail) = detail.as_ref().filter(|detail| !detail.trim().is_empty()) {
                    message.push_str(": ");
                    message.push_str(detail.trim());
                }
                if let Some(frame) = frame {
                    message.push_str(&format!(" — em {frame}"));
                }
                if let Some(mod_name) = &caught_from {
                    message.push_str(&format!(" (mod: {mod_name})"));
                }
                let category = if short == "NullPointerException" {
                    "null_pointer"
                } else {
                    "unknown"
                };
                (format!("Erro de execução: {short}"), message, category)
            }
            None => (
                "Erro de Execução no Minecraft".to_string(),
                RE_CAUSE
                    .captures_iter(trimmed)
                    .last()
                    .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
                    .unwrap_or_else(|| {
                        "O processo do Minecraft encerrou com código de erro não especificado."
                            .to_string()
                    }),
                "unknown",
            ),
        };
        let snippet_target = summary
            .as_ref()
            .map(|(exception, _, _)| exception.rsplit('.').next().unwrap_or(exception).to_string())
            .unwrap_or_else(|| "Caused by".to_string());

        return CrashDiagnosis {
            has_error: true,
            title,
            message,
            solution: "Confira o trecho do log abaixo: a primeira linha da pilha (at ...) mostra a classe que quebrou. Desative o mod dessa classe ou o mod citado e teste de novo; em Forge 1.6.4/1.7.2, confirme também que o Java é o 8 gerenciado pelo LuxMC.".to_string(),
            category: category.to_string(),
            offending_mod: caught_from,
            recommended_action: Some("open_folder".to_string()),
            log_snippet: extract_snippet(trimmed, &snippet_target)
                .or_else(|| extract_snippet(trimmed, "Caused by")),
        };
    }

    CrashDiagnosis::default()
}

fn stack_summary(log: &str) -> Option<(String, Option<String>, Option<String>)> {
    let captures: Vec<_> = RE_EXCEPTION_LINE.captures_iter(log).collect();
    let chosen = captures
        .iter()
        .rev()
        .find(|caps| {
            caps.get(0)
                .is_some_and(|whole| whole.as_str().trim_start().starts_with("Caused by:"))
        })
        .or_else(|| captures.first())?;
    let exception = chosen.get(1)?.as_str().to_string();
    let detail = chosen.get(2).map(|m| m.as_str().trim().to_string());
    let start = chosen.get(0)?.end();
    let frame = log[start..]
        .lines()
        .take(12)
        .map(str::trim)
        .find(|line| line.starts_with("at "))
        .map(|line| line.trim_start_matches("at ").trim().to_string());
    Some((exception, detail, frame))
}

fn extract_snippet(log: &str, target: &str) -> Option<String> {
    let lines: Vec<&str> = log.lines().collect();
    let lower_target = target.to_lowercase();
    let idx = lines.iter().position(|l| l.to_lowercase().contains(&lower_target))?;
    let start = idx.saturating_sub(2);
    let end = std::cmp::min(lines.len(), idx + 6);
    Some(lines[start..end].join("\n"))
}

fn read_log_tail(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    if len > max_bytes {
        file.seek(SeekFrom::End(-(max_bytes as i64))).ok()?;
    }
    let mut buf = Vec::with_capacity(len.min(max_bytes) as usize);
    file.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn crash_log_candidates(game_dir: &Path) -> Vec<(SystemTime, PathBuf)> {
    let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();

    let crash_dir = game_dir.join("crash-reports");
    if crash_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&crash_dir) {
            let mut reports: Vec<_> = entries
                .flatten()
                .filter(|e| e.path().extension().is_some_and(|ext| ext == "txt"))
                .collect();
            reports.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
            if let Some(latest) = reports.last() {
                let mtime = latest
                    .metadata()
                    .and_then(|m| m.modified())
                    .unwrap_or(SystemTime::UNIX_EPOCH);
                candidates.push((mtime, latest.path()));
            }
        }
    }

    for rel in [
        "logs/luxmc_game.log",
        "logs/stderr_stream.log",
        "logs/latest.log",
        "logs/fml-client-latest.log",
        "logs/ForgeModLoader-client-0.log",
        "fml-client-latest.log",
        "ForgeModLoader-client-0.log",
    ] {
        let path = game_dir.join(rel);
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.is_file() {
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                candidates.push((mtime, path));
            }
        }
    }

    candidates.sort_by(|a, b| b.0.cmp(&a.0));
    candidates
}

pub fn diagnose_instance(game_dir: &Path) -> CrashDiagnosis {
    const MAX_TAIL_BYTES: u64 = 512 * 1024;
    for (_, path) in crash_log_candidates(game_dir) {
        if let Some(content) = read_log_tail(&path, MAX_TAIL_BYTES) {
            let d = analyze_crash_text(&content);
            if d.has_error {
                return d;
            }
        }
    }

    CrashDiagnosis::default()
}

pub fn latest_crash_log(game_dir: &Path) -> Option<(String, String)> {
    const MAX_TAIL_BYTES: u64 = 512 * 1024;
    for (_, path) in crash_log_candidates(game_dir) {
        if let Some(content) = read_log_tail(&path, MAX_TAIL_BYTES) {
            if !content.trim().is_empty() {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "log".to_string());
                return Some((name, content));
            }
        }
    }
    None
}

static RE_JWT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}").unwrap()
});
static RE_BEARER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(bearer\s+)[A-Za-z0-9._~+/=-]+").unwrap()
});
static RE_WEBHOOK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)https://(?:discord(?:app)?\.com|discord\.com)/api/webhooks/\S+").unwrap()
});
static RE_CLI_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(--(?:accessToken|access_token|refreshToken|refresh_token|clientToken|client_token|sessionToken|idToken|token|uuid|username|xuid|clientId|password|apiKey)(?:\s+|=))("[^"]*"|'[^']*'|\S+)"#).unwrap()
});
static RE_JSON_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)("(?:access_token|accessToken|refresh_token|refreshToken|client_token|clientToken|session_token|sessionToken|id_token|password|passwd|api[_-]?key|secret|authorization)"\s*:\s*")[^"]*(")"#).unwrap()
});
static RE_KV_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\b(access_token|accessToken|refresh_token|refreshToken|client_token|clientToken|session_token|sessionToken|id_token|password|passwd|api[_-]?key|secret)(\s*[:=]\s*)("[^"]*"|'[^']*'|[^\s,;\]]+)"#).unwrap()
});
static RE_URL_SECRET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([?&](?:access_token|refresh_token|token|api[_-]?key|password|secret|auth)=)[^&\s]+").unwrap()
});
static RE_EMAIL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}").unwrap()
});
static RE_UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b").unwrap()
});
static RE_PLAYER_UUID: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(UUID of player\s+)\S+(\s+is\s+)\S+").unwrap()
});
static RE_SETTING_USER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)((?:Setting user|Logged in as|Player name|Username|Account)\s*[:=]\s*)\S+").unwrap()
});
static RE_HOME_PATH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)([A-Za-z]:\\Users\\|\\Users\\|/home/|/Users/|/run/media/)[^\\/\s"']+"#).unwrap()
});
static RE_IPV4: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})\b").unwrap()
});

pub fn sanitize_crash_text(input: &str, private_paths: &[&str]) -> String {
    let mut out = input.to_string();
    let mut paths: Vec<&str> = private_paths
        .iter()
        .copied()
        .filter(|path| path.trim().len() > 3)
        .collect();
    paths.sort_by_key(|path| std::cmp::Reverse(path.len()));
    paths.dedup();
    for path in paths {
        out = out.replace(path, "<path>");
        let backslash = path.replace('/', "\\");
        if backslash != path {
            out = out.replace(&backslash, "<path>");
        }
        let slash = path.replace('\\', "/");
        if slash != path {
            out = out.replace(&slash, "<path>");
        }
    }
    out = RE_WEBHOOK.replace_all(&out, "<redacted>").into_owned();
    out = RE_JWT.replace_all(&out, "<redacted>").into_owned();
    out = RE_BEARER.replace_all(&out, "$1<redacted>").into_owned();
    out = RE_CLI_SECRET.replace_all(&out, "$1<redacted>").into_owned();
    out = RE_JSON_SECRET.replace_all(&out, "$1<redacted>$2").into_owned();
    out = RE_KV_SECRET.replace_all(&out, "$1$2<redacted>").into_owned();
    out = RE_URL_SECRET.replace_all(&out, "$1<redacted>").into_owned();
    out = RE_EMAIL.replace_all(&out, "<email>").into_owned();
    out = RE_PLAYER_UUID.replace_all(&out, "$1<player>$2<uuid>").into_owned();
    out = RE_SETTING_USER.replace_all(&out, "$1<player>").into_owned();
    out = RE_UUID.replace_all(&out, "<uuid>").into_owned();
    out = RE_HOME_PATH.replace_all(&out, "$1<user>").into_owned();
    out = RE_IPV4
        .replace_all(&out, |caps: &regex::Captures<'_>| {
            let octets: Vec<u32> = (1..=4)
                .filter_map(|i| caps.get(i).and_then(|m| m.as_str().parse().ok()))
                .collect();
            if octets.len() != 4 || octets.iter().any(|o| *o > 255) {
                return caps[0].to_string();
            }
            if octets[0] == 127 || octets == vec![0, 0, 0, 0] {
                return caps[0].to_string();
            }
            "<ip>".to_string()
        })
        .into_owned();
    out
}

#[derive(Debug, Clone, Default)]
pub struct CrashReportContext {
    pub launcher_version: String,
    pub generated_at: String,
    pub os: String,
    pub arch: String,
    pub mc_version: Option<String>,
    pub loader: Option<String>,
    pub loader_version: Option<String>,
    pub ram_mb: Option<i64>,
    pub mod_names: Vec<String>,
}

pub fn build_crash_report(
    diagnosis: &CrashDiagnosis,
    context: &CrashReportContext,
    log: Option<(&str, &str)>,
    private_paths: &[&str],
) -> String {
    const MAX_LOG_LINES: usize = 300;
    const MAX_LOG_CHARS: usize = 48_000;
    const MAX_MODS: usize = 200;
    let clean = |text: &str| sanitize_crash_text(text, private_paths);
    let mut report = String::new();
    report.push_str("LuxMC crash report\n");
    report.push_str(&format!("launcher: {}\n", clean(&context.launcher_version)));
    if !context.generated_at.is_empty() {
        report.push_str(&format!("generated: {}\n", clean(&context.generated_at)));
    }
    report.push_str(&format!("os: {} ({})\n", clean(&context.os), clean(&context.arch)));
    if let Some(mc) = &context.mc_version {
        report.push_str(&format!("minecraft: {}\n", clean(mc)));
    }
    if let Some(loader) = &context.loader {
        match &context.loader_version {
            Some(version) => report.push_str(&format!("loader: {} {}\n", clean(loader), clean(version))),
            None => report.push_str(&format!("loader: {}\n", clean(loader))),
        }
    }
    if let Some(ram) = context.ram_mb {
        report.push_str(&format!("ram_mb: {ram}\n"));
    }
    report.push_str(&format!("category: {}\n", clean(&diagnosis.category)));
    report.push_str(&format!("title: {}\n", clean(&diagnosis.title)));
    report.push_str(&format!("message: {}\n", clean(&diagnosis.message)));
    report.push_str(&format!("solution: {}\n", clean(&diagnosis.solution)));
    if let Some(mod_name) = &diagnosis.offending_mod {
        report.push_str(&format!("suspected_mod: {}\n", clean(mod_name)));
    }
    if let Some(action) = &diagnosis.recommended_action {
        report.push_str(&format!("recommended_action: {}\n", clean(action)));
    }
    if !context.mod_names.is_empty() {
        let mut mods: Vec<String> = context.mod_names.iter().map(|name| clean(name)).collect();
        mods.sort();
        mods.dedup();
        report.push_str(&format!("\nmods ({}):\n", mods.len()));
        for name in mods.iter().take(MAX_MODS) {
            report.push_str(&format!("- {name}\n"));
        }
        if mods.len() > MAX_MODS {
            report.push_str(&format!("[truncated: {} more mods]\n", mods.len() - MAX_MODS));
        }
    }
    let excerpt = log
        .map(|(_, content)| content)
        .filter(|content| !content.trim().is_empty())
        .or_else(|| diagnosis.log_snippet.as_deref().filter(|snippet| !snippet.trim().is_empty()));
    if let Some(content) = excerpt {
        let source = log.map(|(name, _)| clean(name)).unwrap_or_else(|| "diagnosis snippet".to_string());
        let sanitized = clean(content);
        let lines: Vec<&str> = sanitized.lines().collect();
        let start = lines.len().saturating_sub(MAX_LOG_LINES);
        let mut tail = lines[start..].join("\n");
        let mut truncated = start > 0;
        if tail.chars().count() > MAX_LOG_CHARS {
            tail = tail.chars().skip(tail.chars().count() - MAX_LOG_CHARS).collect();
            truncated = true;
        }
        report.push_str(&format!("\nlog ({source}):\n"));
        if truncated {
            report.push_str("[truncated: showing the end of the log]\n");
        }
        report.push_str(&tail);
        report.push('\n');
    }
    report
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModConflict {
    pub title: String,
    pub description: String,
    pub mod_a: String,
    pub mod_b: String,
    pub recommended_action: String,
    pub file_to_disable: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreLaunchCheckResult {
    pub has_conflicts: bool,
    pub conflicts: Vec<ModConflict>,
    pub duplicates: Vec<String>,
}

pub fn check_mod_conflicts(jar_filenames: &[String]) -> PreLaunchCheckResult {
    check_mod_conflicts_with_paths(jar_filenames, &[])
}

pub fn check_mod_conflicts_with_paths(
    jar_filenames: &[String],
    jar_paths: &[std::path::PathBuf],
) -> PreLaunchCheckResult {
    let mut conflicts = Vec::new();
    let mut duplicates = Vec::new();
    let mut seen_mods: std::collections::HashMap<String, String> = std::collections::HashMap::new();

    let mut has_optifine = None;
    let mut has_iris = None;
    let mut has_oculus = None;
    let mut has_sodium = None;
    let mut has_embeddium = None;
    let mut has_create = None;

    let primary_ids: Vec<Option<String>> = if jar_paths.is_empty() {
        Vec::new()
    } else {
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        let chunk = jar_paths.len().div_ceil(workers).max(1);
        std::thread::scope(|scope| {
            let handles: Vec<_> = jar_paths
                .chunks(chunk)
                .enumerate()
                .map(|(chunk_index, paths)| {
                    let names = jar_filenames.get(chunk_index * chunk..(chunk_index * chunk + paths.len()).min(jar_filenames.len())).unwrap_or(&[]);
                    scope.spawn(move || {
                        paths
                            .iter()
                            .enumerate()
                            .map(|(offset, path)| {
                                if names.get(offset).is_some_and(|name| name.to_lowercase().ends_with(".disabled")) {
                                    return None;
                                }
                                crate::core::mods::validation::primary_ids(path)
                                    .map(|ids| ids.into_iter().collect::<Vec<_>>().join("+"))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|handle| handle.join().unwrap_or_default())
                .collect()
        })
    };

    for (idx, fname) in jar_filenames.iter().enumerate() {
        let lower = fname.to_lowercase();
        if lower.ends_with(".disabled") {
            continue;
        }

        let base = if jar_paths.get(idx).is_some() {
            primary_ids
                .get(idx)
                .cloned()
                .flatten()
                .unwrap_or_else(|| fname.to_lowercase())
        } else {
            let stem = fname.strip_suffix(".jar").unwrap_or(fname).to_lowercase();
            let parts: Vec<&str> = stem.split(&['-', '_'][..]).collect();
            let non_version_parts: Vec<&str> = parts
                .into_iter()
                .take_while(|part| !part.chars().any(|c| c.is_ascii_digit()))
                .collect();
            non_version_parts.join("-")
        };

        const COMMON_SINGLE_PREFIXES: &[&str] = &[
            "fabric", "forge", "neoforge", "quilt", "ftb", "kubejs", "create", 
            "yungs", "macaws", "allthe", "better", "simple"
        ];

        if base.len() >= 3 && !COMMON_SINGLE_PREFIXES.contains(&base.as_str()) {
            if let Some(prev) = seen_mods.get(&base) {
                duplicates.push(format!("Duplicata de mod detectada: '{}' e '{}'", prev, fname));
            } else {
                seen_mods.insert(base, fname.clone());
            }
        }

        if lower.contains("optifine") { has_optifine = Some(fname.clone()); }
        if lower.contains("iris") { has_iris = Some(fname.clone()); }
        if lower.contains("oculus") { has_oculus = Some(fname.clone()); }
        if lower.contains("sodium") { has_sodium = Some(fname.clone()); }
        if lower.contains("embeddium") { has_embeddium = Some(fname.clone()); }
        if lower.contains("create-") || lower.contains("create_") { has_create = Some(fname.clone()); }
    }

    if let (Some(ref opti), Some(ref iris)) = (&has_optifine, &has_iris) {
        conflicts.push(ModConflict {
            title: "Conflito: OptiFine & Iris Shaders".into(),
            description: "Ambos os mods tentam controlar o pipeline de shaders. Executar ambos juntos causa tela preta ou crash imediato.".into(),
            mod_a: opti.clone(),
            mod_b: iris.clone(),
            recommended_action: "Desativar OptiFine (Iris oferece compatibilidade moderna e maior FPS)".into(),
            file_to_disable: opti.clone(),
        });
    }

    if let (Some(ref opti), Some(ref oculus)) = (&has_optifine, &has_oculus) {
        conflicts.push(ModConflict {
            title: "Conflito: OptiFine & Oculus".into(),
            description: "Oculus e OptiFine entram em conflito de inicialização gráfica no Forge/NeoForge.".into(),
            mod_a: opti.clone(),
            mod_b: oculus.clone(),
            recommended_action: "Desativar OptiFine".into(),
            file_to_disable: opti.clone(),
        });
    }

    if let (Some(ref opti), Some(ref sod)) = (&has_optifine, &has_sodium) {
        conflicts.push(ModConflict {
            title: "Conflito: OptiFine & Sodium".into(),
            description: "Sodium e OptiFine reescrevem o motor de renderização concorrentemente.".into(),
            mod_a: opti.clone(),
            mod_b: sod.clone(),
            recommended_action: "Desativar OptiFine (Sodium dobra o FPS do jogo)".into(),
            file_to_disable: opti.clone(),
        });
    }

    if let (Some(ref opti), Some(ref emb)) = (&has_optifine, &has_embeddium) {
        conflicts.push(ModConflict {
            title: "Conflito: OptiFine & Embeddium".into(),
            description: "Embeddium e OptiFine são incompatíveis.".into(),
            mod_a: opti.clone(),
            mod_b: emb.clone(),
            recommended_action: "Desativar OptiFine".into(),
            file_to_disable: opti.clone(),
        });
    }

    if let (Some(ref opti), Some(ref crt)) = (&has_optifine, &has_create) {
        conflicts.push(ModConflict {
            title: "Incompatibilidade: OptiFine & Create (Flywheel)".into(),
            description: "O motor de renderização de engrenagens do Create crasha ao detectar o OptiFine.".into(),
            mod_a: opti.clone(),
            mod_b: crt.clone(),
            recommended_action: "Desativar OptiFine e utilizar Embeddium/Sodium".into(),
            file_to_disable: opti.clone(),
        });
    }

    let has_conflicts = !conflicts.is_empty();
    PreLaunchCheckResult {
        has_conflicts,
        conflicts,
        duplicates,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_shutdown_and_network_failures_have_specific_diagnoses() {
        for (log, category) in [("Failed to log in: Invalid session", "authentication"), ("java.lang.Error: Watchdog (Client shutdown from post-main)", "shutdown"), ("java.net.UnknownHostException: server.example", "network_dns"), ("java.net.ConnectException: Connection refused", "network_refused")] {
            let diagnosis = analyze_crash_text(log);
            assert!(diagnosis.has_error);
            assert_eq!(diagnosis.category, category);
            assert!(!diagnosis.solution.is_empty());
        }
    }

    #[test]
    fn legacy_forge_java8_sort_crash_has_specific_diagnosis() {
        let log = "[ForgeModLoader] Unable to launch\njava.util.ConcurrentModificationException\n\tat java.util.ArrayList$Itr.checkForComodification(ArrayList.java:911)\n\tat cpw.mods.fml.common.launcher.FMLInjectionAndSortingTweaker.injectIntoClassLoader(FMLInjectionAndSortingTweaker.java:72)";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "legacy_forge_java8");
        assert!(diag.solution.contains("LegacyJavaFixer"));
        assert!(diag.log_snippet.unwrap().contains("ConcurrentModificationException"));
    }

    #[test]
    fn bare_null_pointer_report_shows_top_frame_and_mod() {
        let log = "---- Minecraft Crash Report ----\nDescription: Initializing game\n\njava.lang.NullPointerException\n\tat codechicken.core.launch.DepLoader.load(DepLoader.java:42)\n\tat cpw.mods.fml.common.FMLModContainer.constructMod(FMLModContainer.java:462)\nCaught exception from CodeChicken Core (CodeChickenCore)";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "null_pointer");
        assert!(diag.message.contains("codechicken.core.launch.DepLoader.load"), "{}", diag.message);
        assert_eq!(diag.offending_mod.as_deref(), Some("CodeChicken Core"));
        assert!(diag.log_snippet.unwrap().contains("NullPointerException"));
    }

    #[test]
    fn diagnose_instance_reads_legacy_fml_log() {
        let root = tempfile::tempdir().unwrap();
        let logs = root.path().join("logs");
        std::fs::create_dir_all(&logs).unwrap();
        std::fs::write(
            logs.join("fml-client-latest.log"),
            "[ForgeModLoader] Unable to launch\njava.util.ConcurrentModificationException\n\tat cpw.mods.fml.common.launcher.FMLInjectionAndSortingTweaker.injectIntoClassLoader(FMLInjectionAndSortingTweaker.java:72)",
        )
        .unwrap();
        let diag = diagnose_instance(root.path());
        assert!(diag.has_error);
        assert_eq!(diag.category, "legacy_forge_java8");
    }

    #[test]
    fn test_diagnose_optifine_create_conflict() {
        let log = "net.minecraftforge.fml.ModLoadingException: com.simibubi.create and optifine are incompatible";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "mod_conflict");
        assert_eq!(diag.offending_mod.as_deref(), Some("OptiFine"));
    }

    #[test]
    fn test_diagnose_missing_forge_dependency() {
        let log = "Mod ID: 'jei', Requested by: 'atm10', Expected range: '[15.0,)', Actual version: '[MISSING]'";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "missing_dependency");
        assert_eq!(diag.offending_mod.as_deref(), Some("jei"));
        assert_eq!(diag.recommended_action.as_deref(), Some("repair_modpack"));
    }

    #[test]
    fn test_diagnose_out_of_memory() {
        let log = "java.lang.OutOfMemoryError: Java heap space";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "out_of_memory");
        assert_eq!(diag.recommended_action.as_deref(), Some("increase_ram"));
    }

    #[test]
    fn test_diagnose_jpms_conflict() {
        let log = "java.lang.module.ResolutionException: Modules minecraft and _1._21._1 export package net.minecraft.util to module quack";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "mod_conflict");
    }

    #[test]
    fn test_check_mod_conflicts_optifine_iris() {
        let files = vec![
            "OptiFine_1.20.1_HD_U_I6.jar".to_string(),
            "iris-mc1.20.1-1.6.11.jar".to_string(),
            "sodium-fabric-mc1.20.1-0.5.8.jar".to_string(),
        ];
        let res = check_mod_conflicts(&files);
        assert!(res.has_conflicts);
        assert!(res.conflicts.iter().any(|c| c.title.contains("OptiFine & Iris")));
        assert!(res.conflicts.iter().any(|c| c.title.contains("OptiFine & Sodium")));
    }

    #[test]
    fn test_check_mod_conflicts_with_paths_parallel_duplicates() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("luxmc-doctor-parallel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut names = Vec::new();
        let mut paths = Vec::new();
        for index in 0..24 {
            let id = if index == 23 { "mod0".to_string() } else { format!("mod{index}") };
            let name = format!("file{index}.jar");
            let path = dir.join(&name);
            let file = std::fs::File::create(&path).unwrap();
            let mut zip = zip::ZipWriter::new(file);
            zip.start_file("fabric.mod.json", zip::write::SimpleFileOptions::default()).unwrap();
            write!(zip, "{{\"id\":\"{id}\",\"version\":\"1.0\"}}").unwrap();
            zip.finish().unwrap();
            names.push(name);
            paths.push(path);
        }
        let res = check_mod_conflicts_with_paths(&names, &paths);
        assert_eq!(res.duplicates.len(), 1);
        assert!(res.duplicates[0].contains("file0.jar") && res.duplicates[0].contains("file23.jar"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_check_mod_conflicts_duplicates() {
        let files = vec![
            "jei-1.20.1-forge-15.0.0.jar".to_string(),
            "jei-1.20.1-forge-15.1.0.jar".to_string(),
        ];
        let res = check_mod_conflicts(&files);
        assert_eq!(res.duplicates.len(), 1);
    }

    #[test]
    fn test_diagnose_entity_constructor_version_mismatch() {
        let log = "net.minecraftforge.fml.common.LoaderExceptionModCrash: Caught exception from SchnurriTV's Sexmod (sexmod)\nCaused by: java.lang.RuntimeException: Invalid class class com.schnurritv.sexmod.cQ no constructor taking net.minecraft.world.World";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "version_mismatch");
        assert_eq!(diag.recommended_action.as_deref(), Some("fix_mc_version"));
        assert!(diag.offending_mod.as_deref().unwrap().contains("Sexmod"));
    }

    #[test]
    fn test_diagnose_mod_network_channel_rejection_without_guessing_a_mod() {
        let log = "Channels [ponder:main,tacz:handshake] rejected their server side version number during listping";
        let diag = analyze_crash_text(log);
        assert!(diag.has_error);
        assert_eq!(diag.category, "network_mod_mismatch");
        assert_eq!(diag.offending_mod, None);
        assert_eq!(diag.recommended_action.as_deref(), Some("open_folder"));
    }

    #[test]
    fn sanitize_crash_text_redacts_tokens_account_and_personal_paths() {
        let log = concat!(
            "Setting user: StevePlayer\n",
            "UUID of player StevePlayer is 123e4567e89b12d3a456426614174000\n",
            "--username StevePlayer --uuid 123e4567-e89b-12d3-a456-426614174000 --accessToken secret-token-value\n",
            "Authorization: Bearer abc.def.ghi\n",
            "{\"accessToken\":\"json-secret\",\"refresh_token\":\"refresh-secret\"}\n",
            "contact steve@example.com from 203.0.113.7:25565 and 127.0.0.1:25565\n",
            "game dir /run/media/predabr/Jogos/instance/logs/latest.log\n",
            "home /home/predabr/.minecraft and C:\\Users\\Pedro\\AppData\\Roaming\\.minecraft\n",
            "jwt eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.signaturepart123\n",
            "java.lang.OutOfMemoryError: Java heap space"
        );
        let clean = sanitize_crash_text(log, &["/run/media/predabr/Jogos/instance"]);
        for leaked in ["StevePlayer", "secret-token-value", "abc.def.ghi", "json-secret", "refresh-secret", "steve@example.com", "203.0.113.7", "predabr", "Pedro", "123e4567", "signaturepart123"] {
            assert!(!clean.contains(leaked), "leaked {leaked} in:\n{clean}");
        }
        assert!(clean.contains("127.0.0.1:25565"));
        assert!(clean.contains("java.lang.OutOfMemoryError"));
        assert!(clean.contains("<path>/logs/latest.log"));
    }

    #[test]
    fn build_crash_report_is_sanitized_and_bounded() {
        let diagnosis = analyze_crash_text("java.lang.OutOfMemoryError: Java heap space");
        let context = CrashReportContext {
            launcher_version: "4.3.1".into(),
            generated_at: "2026-12-19T22:38:17Z".into(),
            os: "linux".into(),
            arch: "x86_64".into(),
            mc_version: Some("1.21.1".into()),
            loader: Some("fabric".into()),
            loader_version: Some("0.16.0".into()),
            ram_mb: Some(4096),
            mod_names: vec!["sodium.jar".into(), "jei.jar".into()],
        };
        let long_log = (0..400).map(|i| format!("line {i} /home/someone/game")).collect::<Vec<_>>().join("\n");
        let report = build_crash_report(&diagnosis, &context, Some(("latest.log", &long_log)), &[]);
        assert!(report.contains("category: out_of_memory"));
        assert!(report.contains("minecraft: 1.21.1"));
        assert!(report.contains("- jei.jar"));
        assert!(report.contains("[truncated: showing the end of the log]"));
        assert!(!report.contains("someone"));
        assert!(!report.contains("line 0 "));
        assert!(report.contains("line 399"));
    }
}
