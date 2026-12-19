use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

use tracing_subscriber::fmt::MakeWriter;

const MAX_LOG_BYTES: u64 = 1_048_576;

fn launch_log_path() -> Option<PathBuf> {
    let dirs = directories::ProjectDirs::from("io", "github", "Luxmc")?;
    let dir = dirs.data_dir().join("logs");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("launch-timing.log"))
}

fn append_timing_line(path: &std::path::Path, line: &[u8]) {
    if let Ok(meta) = std::fs::metadata(path) {
        if meta.len() >= MAX_LOG_BYTES {
            let _ = std::fs::rename(path, path.with_extension("log.1"));
        }
    }
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = file.write_all(line);
        if !line.ends_with(b"\n") {
            let _ = file.write_all(b"\n");
        }
    }
}

pub struct LaunchTimingTee {
    path: Option<PathBuf>,
    file_lock: Mutex<()>,
}

impl LaunchTimingTee {
    pub fn new() -> Self {
        Self {
            path: launch_log_path(),
            file_lock: Mutex::new(()),
        }
    }
}

pub struct LaunchTimingWriter<'a> {
    tee: &'a LaunchTimingTee,
    buffer: Vec<u8>,
}

impl Write for LaunchTimingWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.buffer.is_empty() {
            return Ok(());
        }
        let buffer = std::mem::take(&mut self.buffer);
        let _ = std::io::stdout().write_all(&buffer);
        let _ = std::io::stdout().flush();
        if buffer
            .windows(b"[launch-timing]".len())
            .any(|window| window == b"[launch-timing]")
        {
            if let Some(path) = &self.tee.path {
                let _guard = self.tee.file_lock.lock().unwrap_or_else(|e| e.into_inner());
                append_timing_line(path, &buffer);
            }
        }
        Ok(())
    }
}

impl Drop for LaunchTimingWriter<'_> {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

impl<'a> MakeWriter<'a> for LaunchTimingTee {
    type Writer = LaunchTimingWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        LaunchTimingWriter {
            tee: self,
            buffer: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_and_rotates_timing_lines() {
        let dir = std::env::temp_dir().join(format!("luxmc-launch-log-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("launch-timing.log");
        append_timing_line(&path, b"[launch-timing] total=10ms");
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("total=10ms"));
        std::fs::write(&path, "x".repeat((MAX_LOG_BYTES + 16) as usize)).unwrap();
        append_timing_line(&path, b"[launch-timing] total=20ms");
        assert!(std::fs::read_to_string(dir.join("launch-timing.log.1"))
            .unwrap()
            .len()
            >= MAX_LOG_BYTES as usize);
        assert!(std::fs::read_to_string(&path)
            .unwrap()
            .contains("total=20ms"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
