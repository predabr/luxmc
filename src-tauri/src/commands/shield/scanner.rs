use super::{ShieldScanResult, ShieldThreat};
use crate::error::{AppError, AppResult};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufReader, Cursor, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const CACHE_MAX: usize = 8192;
const PERSISTED_CACHE_MAX: usize = 4096;
const MAX_JAR_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_CLASS_BYTES: u64 = 16 * 1024 * 1024;
const MAX_SCAN_BYTES: u64 = 512 * 1024 * 1024;
const MAX_ENTRIES: usize = 750_000;
const BUFFER_BYTES: u64 = 16 * 1024 * 1024;
static CLEAN_CACHE: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
struct PersistedClean(HashMap<String, String>);

fn persisted_cache_path(mods_dir: &Path) -> Option<PathBuf> {
    mods_dir.parent().map(|root| root.join(".luxmc").join("shield-scan-cache.json"))
}

fn persisted_load(path: Option<&Path>) -> HashMap<String, String> {
    path.and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<PersistedClean>(&bytes).ok())
        .map(|persisted| persisted.0)
        .unwrap_or_default()
}

fn persisted_remember(
    persisted: &Mutex<HashMap<String, String>>,
    dirty: &std::sync::atomic::AtomicBool,
    path: &Path,
    hash: &str,
) {
    let key = path.to_string_lossy().to_string();
    let mut guard = persisted.lock().unwrap_or_else(|error| error.into_inner());
    if guard.get(&key).map(String::as_str) != Some(hash) {
        dirty.store(true, std::sync::atomic::Ordering::Relaxed);
        guard.insert(key, hash.to_owned());
    }
}

fn persisted_forget(
    persisted: &Mutex<HashMap<String, String>>,
    dirty: &std::sync::atomic::AtomicBool,
    path: &Path,
) {
    let key = path.to_string_lossy().to_string();
    let mut guard = persisted.lock().unwrap_or_else(|error| error.into_inner());
    if guard.remove(&key).is_some() {
        dirty.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

fn persisted_store(persisted: &Mutex<HashMap<String, String>>, path: Option<PathBuf>) {
    let Some(path) = path else { return };
    let guard = persisted.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let temporary = path.with_extension("json.part");
    if let Ok(bytes) = serde_json::to_vec(&PersistedClean(guard.clone())) {
        if std::fs::write(&temporary, &bytes).is_ok() {
            let _ = std::fs::rename(&temporary, &path);
        }
    }
}
trait ArchiveReader: Read + Seek {}
impl<T: Read + Seek> ArchiveReader for T {}

const KNOWN_SHA256: &[&str] = &[
    "1d1aaccdc13244e980c0c024610ecc77ea2674a33a52129edf1bb4ce3b2cc2fc",
];
const KNOWN_SHA1: &[&str] = &[
    "dc43c4685c3f47808ac207d1667cc1eb915b2d82",
    "52d08736543a240b0cbbbf2da03691ae525bb119",
    "6ec85c8112c25abe4a71998eb32480d266408863",
    "c2d0c87a1fe99e3c44a52c48d8bcf65a67b3e9a5",
    "e299bf5a025f5c3fff45d017c3c2f467fa599915",
    "33677ca0e4c565b1f34baa74a79c09a3b690bf41",
    "2db855a7f40c015f8c9ca7cbab69e1f1aafa210b",
    "284a4449e58868036b2bafdfb5a210fd0480ef4a",
    "0c6576bdc6d1b92d581c18f3a150905ad97fa080",
    "c55c3e9d6a4355f36b0710ab189d5131a290df26",
    "32536577d5bb074abd493ad98dc12ccc86f30172",
    "a4b6385d1140c111549d95eab25cb51922eefba2",
];

fn find_from(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    if needle.is_empty() || start >= haystack.len() { return None; }
    memchr::memmem::find(&haystack[start..], needle).map(|offset| start + offset)
}

fn hardcoded_discord_webhook(bytes: &[u8]) -> bool {
    const MARKER: &[u8] = b"/api/webhooks/";
    let mut cursor = 0usize;
    while let Some(found) = find_from(bytes, MARKER, cursor) {
        let rest = &bytes[found + MARKER.len()..];
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        if (15..=25).contains(&digits) && rest.get(digits) == Some(&b'/') {
            let token = &rest[digits + 1..];
            let length = token.iter().take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_' || **byte == b'-').count();
            if length >= 30 { return true; }
        }
        cursor = found + MARKER.len();
    }
    false
}

fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    memchr::memmem::find(bytes, needle).is_some()
}

fn known_hash(sha256: &str, sha1: &str) -> bool {
    KNOWN_SHA256.contains(&sha256) || KNOWN_SHA1.contains(&sha1)
}

fn cache_update(path: &Path, hash: Option<String>) {
    let mut guard = CLEAN_CACHE.lock().unwrap_or_else(|error| error.into_inner());
    let cache = guard.get_or_insert_with(HashMap::new);
    if cache.len() >= CACHE_MAX { cache.clear(); }
    if let Some(hash) = hash { cache.insert(path.to_owned(), hash); } else { cache.remove(path); }
}

const MAX_NESTED_BYTES: u64 = 128 * 1024 * 1024;
const MAX_NESTED_JAR_BYTES: u64 = 64 * 1024 * 1024;
const MAX_NESTED_DEPTH: usize = 5;

#[derive(Default)]
struct Inspection {
    bytecode_bytes: u64,
    nested_bytes: u64,
    entries: usize,
    webhook: bool,
    suspicious_name: bool,
    fractureiser: bool,
    skyrage: bool,
    known_malware: bool,
}

fn inspect_archive<R: Read + Seek>(mut archive: zip::ZipArchive<R>, evidence: &mut Inspection, depth: usize) -> Result<(), String> {
    evidence.entries = evidence.entries.saturating_add(archive.len());
    if evidence.entries > MAX_ENTRIES { return Err("O arquivo excede o limite de entradas da verificação.".into()); }
    let mut executable = Vec::new();
    let mut undecodable_name = false;
    for name in archive.file_names() {
        // zip 9: nomes sao decodificados na leitura; nome indecodificavel
        // forca a varredura por indice abaixo para nao escapar do scan.
        let Ok(name) = name else { undecodable_name = true; continue; };
        let normalized = name.to_ascii_lowercase();
        evidence.suspicious_name |= normalized.rsplit('/').next() == Some("l10.class") || normalized.ends_with("/updater.jar") || normalized == "updater.jar" || normalized.ends_with("/libwebgl64.jar") || normalized == "libwebgl64.jar" || normalized == "lib.jar" || normalized.contains("skyrage");
        if normalized.ends_with(".class") || normalized.ends_with(".jar") { executable.push(name.into_owned()); }
    }
    executable.sort();
    let by_index = undecodable_name;
    let count = if by_index { archive.len() } else { executable.len() };
    for index in 0..count {
        let mut entry = if by_index { archive.by_index(index) } else { archive.by_name(&executable[index]) }.map_err(|error| error.to_string())?;
        let name = String::from_utf8_lossy(entry.name_raw()).to_ascii_lowercase();
        evidence.suspicious_name |= name.rsplit('/').next() == Some("l10.class") || name.ends_with("/updater.jar") || name == "updater.jar" || name.ends_with("/libwebgl64.jar") || name == "libwebgl64.jar" || name == "lib.jar" || name.contains("skyrage");
        let nested = name.ends_with(".jar");
        if !nested && !name.ends_with(".class") { continue; }
        if nested && depth >= MAX_NESTED_DEPTH { return Err("Uma biblioteca interna excede a profundidade segura da verificação.".into()); }
        let maximum = if nested { MAX_NESTED_JAR_BYTES.min(MAX_NESTED_BYTES.saturating_sub(evidence.nested_bytes)) } else { MAX_CLASS_BYTES.min(MAX_SCAN_BYTES.saturating_sub(evidence.bytecode_bytes)) };
        if entry.size() > maximum { return Err(if nested { "Uma biblioteca interna excede o limite seguro da verificação." } else { "O bytecode excede o limite seguro da verificação." }.into()); }
        let mut bytes = Vec::new();
        entry.by_ref().take(maximum + 1).read_to_end(&mut bytes).map_err(|error| error.to_string())?;
        if bytes.len() as u64 > maximum { return Err("O conteúdo descompactado excede o limite seguro da verificação.".into()); }
        if nested {
            evidence.nested_bytes = evidence.nested_bytes.saturating_add(bytes.len() as u64);
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            let sha1 = format!("{:x}", Sha1::digest(&bytes));
            evidence.known_malware |= known_hash(&sha256, &sha1);
            let embedded = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| format!("Biblioteca interna inválida ({name}): {error}"))?;
            inspect_archive(embedded, evidence, depth + 1)?;
        } else {
            evidence.bytecode_bytes = evidence.bytecode_bytes.saturating_add(bytes.len() as u64);
            evidence.webhook |= hardcoded_discord_webhook(&bytes);
            evidence.fractureiser |= (contains(&bytes, b"85.217.144.130") || contains(&bytes, b"107.189.3.101") || contains(&bytes, b"files-8ie.pages.dev")) && (contains(&bytes, b"java/net/URLClassLoader") || contains(&bytes, b"java.net.URLClassLoader"));
            evidence.fractureiser |= contains(&bytes, b"dev/neko/nekoclient") || contains(&bytes, b"dev/neko/nekoinjector") || (contains(&bytes, b"neko.run") && contains(&bytes, b"dev/neko"));
            evidence.skyrage |= contains(&bytes, b"skyrage.de") || contains(&bytes, b"95.214.27.172") || contains(&bytes, b"vmd-gnu") || contains(&bytes, b"microsoft-vm-core") || contains(&bytes, b"MicrosoftEdgeUpdateTaskMachineVM") || contains(&bytes, b"MicrosoftEdgeUpdateTaskMachineCore");
        }
    }
    // zip 9 mantem uma entrada por nome, mas jars legitimos (assinatura,
    // multi-release, shade) repetem nomes. Em vez de bloquear, inspeciona
    // todas as ocorrencias pelo diretorio central: duplicado benigno
    // passa, indicador escondido numa ocorrencia continua critico.
    let distinct = archive.len();
    let directory_start = archive.central_directory_start();
    let mut reader = archive.into_inner();
    inspect_duplicate_entries(&mut reader, directory_start, distinct, evidence, depth)
}

struct CentralEntry {
    name: String,
    method: u16,
    compressed: u64,
    uncompressed: u64,
    offset: u64,
}

fn inspect_duplicate_entries<R: Read + Seek>(reader: &mut R, start: u64, distinct: usize, evidence: &mut Inspection, depth: usize) -> Result<(), String> {
    reader.seek(std::io::SeekFrom::Start(start)).map_err(|error| error.to_string())?;
    let mut headers: Vec<CentralEntry> = Vec::new();
    loop {
        let mut header = [0u8; 46];
        if reader.read_exact(&mut header).is_err() { break; }
        if &header[..4] != b"PK\x01\x02" { break; }
        let read_u16 = |offset: usize| u16::from_le_bytes([header[offset], header[offset + 1]]);
        let read_u32 = |offset: usize| u32::from_le_bytes([header[offset], header[offset + 1], header[offset + 2], header[offset + 3]]);
        let method = read_u16(10);
        let mut compressed = u64::from(read_u32(20));
        let mut uncompressed = u64::from(read_u32(24));
        let name_len = usize::from(read_u16(28));
        let extra_len = usize::from(read_u16(30));
        let comment_len = i64::from(read_u16(32));
        let mut offset = u64::from(read_u32(42));
        let mut name = vec![0u8; name_len];
        reader.read_exact(&mut name).map_err(|error| error.to_string())?;
        let mut extra = vec![0u8; extra_len];
        reader.read_exact(&mut extra).map_err(|error| error.to_string())?;
        reader.seek(std::io::SeekFrom::Current(comment_len)).map_err(|error| error.to_string())?;
        if compressed == 0xffff_ffff || uncompressed == 0xffff_ffff || offset == 0xffff_ffff {
            let mut cursor = 0usize;
            while cursor + 4 <= extra.len() {
                let id = u16::from_le_bytes([extra[cursor], extra[cursor + 1]]);
                let size = usize::from(u16::from_le_bytes([extra[cursor + 2], extra[cursor + 3]]));
                let body = &extra[cursor + 4..(cursor + 4 + size).min(extra.len())];
                if id == 0x0001 {
                    let mut at = 0usize;
                    let mut take = |slot: &mut u64| {
                        if *slot == 0xffff_ffff && at + 8 <= body.len() {
                            *slot = u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
                            at += 8;
                        }
                    };
                    take(&mut uncompressed);
                    take(&mut compressed);
                    take(&mut offset);
                }
                cursor += 4 + size;
            }
        }
        headers.push(CentralEntry { name: String::from_utf8_lossy(&name).into_owned(), method, compressed, uncompressed, offset });
        if headers.len() > MAX_ENTRIES { return Err("O arquivo excede o limite de entradas da verificação.".into()); }
    }
    if headers.len() <= distinct { return Ok(()); }
    evidence.entries = evidence.entries.saturating_add(headers.len() - distinct);
    if evidence.entries > MAX_ENTRIES { return Err("O arquivo excede o limite de entradas da verificação.".into()); }
    let mut scanned: u64 = 0;
    for entry in &headers {
        let name = entry.name.to_ascii_lowercase();
        evidence.suspicious_name |= name.rsplit('/').next() == Some("l10.class") || name.ends_with("/updater.jar") || name == "updater.jar" || name.ends_with("/libwebgl64.jar") || name == "libwebgl64.jar" || name == "lib.jar" || name.contains("skyrage");
        let nested = name.ends_with(".jar");
        if !nested && !name.ends_with(".class") { continue; }
        if nested && depth >= MAX_NESTED_DEPTH { return Err("Uma biblioteca interna excede a profundidade segura da verificação.".into()); }
        let maximum = if nested { MAX_NESTED_JAR_BYTES } else { MAX_CLASS_BYTES };
        if entry.uncompressed > maximum || entry.compressed > maximum + 1024 * 1024 {
            return Err(if nested { "Uma biblioteca interna excede o limite seguro da verificação." } else { "O bytecode excede o limite seguro da verificação." }.into());
        }
        scanned = scanned.saturating_add(entry.uncompressed);
        if scanned > MAX_SCAN_BYTES { return Err("O conteúdo descompactado excede o limite seguro da verificação.".into()); }
        reader.seek(std::io::SeekFrom::Start(entry.offset)).map_err(|error| error.to_string())?;
        let mut local = [0u8; 30];
        reader.read_exact(&mut local).map_err(|error| error.to_string())?;
        if &local[..4] != b"PK\x03\x04" { return Err("O JAR contém uma entrada duplicada ilegível; a verificação não conseguiu inspecionar todas elas.".into()); }
        let skip = i64::from(u16::from_le_bytes([local[26], local[27]])) + i64::from(u16::from_le_bytes([local[28], local[29]]));
        reader.seek(std::io::SeekFrom::Current(skip)).map_err(|error| error.to_string())?;
        let mut packed = vec![0u8; entry.compressed as usize];
        reader.read_exact(&mut packed).map_err(|error| error.to_string())?;
        let mut bytes = Vec::new();
        match entry.method {
            0 => bytes = packed,
            8 => { flate2::read::DeflateDecoder::new(packed.as_slice()).take(maximum + 1).read_to_end(&mut bytes).map_err(|error| error.to_string())?; }
            _ => return Err("O JAR usa um método de compressão que a verificação não consegue inspecionar.".into()),
        }
        if bytes.len() as u64 != entry.uncompressed { return Err("O JAR contém uma entrada duplicada inconsistente; a verificação não conseguiu inspecionar todas elas.".into()); }
        if nested {
            let sha256 = format!("{:x}", Sha256::digest(&bytes));
            let sha1 = format!("{:x}", Sha1::digest(&bytes));
            evidence.known_malware |= known_hash(&sha256, &sha1);
            let embedded = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|error| format!("Biblioteca interna inválida ({name}): {error}"))?;
            inspect_archive(embedded, evidence, depth + 1)?;
        } else {
            evidence.webhook |= hardcoded_discord_webhook(&bytes);
            evidence.fractureiser |= (contains(&bytes, b"85.217.144.130") || contains(&bytes, b"107.189.3.101") || contains(&bytes, b"files-8ie.pages.dev")) && (contains(&bytes, b"java/net/URLClassLoader") || contains(&bytes, b"java.net.URLClassLoader"));
            evidence.fractureiser |= contains(&bytes, b"dev/neko/nekoclient") || contains(&bytes, b"dev/neko/nekoinjector") || (contains(&bytes, b"neko.run") && contains(&bytes, b"dev/neko"));
            evidence.skyrage |= contains(&bytes, b"skyrage.de") || contains(&bytes, b"95.214.27.172") || contains(&bytes, b"vmd-gnu") || contains(&bytes, b"microsoft-vm-core") || contains(&bytes, b"MicrosoftEdgeUpdateTaskMachineVM") || contains(&bytes, b"MicrosoftEdgeUpdateTaskMachineCore");
        }
    }
    Ok(())
}

fn file_stamp(meta: &std::fs::Metadata) -> Option<String> {
    crate::core::launcher::launch_state::metadata_stamp(meta)
}

#[derive(Default)]
struct ScanCounters {
    stamp_hits: std::sync::atomic::AtomicUsize,
    hashed_bytes: std::sync::atomic::AtomicU64,
}

fn cache_entry_hash(entry: &str) -> &str {
    entry.rsplit(':').next().unwrap_or(entry)
}

fn format_cache_entry(stamp: Option<&str>, hash: &str) -> String {
    match stamp {
        Some(s) => format!("{s}:{hash}"),
        None => hash.to_owned(),
    }
}

fn scan_file(
    path: &Path,
    persisted: &Mutex<HashMap<String, String>>,
    persisted_dirty: &std::sync::atomic::AtomicBool,
    counters: &ScanCounters,
) -> Result<Vec<(&'static str, &'static str, &'static str)>, String> {
    let before = std::fs::metadata(path).map_err(|error| error.to_string())?;
    if before.len() > MAX_JAR_BYTES { return Err("O arquivo excede o limite de 8 GiB da verificação.".into()); }
    let stamp = file_stamp(&before);
    let path_key = path.to_string_lossy().to_string();
    let previous_entry = CLEAN_CACHE
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .as_ref()
        .and_then(|cache| cache.get(path))
        .cloned()
        .or_else(|| {
            persisted
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .get(&path_key)
                .cloned()
        });
    #[cfg(unix)]
    if let (Some(stamp), Some(previous)) = (&stamp, &previous_entry) {
        if let Some(hash) = previous.strip_prefix(stamp.as_str()).and_then(|rest| rest.strip_prefix(':')) {
            if hash.len() == 64 && !KNOWN_SHA256.contains(&hash) {
                counters.stamp_hits.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                return Ok(Vec::new());
            }
        }
    }
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let before = file.metadata().map_err(|error| error.to_string())?;
    if file_stamp(&before) != stamp {
        return Err("O arquivo foi alterado durante a verificação. Tente novamente.".into());
    }
    let mut sha256 = Sha256::new();
    let mut sha1 = Sha1::new();
    let mut chunk = [0u8; 64 * 1024];
    let mut hashed = 0u64;
    let mut buffered = (previous_entry.is_none() && before.len() <= BUFFER_BYTES).then(|| Vec::with_capacity(before.len() as usize));
    loop {
        let length = file.read(&mut chunk).map_err(|error| error.to_string())?;
        if length == 0 { break; }
        hashed = hashed.saturating_add(length as u64);
        if hashed > MAX_JAR_BYTES { return Err("O arquivo excede o limite da verificação.".into()); }
        if hashed > BUFFER_BYTES { buffered = None; }
        if let Some(bytes) = &mut buffered { bytes.extend_from_slice(&chunk[..length]); }
        sha256.update(&chunk[..length]);
        sha1.update(&chunk[..length]);
    }
    let after_hash = file.metadata().map_err(|error| error.to_string())?;
    if before.len() != after_hash.len() || before.modified().ok() != after_hash.modified().ok() {
        return Err("O arquivo foi alterado durante a verificação. Tente novamente.".into());
    }
    counters.hashed_bytes.fetch_add(hashed, std::sync::atomic::Ordering::Relaxed);
    let hash = format!("{:x}", sha256.finalize());
    let sha1 = format!("{:x}", sha1.finalize());
    if known_hash(&hash, &sha1) {
        persisted_forget(persisted, persisted_dirty, path);
        return Ok(vec![("critical", "Malware conhecido", "O hash corresponde a um arquivo malicioso documentado pela investigação do Fractureiser.")]);
    }
    let entry_value = format_cache_entry(stamp.as_deref(), &hash);
    let cached = previous_entry.as_ref().is_some_and(|value| cache_entry_hash(value) == hash);
    let persisted_hit = !cached && persisted.lock().unwrap_or_else(|error| error.into_inner()).get(&path_key).is_some_and(|known| cache_entry_hash(known) == hash);
    if cached || persisted_hit {
        cache_update(path, Some(entry_value.clone()));
        persisted_remember(persisted, persisted_dirty, path, &entry_value);
        return Ok(Vec::new());
    }
    file.rewind().map_err(|error| error.to_string())?;
    let reader: Box<dyn ArchiveReader> = match buffered {
        Some(bytes) => Box::new(Cursor::new(bytes)),
        None => Box::new(BufReader::with_capacity(64 * 1024, file.try_clone().map_err(|error| error.to_string())?)),
    };
    let archive = zip::ZipArchive::new(reader).map_err(|error| format!("JAR inválido: {error}"))?;
    let mut evidence = Inspection::default();
    inspect_archive(archive, &mut evidence, 0)?;
    let after = file.metadata().map_err(|error| error.to_string())?;
    if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
        return Err("O arquivo foi alterado durante a verificação. Tente novamente.".into());
    }
    let mut findings = Vec::new();
    if evidence.known_malware { findings.push(("critical", "Malware conhecido", "Uma biblioteca interna corresponde a um hash malicioso documentado.")); }
    if evidence.fractureiser { findings.push(("critical", "Indicadores de Fractureiser", "O bytecode combina indicadores documentados de carregamento remoto do Fractureiser.")); }
    if evidence.skyrage { findings.push(("critical", "Indicadores de SkyRage", "O bytecode contém indicadores documentados do malware SkyRage: C&C skyrage.de, roubo de credenciais ou persistência vmd-gnu.")); }
    if evidence.suspicious_name { findings.push(("warning", "Estrutura suspeita", "O JAR contém L10.class, updater.jar, lib.jar ou libWebGL64.jar, nomes usados pelo SkyRage. O nome isolado não comprova malware; confira a origem do mod.")); }
    if evidence.webhook { findings.push(("warning", "Webhook Discord embutido", "O bytecode embute uma URL completa de webhook do Discord (id e token), capaz de enviar dados para um canal externo. Mods de integração normalmente pedem essa URL na configuração, em vez de trazê-la no código.")); }
    if findings.is_empty() {
        cache_update(path, Some(entry_value.clone()));
        persisted_remember(persisted, persisted_dirty, path, &entry_value);
    } else {
        persisted_forget(persisted, persisted_dirty, path);
    }
    Ok(findings)
}

fn threat(path: &Path, severity: &str, threat_type: &str, description: String) -> ShieldThreat {
    ShieldThreat {
        file_name: path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| "mods".into()),
        file_path: path.to_string_lossy().into_owned(),
        severity: severity.into(),
        code: match threat_type { "Malware conhecido" => "known_malware", "Indicadores de Fractureiser" => "fractureiser", "Indicadores de SkyRage" => "skyrage", "Estrutura suspeita" => "suspicious_structure", "Webhook Discord embutido" => "discord_webhook", _ => "scan_incomplete" }.into(),
        threat_type: threat_type.into(),
        description,
    }
}

pub fn scan_mods_directory(mods_dir: &Path) -> ShieldScanResult {
    let start = std::time::Instant::now();
    let counters = ScanCounters::default();
    let mut paths = Vec::new();
    let mut threats = Vec::new();
    match std::fs::read_dir(mods_dir) {
        Ok(entries) => for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => { threats.push(threat(mods_dir, "warning", "Verificação incompleta", error.to_string())); continue; }
            };
            let path = entry.path();
            if !path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("jar")) { continue; }
            paths.push(path);
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {},
        Err(error) => threats.push(threat(mods_dir, "warning", "Verificação incompleta", error.to_string())),
    }
    paths.sort();
    let persisted_path = persisted_cache_path(mods_dir);
    let persisted: Mutex<HashMap<String, String>> = Mutex::new(persisted_load(persisted_path.as_deref()));
    let persisted_dirty = std::sync::atomic::AtomicBool::new(false);
    if !paths.is_empty() {
        let workers = std::thread::available_parallelism().map_or(1, |count| count.get()).min(8).min(paths.len());
        let next = std::sync::atomic::AtomicUsize::new(0);
        std::thread::scope(|scope| {
            let handles = (0..workers).map(|_| scope.spawn(|| {
                let mut findings = Vec::new();
                while let Some(path) = paths.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    findings.extend(match scan_file(path, &persisted, &persisted_dirty, &counters) {
                    Ok(findings) => {
                        if !findings.is_empty() { cache_update(path, None); }
                        findings.into_iter().map(|(severity, kind, description)| threat(path, severity, kind, description.into())).collect::<Vec<_>>()
                    }
                    Err(error) => {
                        persisted_forget(&persisted, &persisted_dirty, path);
                        cache_update(path, None);
                        let sev = if error.contains("profundidade segura") { "critical" } else { "warning" };
                        vec![threat(path, sev, "Verificação incompleta", error)]
                    }
                    });
                }
                findings
            })).collect::<Vec<_>>();
            for handle in handles {
                match handle.join() {
                    Ok(findings) => threats.extend(findings),
                    Err(_) => threats.push(threat(mods_dir, "warning", "Verificação incompleta", "Uma tarefa de verificação foi interrompida. Tente novamente.".into())),
                }
            }
        });
    }
    {
        let mut guard = persisted.lock().unwrap_or_else(|error| error.into_inner());
        if guard.len() > PERSISTED_CACHE_MAX { guard.clear(); }
    }
    if persisted_dirty.load(std::sync::atomic::Ordering::Relaxed) {
        persisted_store(&persisted, persisted_path);
    }
    threats.sort_by(|first, second| first.file_path.cmp(&second.file_path).then_with(|| first.threat_type.cmp(&second.threat_type)));
    let result = ShieldScanResult { total_scanned: paths.len(), is_clean: threats.is_empty(), threats, scan_time_ms: start.elapsed().as_millis() as u64, purged: false, instance_name: None };
    tracing::info!(target: "launch_timing", "[launch-timing] shield jars={} stamp_hits={} hashed_bytes={} threats={} ms={}", result.total_scanned, counters.stamp_hits.load(std::sync::atomic::Ordering::Relaxed), counters.hashed_bytes.load(std::sync::atomic::Ordering::Relaxed), result.threats.len(), result.scan_time_ms);
    result
}

pub(crate) fn enforce_scan(result: &ShieldScanResult) -> AppResult<()> {
    if let Some(threat) = result.threats.iter().find(|threat| threat.severity == "critical") {
        return Err(AppError::InvalidState(format!("Luxmc Shield bloqueou o lançamento: {} — {}. {}", threat.file_name, threat.threat_type, threat.description)));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
