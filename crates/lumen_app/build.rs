// [Diubah oleh Gemini - 2026-12-13] Build script murni Rust Open-Source: ikon hitam OLED + mata idle hijau (#30D158) multi-ukuran + VERSIONINFO v3.0.0

#[path = "../lumen_core/src/icon.rs"]
mod lumen_icon;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../lumen_core/src/icon.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    let ico_path = out_dir.join("lumen.ico");
    let ico_bytes = lumen_icon::generate_lumen_ico(&lumen_icon::LUMEN_ICO_SIZES);
    if fs::write(&ico_path, ico_bytes).is_err() {
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        return;
    };

    let rc_path = out_dir.join("app_oss.rc");
    let res_path = out_dir.join("app_oss.res");
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "\\\\");
    let rc_src = format!(
        r#"1 ICON "{ico_escaped}"

1 VERSIONINFO
FILEVERSION 3,0,0,0
PRODUCTVERSION 3,0,0,0
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Lumen Contributors"
      VALUE "FileDescription", "Lumen Notch — Pure Native Rust Dynamic Island (Open-Source Edition)"
      VALUE "FileVersion", "3.0.0.0"
      VALUE "InternalName", "lumen-notch"
      VALUE "LegalCopyright", "MIT License"
      VALUE "OriginalFilename", "lumen-notch.exe"
      VALUE "ProductName", "Lumen Notch"
      VALUE "ProductVersion", "3.0.0"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    if fs::write(&rc_path, rc_src).is_ok() {
        let status = Command::new(rc_exe)
            .args(["/nologo", "/fo"])
            .arg(&res_path)
            .arg(&rc_path)
            .status();
        if matches!(status, Ok(s) if s.success()) && res_path.is_file() {
            println!("cargo:rustc-link-arg-bin=lumen-notch={}", res_path.display());
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    if let Ok(rd) = fs::read_dir(kits) {
        let mut versions: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        versions.sort();
        for dir in versions.into_iter().rev() {
            let cand = dir.join("x64").join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    None
}