use crate::error::{AppError, AppResult};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputDevice {
    pub device_id: String,
    pub label: String,
    pub default: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioOutputRoute {
    pub device_id: String,
    pub routed_inputs: usize,
}

#[tauri::command]
pub async fn audio_output_devices() -> AppResult<Vec<AudioOutputDevice>> {
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(list_linux_outputs)
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?
    }
    #[cfg(not(target_os = "linux"))]
    {
        Ok(Vec::new())
    }
}

#[tauri::command]
pub async fn audio_set_output_device(device_id: String) -> AppResult<AudioOutputRoute> {
    #[cfg(target_os = "linux")]
    {
        tokio::task::spawn_blocking(move || route_linux_output(&device_id))
            .await
            .map_err(|error| AppError::Internal(error.to_string()))?
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = device_id;
        Err(AppError::NotImplemented(
            "Native output routing is available on Linux only",
        ))
    }
}

#[cfg(target_os = "linux")]
fn pactl(args: &[&str]) -> AppResult<String> {
    let output = std::process::Command::new("pactl")
        .args(args)
        .output()
        .map_err(|error| {
            AppError::InvalidState(format!("Não foi possível executar pactl: {error}"))
        })?;
    if !output.status.success() {
        let error = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(AppError::InvalidState(if error.is_empty() {
            "O serviço de áudio recusou o comando pactl.".into()
        } else {
            format!("O serviço de áudio recusou o comando pactl: {error}")
        }));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(target_os = "linux")]
fn sink_names() -> AppResult<Vec<(String, String)>> {
    let text = pactl(&["-f", "json", "list", "sinks"])?;
    let values: Vec<serde_json::Value> = serde_json::from_str(&text)?;
    let sinks = values
        .into_iter()
        .filter_map(|value| {
            let name = value.get("name")?.as_str()?.trim();
            if name.is_empty() {
                return None;
            }
            let label = value
                .get("description")
                .and_then(serde_json::Value::as_str)
                .filter(|description| !description.trim().is_empty())
                .unwrap_or(name);
            Some((name.to_owned(), label.to_owned()))
        })
        .collect::<Vec<_>>();
    if sinks.is_empty() {
        return Err(AppError::NotFound(
            "O PipeWire/PulseAudio não informou saídas de áudio disponíveis.".into(),
        ));
    }
    Ok(sinks)
}

#[cfg(target_os = "linux")]
fn list_linux_outputs() -> AppResult<Vec<AudioOutputDevice>> {
    let sinks = sink_names()?;
    let default = pactl(&["get-default-sink"])?;
    Ok(sinks
        .into_iter()
        .map(|(device_id, label)| AudioOutputDevice {
            default: device_id == default,
            device_id,
            label,
        })
        .collect())
}

#[cfg(target_os = "linux")]
fn collect_process_tree(root_pid: u32) -> std::collections::HashSet<u32> {
    let mut pids = std::collections::HashSet::from([root_pid]);
    let mut pending = vec![root_pid];
    while let Some(pid) = pending.pop() {
        let task_dir = format!("/proc/{pid}/task");
        let Ok(entries) = std::fs::read_dir(task_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let children = entry.path().join("children");
            let Ok(contents) = std::fs::read_to_string(children) else {
                continue;
            };
            for child in contents
                .split_whitespace()
                .filter_map(|value| value.parse::<u32>().ok())
            {
                if pids.insert(child) {
                    pending.push(child);
                }
            }
        }
    }
    pids
}

#[cfg(target_os = "linux")]
fn sink_inputs_for_processes(pids: &std::collections::HashSet<u32>) -> AppResult<Vec<String>> {
    let text = pactl(&["list", "sink-inputs"])?;
    let mut current_index = None;
    let mut matched = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(index) = line.strip_prefix("Sink Input #") {
            current_index = Some(index.trim().to_owned());
        } else if let Some(value) = line.strip_prefix("application.process.id = ") {
            if value
                .trim()
                .trim_matches('"')
                .parse::<u32>()
                .is_ok_and(|pid| pids.contains(&pid))
            {
                if let Some(index) = current_index.as_ref() {
                    matched.push(index.clone());
                }
            }
        }
    }
    matched.sort_unstable();
    matched.dedup();
    Ok(matched)
}

#[cfg(target_os = "linux")]
fn route_linux_output(device_id: &str) -> AppResult<AudioOutputRoute> {
    let sinks = sink_names()?;
    let default = pactl(&["get-default-sink"])?;
    let target = if device_id.trim().is_empty() {
        default
    } else {
        sinks
            .iter()
            .find(|(name, _)| name == device_id)
            .map(|(name, _)| name.clone())
            .ok_or_else(|| {
                AppError::InvalidInput("A saída selecionada não está disponível.".into())
            })?
    };
    let pids = collect_process_tree(std::process::id());
    for attempt in 0..8 {
        let inputs = sink_inputs_for_processes(&pids)?;
        if !inputs.is_empty() {
            let mut routed = 0;
            for input in inputs {
                pactl(&["move-sink-input", &input, &target])?;
                routed += 1;
            }
            return Ok(AudioOutputRoute {
                device_id: target,
                routed_inputs: routed,
            });
        }
        if attempt < 7 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    Ok(AudioOutputRoute {
        device_id: target,
        routed_inputs: 0,
    })
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{
        collect_process_tree, list_linux_outputs, route_linux_output, sink_inputs_for_processes,
    };
    use std::io::Write;
    use std::process::{Command, Stdio};

    fn silent_wave() -> Vec<u8> {
        let samples = 48_000_u32 * 10;
        let data_size = samples * 4;
        let mut wave = Vec::with_capacity(44 + data_size as usize);
        wave.extend_from_slice(b"RIFF");
        wave.extend_from_slice(&(36 + data_size).to_le_bytes());
        wave.extend_from_slice(b"WAVEfmt ");
        wave.extend_from_slice(&16_u32.to_le_bytes());
        wave.extend_from_slice(&1_u16.to_le_bytes());
        wave.extend_from_slice(&2_u16.to_le_bytes());
        wave.extend_from_slice(&48_000_u32.to_le_bytes());
        wave.extend_from_slice(&192_000_u32.to_le_bytes());
        wave.extend_from_slice(&4_u16.to_le_bytes());
        wave.extend_from_slice(&16_u16.to_le_bytes());
        wave.extend_from_slice(b"data");
        wave.extend_from_slice(&data_size.to_le_bytes());
        wave.resize(44 + data_size as usize, 0);
        wave
    }

    #[test]
    #[ignore = "requires a live PipeWire/PulseAudio session and paplay"]
    fn moves_a_silent_child_stream_to_the_selected_linux_output() {
        let outputs = list_linux_outputs().unwrap();
        let default = outputs.iter().find(|output| output.default).unwrap();
        let target = outputs
            .iter()
            .find(|output| !output.default)
            .unwrap_or(default)
            .device_id
            .clone();
        let directory = tempfile::tempdir().unwrap();
        let wave_path = directory.path().join("silent-output-probe.wav");
        std::fs::File::create(&wave_path)
            .unwrap()
            .write_all(&silent_wave())
            .unwrap();
        let mut playback = Command::new("paplay")
            .arg(&wave_path)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("paplay must be installed for the Linux output routing test");
        std::thread::sleep(std::time::Duration::from_millis(150));
        let route = route_linux_output(&target).unwrap();
        assert!(
            route.routed_inputs > 0,
            "the child audio stream was not found"
        );

        let pids = collect_process_tree(std::process::id());
        let inputs = sink_inputs_for_processes(&pids).unwrap();
        let input = inputs
            .first()
            .expect("the test audio stream must remain active");
        let details = super::pactl(&["list", "sink-inputs"]).unwrap();
        let sink_index = details
            .split("Sink Input #")
            .find(|block| {
                block
                    .lines()
                    .next()
                    .is_some_and(|line| line.trim() == input)
            })
            .and_then(|block| {
                block
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("Sink: "))
            })
            .and_then(|value| value.parse::<u32>().ok())
            .expect("the test stream must expose its routed sink index");
        let sink_list = super::pactl(&["list", "short", "sinks"]).unwrap();
        let routed_name = sink_list
            .lines()
            .find_map(|line| {
                let mut fields = line.split_whitespace();
                let index = fields.next()?.parse::<u32>().ok()?;
                let name = fields.next()?;
                (index == sink_index).then_some(name)
            })
            .expect("the selected output sink must exist");
        assert_eq!(routed_name, target);
        playback.kill().unwrap();
        playback.wait().unwrap();
    }
}
