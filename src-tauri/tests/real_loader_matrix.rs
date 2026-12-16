#![cfg(target_os = "linux")]

use luxmc_lib::core::downloader::ensure_artifact;
use luxmc_lib::core::loaders::{fetch_loader_versions, prepare_loader, PreparedLoader};
use luxmc_lib::core::minecraft::{fetch_version_detail, fetch_version_manifest, VersionDetail};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const MINECRAFT_VERSION: &str = "1.21.1";

fn contains_class(paths: &[PathBuf], class_name: &str) -> bool {
    let entry = format!("{}.class", class_name.replace('.', "/"));
    paths.iter().any(|path| {
        let Ok(file) = std::fs::File::open(path) else {
            return false;
        };
        let Ok(mut archive) = zip::ZipArchive::new(file) else {
            return false;
        };
        let found = archive.by_name(&entry).is_ok();
        found
    })
}

fn contains_class_in_jar(path: &Path, class_name: &str) -> bool {
    contains_class(&[path.to_path_buf()], class_name)
}

async fn download_minecraft_runtime(
    http: &reqwest::Client,
    root: &Path,
    game_version: &str,
) -> (VersionDetail, Vec<PathBuf>, PathBuf) {
    let manifest = fetch_version_manifest(http).await.unwrap();
    let version = manifest
        .versions
        .iter()
        .find(|version| version.id == game_version)
        .unwrap_or_else(|| panic!("Minecraft {game_version} is absent from the version manifest"));
    let detail = fetch_version_detail(http, &version.url).await.unwrap();
    let client = detail.downloads.as_ref().unwrap().client.clone();
    let client_jar = root
        .join("versions")
        .join(&detail.id)
        .join(format!("{}.jar", detail.id));
    ensure_artifact(http, &client_jar, &client.url, client.size, &client.sha1)
        .await
        .unwrap();

    let libraries_dir = root.join("libraries");
    tokio::fs::create_dir_all(&libraries_dir).await.unwrap();
    let mut libraries = Vec::new();
    for library in &detail.libraries {
        let Some(artifact) = library
            .downloads
            .as_ref()
            .and_then(|downloads| downloads.artifact.as_ref())
        else {
            continue;
        };
        let relative =
            luxmc_lib::core::launcher::lib_path_from_name(&PathBuf::new(), &library.name);
        assert!(relative
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_))));
        let destination = libraries_dir.join(relative);
        ensure_artifact(
            http,
            &destination,
            &artifact.url,
            artifact.size,
            &artifact.sha1,
        )
        .await
        .unwrap_or_else(|error| {
            panic!(
                "Minecraft library {} failed to download: {error}",
                library.name
            )
        });
        libraries.push(destination);
    }
    (detail, libraries, client_jar)
}

fn forward_output<R>(output: R, line_tx: tokio::sync::mpsc::Sender<String>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        use tokio::io::AsyncBufReadExt;
        let mut lines = tokio::io::BufReader::new(output).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if line_tx.send(line).await.is_err() {
                break;
            }
        }
    });
}

async fn verify_loader_entrypoint(
    java: &Path,
    loader: &str,
    prepared: &PreparedLoader,
    vanilla_libraries: &[PathBuf],
    client_jar: &Path,
    game_main_class: &str,
    game_args: &[String],
    work_dir: &Path,
) {
    let mut classpath_entries = prepared.classpath_entries.clone();
    classpath_entries.extend(vanilla_libraries.iter().cloned());
    classpath_entries.push(client_jar.to_path_buf());
    let classpath = std::env::join_paths(&classpath_entries).unwrap();
    let mut child = tokio::process::Command::new(java)
        .arg("-Djava.awt.headless=true")
        .arg("-Xverify:all")
        .arg("-Xlog:class+load=info")
        .args(&prepared.jvm_args)
        .arg("-cp")
        .arg(classpath)
        .arg(&prepared.main_class)
        .args(&prepared.game_args)
        .args(game_args)
        .current_dir(work_dir)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap_or_else(|error| panic!("{loader} entrypoint could not be started: {error}"));

    let (line_tx, mut line_rx) = tokio::sync::mpsc::channel(256);
    forward_output(child.stdout.take().unwrap(), line_tx.clone());
    forward_output(child.stderr.take().unwrap(), line_tx.clone());
    drop(line_tx);

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut recent_lines = VecDeque::with_capacity(80);
    loop {
        tokio::select! {
            line = line_rx.recv() => {
                let Some(line) = line else {
                    if tokio::time::Instant::now() >= deadline {
                        let _ = child.kill().await;
                        let _ = child.wait().await;
                        let tail = recent_lines.iter().cloned().collect::<Vec<_>>().join("\n");
                        panic!("{loader} did not load the Minecraft client entrypoint {game_main_class} within 60 seconds: {tail}");
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    continue;
                };
                if line.contains("[class,load]") && line.contains(game_main_class) {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    let tail = recent_lines.iter().cloned().collect::<Vec<_>>().join("\n");
                    assert!(
                        !tail.to_lowercase().contains("couldn't locate the game"),
                        "{loader} could not locate the Minecraft client from its launch classpath: {tail}"
                    );
                    return;
                }
                if line.to_lowercase().contains("couldn't locate the game") {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    panic!("{loader} could not locate the Minecraft client from its launch classpath: {line}");
                }
                if line.to_lowercase().contains("glfwinit failed") {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    return;
                }
                if !line.contains("[class,load]") {
                    recent_lines.push_back(line);
                    if recent_lines.len() > 80 {
                        recent_lines.pop_front();
                    }
                }
                if tokio::time::Instant::now() >= deadline {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    let tail = recent_lines.iter().cloned().collect::<Vec<_>>().join("\n");
                    panic!("{loader} did not load the Minecraft client entrypoint {game_main_class} within 60 seconds: {tail}");
                }
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(50)) => {
                if let Some(status) = child.try_wait().unwrap_or_else(|error| panic!("{loader} entrypoint wait failed: {error}")) {
                    let tail = recent_lines.iter().cloned().collect::<Vec<_>>().join("\n");
                    panic!("{loader} entrypoint exited before loading {game_main_class} ({status}): {tail}");
                }
                if tokio::time::Instant::now() >= deadline {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    let tail = recent_lines.iter().cloned().collect::<Vec<_>>().join("\n");
                    panic!("{loader} did not load the Minecraft client entrypoint {game_main_class} within 60 seconds: {tail}");
                }
            }
        }
    }
}

#[tokio::test]
async fn real_downloads_prepare_vanilla_and_primary_loaders_in_disposable_roots() {
    let temporary = tempfile::tempdir().unwrap();
    let http = reqwest::Client::builder()
        .user_agent("Luxmc native loader integration tests")
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap();

    let vanilla_root = temporary.path().join("vanilla");
    let manifest = fetch_version_manifest(&http).await.unwrap();
    let version = manifest
        .versions
        .iter()
        .find(|version| version.id == MINECRAFT_VERSION)
        .unwrap();
    let detail = fetch_version_detail(&http, &version.url).await.unwrap();
    let client = detail.downloads.as_ref().unwrap().client.clone();
    let client_jar = vanilla_root
        .join("versions")
        .join(&detail.id)
        .join(format!("{}.jar", detail.id));
    ensure_artifact(&http, &client_jar, &client.url, client.size, &client.sha1)
        .await
        .unwrap();
    let game_main_class = detail
        .main_class
        .as_deref()
        .unwrap_or("net.minecraft.client.main.Main")
        .to_owned();
    assert!(contains_class_in_jar(&client_jar, &game_main_class));

    let vanilla_libraries_dir = vanilla_root.join("libraries");
    tokio::fs::create_dir_all(&vanilla_libraries_dir)
        .await
        .unwrap();
    let mut vanilla_libraries = Vec::new();
    for library in &detail.libraries {
        let Some(artifact) = library
            .downloads
            .as_ref()
            .and_then(|downloads| downloads.artifact.as_ref())
        else {
            continue;
        };
        let relative =
            luxmc_lib::core::launcher::lib_path_from_name(&PathBuf::new(), &library.name);
        assert!(relative
            .components()
            .all(|component| matches!(component, std::path::Component::Normal(_))));
        let destination = vanilla_libraries_dir.join(relative);
        ensure_artifact(
            &http,
            &destination,
            &artifact.url,
            artifact.size,
            &artifact.sha1,
        )
        .await
        .unwrap_or_else(|error| {
            panic!(
                "Minecraft library {} failed to download: {error}",
                library.name
            )
        });
        vanilla_libraries.push(destination);
    }

    let mut prepared_loaders: Vec<(String, PreparedLoader)> = Vec::new();
    for loader in ["fabric", "neoforge", "forge", "quilt"] {
        let root = temporary.path().join(loader);
        let libraries = root.join("libraries");
        tokio::fs::create_dir_all(&libraries).await.unwrap();
        let available = fetch_loader_versions(&http, loader, MINECRAFT_VERSION)
            .await
            .unwrap();
        let selected = available.first().unwrap_or_else(|| {
            panic!("{loader} did not publish a loader for Minecraft {MINECRAFT_VERSION}")
        });
        let prepared = prepare_loader(
            &http,
            &libraries,
            loader,
            MINECRAFT_VERSION,
            Some(&selected.id),
        )
        .await
        .unwrap();

        assert!(
            !prepared.main_class.trim().is_empty(),
            "{loader} returned an empty entrypoint"
        );
        assert!(
            !prepared.classpath_entries.is_empty(),
            "{loader} produced no classpath"
        );
        assert!(
            prepared.classpath_entries.iter().all(|path| path.is_file()),
            "{loader} produced a missing classpath artifact"
        );
        assert!(
            contains_class(&prepared.classpath_entries, &prepared.main_class),
            "{loader} entrypoint {} is absent from its downloaded libraries",
            prepared.main_class
        );
        for path in &prepared.classpath_entries {
            let archive =
                zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap_or_else(|error| {
                    panic!(
                        "{loader} produced an invalid library {}: {error}",
                        path.display()
                    )
                });
            assert!(
                !archive.is_empty(),
                "{loader} downloaded an empty library: {}",
                path.display()
            );
        }
        prepared_loaders.push((loader.to_owned(), prepared));
    }

    let java = temporary.path().join("neoforge/installer-java/21/bin/java");
    assert!(
        java.is_file(),
        "NeoForge installer did not prepare an isolated Java 21 runtime"
    );
    let assets_dir = vanilla_root.join("assets");
    tokio::fs::create_dir_all(&assets_dir).await.unwrap();
    for (loader, prepared) in prepared_loaders {
        let game_dir = temporary.path().join(&loader).join("game");
        tokio::fs::create_dir_all(&game_dir).await.unwrap();
        let asset_index = detail.asset_index.as_ref().unwrap();
        let game_args = vec![
            "--username".into(),
            "LuxmcIntegration".into(),
            "--version".into(),
            detail.id.clone(),
            "--gameDir".into(),
            game_dir.to_string_lossy().into_owned(),
            "--assetsDir".into(),
            assets_dir.to_string_lossy().into_owned(),
            "--assetIndex".into(),
            asset_index.id.clone(),
            "--uuid".into(),
            "00000000000000000000000000000000".into(),
            "--accessToken".into(),
            "0".into(),
            "--userType".into(),
            "msa".into(),
            "--versionType".into(),
            "release".into(),
            "--width".into(),
            "854".into(),
            "--height".into(),
            "480".into(),
        ];
        verify_loader_entrypoint(
            &java,
            &loader,
            &prepared,
            &vanilla_libraries,
            &client_jar,
            &game_main_class,
            &game_args,
            &temporary.path().join(&loader),
        )
        .await;
    }
}

#[tokio::test]
async fn real_legacy_neoforge_1_20_1_installs_and_reaches_the_minecraft_client() {
    let temporary = tempfile::tempdir().unwrap();
    let http = reqwest::Client::builder()
        .user_agent("Luxmc native loader integration tests")
        .timeout(std::time::Duration::from_secs(90))
        .build()
        .unwrap();
    let root = temporary.path().join("neoforge-1.20.1");
    let (detail, vanilla_libraries, client_jar) =
        download_minecraft_runtime(&http, &root, "1.20.1").await;
    let versions = fetch_loader_versions(&http, "neoforge", "1.20.1")
        .await
        .unwrap();
    let selected = versions
        .iter()
        .find(|version| version.stable)
        .or_else(|| versions.first())
        .expect("legacy NeoForge catalog returned no 1.20.1 versions");
    assert!(
        selected.id.starts_with("1.20.1-"),
        "legacy catalog returned an unexpected version id: {}",
        selected.id
    );

    let libraries_dir = root.join("libraries");
    tokio::fs::create_dir_all(&libraries_dir).await.unwrap();
    let prepared = prepare_loader(
        &http,
        &libraries_dir,
        "neoforge",
        "1.20.1",
        Some(&selected.id),
    )
    .await
    .unwrap();
    assert!(
        prepared.main_class.contains("BootstrapLauncher"),
        "legacy NeoForge returned unexpected entrypoint: {}",
        prepared.main_class
    );
    assert!(prepared.classpath_entries.iter().all(|path| path.is_file()));
    let java = root.join("installer-java/17/bin/java");
    assert!(
        java.is_file(),
        "legacy NeoForge installer did not provision Java 17"
    );

    let game_dir = root.join("game");
    tokio::fs::create_dir_all(&game_dir).await.unwrap();
    let asset_index = detail.asset_index.as_ref().unwrap();
    let game_args = vec![
        "--username".into(),
        "LuxmcIntegration".into(),
        "--version".into(),
        detail.id.clone(),
        "--gameDir".into(),
        game_dir.to_string_lossy().into_owned(),
        "--assetsDir".into(),
        root.join("assets").to_string_lossy().into_owned(),
        "--assetIndex".into(),
        asset_index.id.clone(),
        "--uuid".into(),
        "00000000000000000000000000000000".into(),
        "--accessToken".into(),
        "0".into(),
        "--userType".into(),
        "msa".into(),
        "--versionType".into(),
        "release".into(),
        "--width".into(),
        "854".into(),
        "--height".into(),
        "480".into(),
    ];
    verify_loader_entrypoint(
        &java,
        "NeoForge 1.20.1",
        &prepared,
        &vanilla_libraries,
        &client_jar,
        detail
            .main_class
            .as_deref()
            .unwrap_or("net.minecraft.client.main.Main"),
        &game_args,
        &root,
    )
    .await;
}
