//! Bundle modules and profiles next to the built imi-web binary so it can be
//! launched from any working directory without flags.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo_root = manifest_dir.join("../..");
    let target_dir = env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| repo_root.join("target"));
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let web_data = target_dir.join(profile).join("web-data");

    for dir in ["modules", "profiles"] {
        let src = repo_root.join(dir);
        let dst = web_data.join(dir);
        println!("cargo:rerun-if-changed={}", src.display());
        if src.exists() {
            let _ = fs::remove_dir_all(&dst);
            copy_dir_skipping_target(&src, &dst).expect("failed to bundle web data");
        }
    }
    let _ = fs::create_dir_all(web_data.join("reports"));
    println!(
        "cargo:rerun-if-changed={}",
        manifest_dir.join("static").display()
    );
}

fn copy_dir_skipping_target(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if name == "target" || name == ".git" {
            continue;
        }
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_skipping_target(&entry.path(), &dst.join(name))?;
        } else if ty.is_file() {
            fs::copy(entry.path(), dst.join(name))?;
        }
    }
    Ok(())
}
