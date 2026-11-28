fn main() {
    println!("cargo:rerun-if-env-changed=LUXMC_BUILD_ID");
    let build_id = std::env::var("LUXMC_BUILD_ID").unwrap_or_default();
    let revision = build_id.split_once('.').and_then(|(run,attempt)| {
        let run = run.parse::<u64>().ok()?;
        let attempt = attempt.parse::<u64>().ok().filter(|value|*value<1000)?;
        run.checked_mul(1000)?.checked_add(attempt).filter(|value|*value<=9_007_199_254_740_991)
    }).unwrap_or(0);
    println!("cargo:rustc-env=LUXMC_BUILD_REVISION={revision}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-lib=psapi");
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
            println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
        } else if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
            // Cargo 1.100+ places OUT_DIR at target/<profile>/build/<pkg>/<hash>/out,
            // whereas tauri-build 2.6 expects 3 parent() hops to reach target/<profile>.
            if let Some(out_dir) = std::env::var_os("OUT_DIR").map(std::path::PathBuf::from) {
                if let Some(build_dir) = out_dir.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                    if build_dir.file_name().is_some_and(|n| n == "build") {
                        let _ = std::fs::create_dir_all(build_dir.join("build"));
                        if let Some(profile_dir) = build_dir.parent() {
                            let wv2_root = build_dir.join("webview2-com-sys");
                            if let Ok(entries) = std::fs::read_dir(&wv2_root) {
                                for entry in entries.flatten() {
                                    let dll = entry.path().join("out").join("x64").join("WebView2Loader.dll");
                                    if dll.is_file() {
                                        let _ = std::fs::copy(&dll, profile_dir.join("WebView2Loader.dll"));
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let windows_attrs = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        tauri_build::WindowsAttributes::new_without_app_manifest()
    } else {
        tauri_build::WindowsAttributes::new()
    };
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows_attrs)).expect("failed to build Tauri resources");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        if let Some(out_dir) = std::env::var_os("OUT_DIR").map(std::path::PathBuf::from) {
            let res_lib = out_dir.join("libresource.a");
            if res_lib.is_file() {
                println!("cargo:rustc-link-arg-tests={}", res_lib.display());
            }
        }
    }
}

