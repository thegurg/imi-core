//! Module integrity verification (threat model T6).
//!
//! An optional `entrypoint_sha256` in the manifest lets the kernel detect
//! module substitution before execution.

use anyhow::{bail, Context, Result};
use imi_module_api::Manifest;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Compute the SHA-256 hex digest of a file.
pub fn sha256_file(path: impl AsRef<Path>) -> Result<String> {
    let bytes = std::fs::read(path.as_ref())
        .with_context(|| format!("failed to read {}", path.as_ref().display()))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

/// Verify a module's entrypoint hash against its manifest.
///
/// Returns `Ok(())` when no hash is declared (optional feature) or when the
/// computed hash matches. Fails with a clear error on mismatch.
pub fn verify_module(module_dir: &Path, manifest: &Manifest) -> Result<()> {
    let Some(expected) = &manifest.entrypoint_sha256 else {
        return Ok(());
    };
    let path = module_dir.join(&manifest.entrypoint);
    let actual = sha256_file(&path)?;
    if actual != *expected {
        bail!(
            "entrypoint hash mismatch for '{}': expected {}, got {}",
            manifest.id,
            expected,
            actual
        );
    }
    Ok(())
}

/// Helper for module authors: print the hash to paste into a manifest.
pub fn hash_for_manifest(module_dir: &Path, manifest: &Manifest) -> Result<String> {
    sha256_file(module_dir.join(&manifest.entrypoint))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_a_file() {
        let dir = std::env::temp_dir().join(format!("imi-hash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f.bin");
        std::fs::write(&file, b"abc").unwrap();
        let hash = sha256_file(&file).unwrap();
        assert_eq!(
            hash,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
