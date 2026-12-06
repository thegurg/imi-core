//! # imi-installer — Plugin installation and management
//!
//! Installs modules from Git URLs or local paths, runs build/install hooks
//! declared in the manifest, and removes installed modules.

use anyhow::{bail, Context, Result};
use imi_module_api::Manifest;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Install a module from a Git URL or local directory into `modules_dir`.
pub fn install(modules_dir: &Path, source: &str) -> Result<PathBuf> {
    let is_git = source.starts_with("http://")
        || source.starts_with("https://")
        || source.starts_with("git@")
        || source.starts_with("git://");

    let target_dir = if is_git {
        install_from_git(modules_dir, source)?
    } else {
        install_from_local(modules_dir, source)?
    };

    post_install(&target_dir)?;
    Ok(target_dir)
}

/// Install a module by registry id from a catalog directory.
pub fn install_from_registry(registry_dir: &Path, modules_dir: &Path, id: &str) -> Result<PathBuf> {
    let index = imi_kernel::registry_index::RegistryIndex::from_modules_dir(registry_dir)?;
    let entry = index.find(id).ok_or_else(|| {
        anyhow::anyhow!("module '{}' not found in registry {:?}", id, registry_dir)
    })?;

    let source = registry_dir.join(&entry.path);
    if !source.exists() {
        bail!("registry source missing: {}", source.display());
    }

    let category = if entry.category.is_empty() {
        "misc".to_string()
    } else {
        entry.category.clone()
    };
    let target = modules_dir.join(&category).join(id);

    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    copy_dir_all(&source, &target)
        .with_context(|| format!("failed to copy {} → {}", source.display(), target.display()))?;
    println!("Installed '{}' from registry → {}", id, target.display());
    post_install(&target)?;
    Ok(target)
}

fn install_from_git(modules_dir: &Path, url: &str) -> Result<PathBuf> {
    let repo_name = url
        .rsplit('/')
        .next()
        .unwrap_or("module")
        .trim_end_matches(".git")
        .to_string();
    let target = modules_dir.join(&repo_name);

    if target.exists() {
        fs::remove_dir_all(&target)
            .with_context(|| format!("failed to remove existing {}", target.display()))?;
    }

    println!("Cloning {} → {}", url, target.display());
    let output = Command::new("git")
        .args(["clone", url])
        .arg(&target)
        .output()
        .context("failed to execute git")?;

    if !output.status.success() {
        bail!(
            "git clone failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(target)
}

fn install_from_local(modules_dir: &Path, source: &str) -> Result<PathBuf> {
    let src = Path::new(source);
    if !src.exists() {
        bail!("path does not exist: {}", source);
    }
    let name = src
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let target = modules_dir.join(&name);

    if target.exists() {
        fs::remove_dir_all(&target)?;
    }
    copy_dir_all(src, &target)
        .with_context(|| format!("failed to copy {} → {}", src.display(), target.display()))?;
    println!("Copied {} → {}", src.display(), target.display());
    Ok(target)
}

fn copy_dir_all(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_dir() {
            copy_dir_all(&entry.path(), &dst.join(entry.file_name()))?;
        } else if ty.is_file() {
            fs::copy(entry.path(), dst.join(entry.file_name()))?;
        } else if ty.is_symlink() {
            let target = fs::read_link(entry.path())?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, dst.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn load_manifest(dir: &Path) -> Result<Manifest> {
    let json = dir.join("manifest.json");
    let toml = dir.join("manifest.toml");
    if json.exists() {
        let content = fs::read_to_string(&json)?;
        Ok(serde_json::from_str(&content)?)
    } else if toml.exists() {
        let content = fs::read_to_string(&toml)?;
        Ok(toml::from_str(&content)?)
    } else {
        bail!("no manifest.json or manifest.toml in {}", dir.display())
    }
}

/// Run post-install hooks: build_cmd, then installer_cmd.
fn post_install(dir: &Path) -> Result<()> {
    let manifest = load_manifest(dir)?;
    let validation = imi_kernel::validate::validate_manifest(&manifest);
    if !validation.is_empty() {
        bail!(
            "invalid manifest: {}",
            validation
                .iter()
                .map(|e| format!("{}: {}", e.code, e.message))
                .collect::<Vec<_>>()
                .join("; ")
        );
    }

    if let Some(cmd) = &manifest.build_cmd {
        println!("Running build: {}", cmd);
        let output = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(dir)
            .output()
            .context("failed to run build command")?;
        if output.status.success() {
            println!("Build succeeded");
        } else {
            eprintln!("Build warning: {}", String::from_utf8_lossy(&output.stderr));
        }
    }

    if let Some(cmd) = &manifest.installer_cmd {
        println!("Running installer: {}", cmd);
        let output = Command::new("sh")
            .arg("-c")
            .arg(cmd)
            .current_dir(dir)
            .output()
            .context("failed to run installer")?;
        if output.status.success() {
            println!("Installer succeeded");
        } else {
            eprintln!(
                "Installer warning: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    Ok(())
}

/// Remove an installed module by id, searching category subdirectories.
pub fn remove(modules_dir: &Path, id: &str) -> Result<()> {
    // Try nested category/id paths first.
    if let Some(found) = imi_kernel::registry::find_module(modules_dir, id)? {
        let dir = found.module_dir;
        fs::remove_dir_all(&dir).with_context(|| format!("failed to remove {}", dir.display()))?;
        println!("Removed module '{}' ({})", id, dir.display());
        return Ok(());
    }
    // Fall back to flat layout.
    let flat = modules_dir.join(id);
    if flat.exists() {
        fs::remove_dir_all(&flat)?;
        println!("Removed module '{}' ({})", id, flat.display());
        return Ok(());
    }
    bail!("module not found: {}", id)
}

/// Create a new module skeleton with a manifest and language boilerplate.
pub fn new_module(modules_dir: &Path, category: &str, id: &str, language: &str) -> Result<PathBuf> {
    if !id
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        bail!("module id must match [a-z0-9-]+");
    }
    let supported = ["rust", "go", "python", "shell", "any"];
    if !supported.contains(&language) {
        bail!(
            "unsupported language: {} (supported: {})",
            language,
            supported.join(", ")
        );
    }

    let dir = modules_dir.join(category).join(id);
    if dir.exists() {
        bail!("module already exists: {}", dir.display());
    }
    fs::create_dir_all(&dir)?;
    fs::create_dir_all(dir.join("bin"))?;

    let (entrypoint, build_cmd) = match language {
        "rust" => (
            "bin/module",
            Some("cargo build --release && cp target/release/module bin/module"),
        ),
        "go" => ("bin/module", Some("go build -o bin/module main.go")),
        "python" => ("bin/module", None),
        "shell" => ("bin/module", None),
        _ => ("bin/module", None),
    };

    let manifest = Manifest {
        contract_version: imi_module_api::CONTRACT_VERSION.to_string(),
        id: id.to_string(),
        version: "0.1.0".to_string(),
        name: id.to_string(),
        description: format!("{} module for imi-core", id),
        module_type: imi_module_api::ModuleType::Audit,
        entrypoint: entrypoint.to_string(),
        category: Some(category.to_string()),
        language: language.to_string(),
        supported_targets: vec![imi_module_api::SupportedTarget {
            os: "linux".to_string(),
            distro: None,
            versions: vec![],
            roles: vec![],
        }],
        privileges: imi_module_api::Privileges::default(),
        timeout_ms: 30_000,
        tags: vec![category.to_string()],
        build_cmd: build_cmd.map(|s| s.to_string()),
        doctor_cmd: None,
        installer_cmd: None,
        runner: "native".to_string(),
        entrypoint_sha256: None,
        args: vec![],
    };

    let manifest_json = serde_json::to_string_pretty(&manifest)?;
    fs::write(dir.join("manifest.json"), manifest_json)?;

    // Minimal boilerplate entrypoint that reads ModuleInput and emits ModuleOutput.
    let script = match language {
        "python" | "any" | "shell" => format!(
            "#!/usr/bin/env python3\n\"\"\"{} module for imi-core.\"\"\"\nimport json, sys\n\ndef main():\n    data = json.loads(sys.stdin.read())\n    print(json.dumps({{\n        \"contract_version\": data.get(\"contract_version\", \"1.0\"),\n        \"module_id\": \"{}\",\n        \"module_version\": \"0.1.0\",\n        \"status\": \"ok\",\n        \"findings\": [],\n        \"errors\": [],\n    }}))\n\nif __name__ == \"__main__\":\n    main()\n",
            id, id
        ),
        _ => format!(
            "#!/usr/bin/env sh\n# {} module for imi-core (replace with real implementation).\ncat > /dev/null\nprintf '%s\\n' '{{\"contract_version\":\"1.0\",\"module_id\":\"{}\",\"module_version\":\"0.1.0\",\"status\":\"ok\",\"findings\":[],\"errors\":[]}}'\n",
            id, id
        ),
    };
    fs::write(dir.join("bin").join("module"), script)?;
    set_executable(&dir.join("bin").join("module"))?;

    println!("Created module skeleton: {}", dir.display());
    Ok(dir)
}

#[cfg(unix)]
fn set_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms)?;
    Ok(())
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> Result<()> {
    Ok(())
}
