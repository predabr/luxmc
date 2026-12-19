use std::{fs, io, path::{Path, PathBuf}};

fn checked_targets(roaming: &Path, local: &Path, documents: &Path) -> io::Result<Vec<PathBuf>> {
    let documents = documents.canonicalize()?;
    let mut targets = Vec::new();
    for (base, relative) in [(roaming,"github/Luxmc"),(roaming,"io.github.luxmc.Luxmc"),(local,"github/Luxmc"),(local,"io.github.luxmc.Luxmc"),(local,"LuxmcRecovery")] {
        let target = base.join(relative);
        if !target.exists() { continue; }
        let canonical_base = base.canonicalize()?;
        let canonical = target.canonicalize()?;
        if canonical == canonical_base || !canonical.starts_with(&canonical_base) || canonical.starts_with(&documents) || documents.starts_with(&canonical) {
            return Err(io::Error::other("Pasta de limpeza inválida. Documentos e projeto foram preservados."));
        }
        targets.push(canonical);
    }
    Ok(targets)
}

pub fn remove_data(roaming: &Path, local: &Path, documents: &Path) -> io::Result<usize> {
    let targets = checked_targets(roaming, local, documents)?;
    for target in &targets { fs::remove_dir_all(target)?; }
    Ok(targets.len())
}

#[cfg(windows)]
fn known_folder(data1: u32, data2: u16, data3: u16, data4: [u8;8]) -> io::Result<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    #[repr(C)] struct Guid { data1:u32, data2:u16, data3:u16, data4:[u8;8] }
    #[link(name="shell32")] unsafe extern "system" { fn SHGetKnownFolderPath(id:*const Guid, flags:u32, token:*mut std::ffi::c_void, path:*mut *mut u16) -> i32; }
    #[link(name="ole32")] unsafe extern "system" { fn CoTaskMemFree(value:*mut std::ffi::c_void); }
    let mut pointer=std::ptr::null_mut();
    let id=Guid{data1,data2,data3,data4};
    if unsafe { SHGetKnownFolderPath(&id,0,std::ptr::null_mut(),&mut pointer) } < 0 || pointer.is_null() { return Err(io::Error::other("Pasta do Windows indisponível")); }
    let mut length=0;
    unsafe { while length<32768 && *pointer.add(length)!=0 {length+=1;} }
    let path=unsafe { std::ffi::OsString::from_wide(std::slice::from_raw_parts(pointer,length)) };
    unsafe { CoTaskMemFree(pointer.cast()); }
    Ok(PathBuf::from(path))
}

pub fn uninstall_data() -> io::Result<usize> {
    #[cfg(windows)] {
        let roaming=known_folder(0x3eb685db,0x65f9,0x4cf6,[0xa0,0x3a,0xe3,0xef,0x65,0x72,0x9f,0x3d])?;
        let local=known_folder(0xf1b32785,0x6fba,0x4fcf,[0x9d,0x55,0x7b,0x8e,0x7f,0x15,0x70,0x91])?;
        let documents=known_folder(0xfdd39ad0,0x238f,0x46af,[0xad,0xb4,0x6c,0x85,0x48,0x03,0x69,0xc7])?;
        let targets = checked_targets(&roaming, &local, &documents)?;
        remove_data(&roaming,&local,&documents)
    }
    #[cfg(not(windows))] { Err(io::Error::other("Limpeza do desinstalador disponível no Windows")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_removes_only_known_data_and_preserves_documents_and_other_apps() {
        let root=std::env::temp_dir().join(format!("luxmc-cleanup-test-{}",std::process::id()));
        let roaming=root.join("roaming");let local=root.join("local");let documents=root.join("documents");
        for directory in [roaming.join("github/Luxmc/data/instances/test"),local.join("LuxmcRecovery"),local.join("OtherApplication"),documents.join("Luxmc/src")] {fs::create_dir_all(directory).unwrap();}
        fs::write(documents.join("Luxmc/src/project.txt"),"keep").unwrap();
        assert_eq!(remove_data(&roaming,&local,&documents).unwrap(),2);
        assert!(!roaming.join("github/Luxmc").exists());
        assert!(local.join("OtherApplication").exists());
        assert_eq!(fs::read_to_string(documents.join("Luxmc/src/project.txt")).unwrap(),"keep");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cleanup_rejects_targets_containing_documents_before_any_removal() {
        let root = std::env::temp_dir().join(format!("luxmc-cleanup-protected-{}", std::process::id()));
        let roaming = root.join("roaming"); let local = root.join("local"); let documents = roaming.join("github/Luxmc/Documents");
        fs::create_dir_all(&documents).unwrap(); fs::create_dir_all(local.join("LuxmcRecovery")).unwrap();
        fs::write(documents.join("project.txt"), "keep").unwrap();
        assert!(remove_data(&roaming, &local, &documents).is_err());
        assert!(local.join("LuxmcRecovery").exists()); assert!(documents.join("project.txt").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
