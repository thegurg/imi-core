//! Module execution engine — ported from grass-core::runner.
//!
//! Adds a pluggable adapter system:
//! - `NativeRunner` — direct exec of the module entrypoint
//! - `ContainerRunner` — runs the module in Docker/Podman
//! - `NixRunner` — runs the module in a `nix develop` shell
//!
//! All adapters share the same timeout, output-limit, and contract parsing
//! logic via `execute_command`.

use imi_module_api::{Manifest, ModuleError, ModuleInput, ModuleOutput, ModuleStatus, StreamEvent};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// Execution result.
#[derive(Debug)]
pub struct Execution {
    /// Authoritative parsed output (from the last valid ModuleOutput line).
    pub output: Option<ModuleOutput>,
    /// Any stream events emitted before the final output.
    pub stream_events: Vec<StreamEvent>,
    pub status: ModuleStatus,
    pub errors: Vec<ModuleError>,
    pub duration_ms: u128,
}

/// Options controlling a single module run.
#[derive(Debug, Clone)]
pub struct RunOptions {
    pub timeout_ms: u64,
    pub max_output_bytes: usize,
    pub extra_args: Vec<String>,
    /// Container image for the container adapter (default: rust:slim).
    pub image: String,
    /// Nix flake/shell file for the nix adapter (default: flake.nix).
    pub nix_shell: String,
    /// Optional memory limit in MiB for container runs.
    pub memory_mb: Option<u64>,
    /// Optional CPU quota for container runs.
    pub cpus: Option<f32>,
    /// Generate and apply a seccomp profile from the module's privileges.
    pub apply_seccomp: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            timeout_ms: 30_000,
            max_output_bytes: 1_048_576,
            extra_args: Vec::new(),
            image: "rust:slim".to_string(),
            nix_shell: "flake.nix".to_string(),
            memory_mb: None,
            cpus: None,
            apply_seccomp: false,
        }
    }
}

/// A pluggable runner adapter.
pub trait RunnerAdapter: Send + Sync {
    fn name(&self) -> &str;
    fn execute(
        &self,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution;
}

/// Registry of available runner adapters.
pub struct RunnerRegistry {
    adapters: HashMap<String, Arc<dyn RunnerAdapter>>,
}

impl RunnerRegistry {
    /// Create a registry with the built-in native adapter.
    pub fn new() -> Self {
        let mut registry = Self {
            adapters: HashMap::new(),
        };
        registry.register(Arc::new(NativeRunner));
        registry
    }

    /// Register a custom adapter.
    pub fn register(&mut self, adapter: Arc<dyn RunnerAdapter>) {
        self.adapters.insert(adapter.name().to_string(), adapter);
    }

    /// Check whether an adapter is available.
    pub fn has(&self, name: &str) -> bool {
        self.adapters.contains_key(name)
    }

    /// List adapter names.
    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.adapters.keys().cloned().collect();
        names.sort();
        names
    }

    /// Execute a module using the requested adapter. Unknown adapters fall
    /// back to native with a warning in the execution result.
    pub fn execute(
        &self,
        adapter_name: &str,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution {
        match self.adapters.get(adapter_name) {
            Some(adapter) => adapter.execute(manifest, module_dir, input, options),
            None => {
                let mut exec = NativeRunner.execute(manifest, module_dir, input, options);
                exec.errors.push(ModuleError {
                    code: "RUNNER_FALLBACK".to_string(),
                    message: format!(
                        "runner '{}' not available; fell back to native",
                        adapter_name
                    ),
                    path: None,
                    recoverable: true,
                });
                exec
            }
        }
    }
}

impl Default for RunnerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Native direct-exec adapter (grass ADR-008: no shell interpolation).
pub struct NativeRunner;

impl RunnerAdapter for NativeRunner {
    fn name(&self) -> &str {
        "native"
    }

    fn execute(
        &self,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution {
        let module_dir = module_dir
            .canonicalize()
            .unwrap_or_else(|_| module_dir.to_path_buf());
        let entrypoint = module_dir.join(&manifest.entrypoint);

        if !entrypoint.starts_with(&module_dir) {
            return error_execution(
                "ENTRYPOINT_ESCAPE",
                "entrypoint resolves outside module directory",
                Some(entrypoint.display().to_string()),
            );
        }

        execute_command(
            entrypoint.to_string_lossy().to_string(),
            options.extra_args.clone(),
            &module_dir,
            input,
            options,
            &manifest.id,
        )
    }
}

/// Container adapter (Docker/Podman). Runs the module inside a container with
/// the module directory mounted at /module.
pub struct ContainerRunner {
    engine: String,
}

impl ContainerRunner {
    pub fn new(engine: impl Into<String>) -> Self {
        Self {
            engine: engine.into(),
        }
    }
}

impl Default for ContainerRunner {
    fn default() -> Self {
        let engine = if which("podman").is_some() {
            "podman"
        } else {
            "docker"
        };
        Self::new(engine)
    }
}

impl RunnerAdapter for ContainerRunner {
    fn name(&self) -> &str {
        "container"
    }

    fn execute(
        &self,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution {
        if which(&self.engine).is_none() {
            return error_execution(
                "RUNNER_UNAVAILABLE",
                &format!("container engine '{}' not found on PATH", self.engine),
                None,
            );
        }
        let module_dir = module_dir
            .canonicalize()
            .unwrap_or_else(|_| module_dir.to_path_buf());
        let container_entry = format!("/module/{}", manifest.entrypoint.trim_start_matches("./"));

        let mut args = vec![
            "run".to_string(),
            "--rm".to_string(),
            "-i".to_string(),
            "-v".to_string(),
            format!("{}:/module:ro", module_dir.display()),
            "-w".to_string(),
            "/module".to_string(),
        ];
        if let Some(mb) = options.memory_mb {
            args.push("--memory".to_string());
            args.push(format!("{mb}m"));
        }
        if let Some(cpus) = options.cpus {
            args.push("--cpus".to_string());
            args.push(cpus.to_string());
        }
        // Optionally generate and apply a seccomp profile from privileges.
        let seccomp_file = if options.apply_seccomp {
            let path = std::env::temp_dir().join(format!(
                "imi-seccomp-{}-{}.json",
                manifest.id,
                std::process::id()
            ));
            let profile = crate::sandbox::seccomp_profile(manifest);
            match std::fs::write(&path, profile) {
                Ok(()) => {
                    args.push("--security-opt".to_string());
                    args.push(format!("seccomp={}", path.display()));
                    Some(path)
                }
                Err(e) => {
                    let mut exec = error_execution(
                        "SECCOMP_WRITE_FAILED",
                        &format!("failed to write seccomp profile: {e}"),
                        None,
                    );
                    exec.errors[0].recoverable = true;
                    return exec;
                }
            }
        } else {
            None
        };

        args.push(options.image.clone());
        args.push(container_entry);
        args.extend(options.extra_args.clone());

        let exec = execute_command(
            self.engine.clone(),
            args,
            &module_dir,
            input,
            options,
            &manifest.id,
        );
        if let Some(path) = seccomp_file {
            let _ = std::fs::remove_file(path);
        }
        exec
    }
}

/// Bubblewrap sandbox adapter. Runs the module with no network and isolated
/// PID/IPC/UTS namespaces; the module directory is writable, the rest of the
/// filesystem is read-only.
pub struct BubblewrapRunner;

impl RunnerAdapter for BubblewrapRunner {
    fn name(&self) -> &str {
        "bubblewrap"
    }

    fn execute(
        &self,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution {
        if which("bwrap").is_none() {
            return error_execution("RUNNER_UNAVAILABLE", "bwrap not found on PATH", None);
        }
        let module_dir = module_dir
            .canonicalize()
            .unwrap_or_else(|_| module_dir.to_path_buf());
        let dir = module_dir.to_string_lossy().to_string();
        let entrypoint = format!("{}/{}", dir, manifest.entrypoint.trim_start_matches("./"));

        let mut args = vec![
            "--ro-bind".to_string(),
            "/".to_string(),
            "/".to_string(),
            "--tmpfs".to_string(),
            "/tmp".to_string(),
            "--proc".to_string(),
            "/proc".to_string(),
            "--dev".to_string(),
            "/dev".to_string(),
            "--unshare-net".to_string(),
            "--unshare-pid".to_string(),
            "--unshare-ipc".to_string(),
            "--unshare-uts".to_string(),
            "--bind".to_string(),
            dir.clone(),
            dir.clone(),
            "--chdir".to_string(),
            dir,
            entrypoint,
        ];
        args.extend(options.extra_args.clone());

        execute_command(
            "bwrap".to_string(),
            args,
            &module_dir,
            input,
            options,
            &manifest.id,
        )
    }
}

/// Nix adapter. Runs the module entrypoint inside `nix develop` with the
/// module's flake/shell definition.
pub struct NixRunner;

impl RunnerAdapter for NixRunner {
    fn name(&self) -> &str {
        "nix"
    }

    fn execute(
        &self,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution {
        if which("nix").is_none() {
            return error_execution("RUNNER_UNAVAILABLE", "nix not found on PATH", None);
        }
        let nix_file = module_dir.join(&options.nix_shell);
        if !nix_file.exists() {
            return error_execution(
                "NIX_SHELL_MISSING",
                &format!("{} not found in module directory", options.nix_shell),
                Some(nix_file.display().to_string()),
            );
        }
        let module_dir = module_dir
            .canonicalize()
            .unwrap_or_else(|_| module_dir.to_path_buf());
        let mut args = vec![
            "develop".to_string(),
            format!("path:{}", module_dir.display()),
            "-c".to_string(),
            manifest.entrypoint.clone(),
        ];
        args.extend(options.extra_args.clone());

        execute_command(
            "nix".to_string(),
            args,
            &module_dir,
            input,
            options,
            &manifest.id,
        )
    }
}

/// Build the default registry with native, container, and nix adapters.
pub fn default_registry() -> RunnerRegistry {
    let mut registry = RunnerRegistry::new();
    registry.register(Arc::new(ContainerRunner::default()));
    registry.register(Arc::new(NixRunner));
    registry.register(Arc::new(BubblewrapRunner));
    registry
}

/// Default run using the native adapter (backwards compatible).
pub fn run_module(
    manifest: &Manifest,
    module_dir: &Path,
    input: &ModuleInput,
    options: &RunOptions,
) -> Execution {
    NativeRunner.execute(manifest, module_dir, input, options)
}

/// Spawn a command, write the input payload, enforce limits/timeout, and parse
/// the JSONL stream + final ModuleOutput. Shared by all adapters.
fn execute_command(
    binary: String,
    args: Vec<String>,
    cwd: &Path,
    input: &ModuleInput,
    options: &RunOptions,
    expected_id: &str,
) -> Execution {
    let started = Instant::now();
    let mut errors = Vec::new();

    let mut child = match Command::new(&binary)
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .current_dir(cwd)
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            errors.push(ModuleError {
                code: "SPAWN_FAILED".to_string(),
                message: format!("failed to spawn {}: {e}", binary),
                path: Some(binary),
                recoverable: false,
            });
            return Execution {
                output: None,
                stream_events: Vec::new(),
                status: ModuleStatus::Error,
                errors,
                duration_ms: started.elapsed().as_millis(),
            };
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        match serde_json::to_vec(input) {
            Ok(payload) => {
                if let Err(e) = stdin.write_all(&payload) {
                    errors.push(ModuleError {
                        code: "STDIN_WRITE_FAILED".to_string(),
                        message: e.to_string(),
                        path: None,
                        recoverable: false,
                    });
                }
            }
            Err(e) => {
                errors.push(ModuleError {
                    code: "INPUT_SERIALIZE_FAILED".to_string(),
                    message: e.to_string(),
                    path: None,
                    recoverable: false,
                });
                let _ = child.kill();
                let _ = child.wait();
                return Execution {
                    output: None,
                    stream_events: Vec::new(),
                    status: ModuleStatus::Error,
                    errors,
                    duration_ms: started.elapsed().as_millis(),
                };
            }
        }
    }

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let max = options.max_output_bytes;
    let stdout_handle = thread::spawn(move || read_limited(stdout, max));
    let stderr_handle = thread::spawn(move || read_limited(stderr, max));

    let timeout = Duration::from_millis(options.timeout_ms);
    let mut timed_out = false;
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if started.elapsed() >= timeout {
                    timed_out = true;
                    let _ = child.kill();
                    let _ = child.wait();
                    break None;
                }
                thread::sleep(Duration::from_millis(20));
            }
            Err(e) => {
                errors.push(ModuleError {
                    code: "WAIT_FAILED".to_string(),
                    message: e.to_string(),
                    path: None,
                    recoverable: false,
                });
                break None;
            }
        }
    };

    if timed_out {
        errors.push(ModuleError {
            code: "TIMEOUT".to_string(),
            message: format!("module exceeded timeout {} ms", options.timeout_ms),
            path: None,
            recoverable: false,
        });
    }

    let stdout_bytes = stdout_handle.join().unwrap_or_default();
    let stderr_bytes = stderr_handle.join().unwrap_or_default();

    if stdout_bytes.len() > options.max_output_bytes {
        errors.push(ModuleError {
            code: "OUTPUT_LIMIT".to_string(),
            message: "stdout exceeded limit".to_string(),
            path: None,
            recoverable: false,
        });
    }

    let stderr_text = String::from_utf8_lossy(&stderr_bytes).trim().to_string();
    if !stderr_text.is_empty() {
        errors.push(ModuleError {
            code: "STDERR".to_string(),
            message: stderr_text,
            path: None,
            recoverable: true,
        });
    }

    if timed_out {
        return Execution {
            output: None,
            stream_events: Vec::new(),
            status: ModuleStatus::Error,
            errors,
            duration_ms: started.elapsed().as_millis(),
        };
    }

    if let Some(status) = exit_status {
        if !status.success() {
            errors.push(ModuleError {
                code: "EXIT_NONZERO".to_string(),
                message: format!("module exited with {status}"),
                path: None,
                recoverable: false,
            });
        }
    }

    // Parse stdout: stream events first, final ModuleOutput wins.
    let mut stream_events = Vec::new();
    let mut output = None;
    let text = String::from_utf8_lossy(&stdout_bytes);

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if let Ok(out) = serde_json::from_str::<ModuleOutput>(line) {
            let validation_errors = crate::validate::validate_output(&out, expected_id);
            if validation_errors.is_empty() {
                output = Some(out);
            } else {
                for ve in validation_errors {
                    errors.push(ModuleError {
                        code: ve.code,
                        message: ve.message,
                        path: None,
                        recoverable: false,
                    });
                }
            }
            continue;
        }
        if let Ok(event) = serde_json::from_str::<StreamEvent>(line) {
            for ve in crate::validate::validate_stream_event(&event) {
                errors.push(ModuleError {
                    code: ve.code,
                    message: ve.message,
                    path: None,
                    recoverable: true,
                });
            }
            stream_events.push(event);
        }
    }

    if output.is_none() {
        errors.push(ModuleError {
            code: "OUTPUT_INVALID_JSON".to_string(),
            message: "stdout did not contain a valid ModuleOutput object".to_string(),
            path: None,
            recoverable: false,
        });
    }

    let status = if errors.iter().any(|e| !e.recoverable) && output.is_none() {
        ModuleStatus::Error
    } else if let Some(ref out) = output {
        out.status.clone()
    } else {
        ModuleStatus::Error
    };

    Execution {
        output,
        stream_events,
        status,
        errors,
        duration_ms: started.elapsed().as_millis(),
    }
}

fn error_execution(code: &str, message: &str, path: Option<String>) -> Execution {
    Execution {
        output: None,
        stream_events: Vec::new(),
        status: ModuleStatus::Error,
        errors: vec![ModuleError {
            code: code.to_string(),
            message: message.to_string(),
            path,
            recoverable: false,
        }],
        duration_ms: 0,
    }
}

/// Read at most `max` bytes from a pipe.
fn read_limited<R: Read>(reader: Option<R>, max: usize) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(mut reader) = reader {
        let mut chunk = [0u8; 8192];
        loop {
            match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if buf.len() < max {
                        let take = std::cmp::min(n, max - buf.len());
                        buf.extend_from_slice(&chunk[..take]);
                    }
                }
                Err(_) => break,
            }
        }
    }
    buf
}

/// Minimal PATH lookup without external crates.
fn which(program: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(program))
            .find(|p| p.is_file())
    })
}

/// Resolve a module directory from a category/id pair.
pub fn module_dir(modules_root: &Path, category: &str, id: &str) -> PathBuf {
    let nested = modules_root.join(category).join(id);
    if nested.exists() {
        nested
    } else {
        modules_root.join(id)
    }
}
