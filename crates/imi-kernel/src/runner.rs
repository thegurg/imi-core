//! Module execution engine — ported from grass-core::runner.
//!
//! Adds:
//! - a `RunnerAdapter` trait so alternative runners (container, nix) can drop in;
//! - JSONL stream-event parsing before the final `ModuleOutput`;
//! - optional extra CLI arguments forwarded from the manifest.

use imi_module_api::{Manifest, ModuleError, ModuleInput, ModuleOutput, ModuleStatus, StreamEvent};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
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
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            timeout_ms: 30_000,
            max_output_bytes: 1_048_576,
            extra_args: Vec::new(),
        }
    }
}

/// A pluggable runner adapter. The native adapter spawns a local process;
/// future adapters can run modules in containers, Nix shells, or sandboxes.
pub trait RunnerAdapter: Send + Sync {
    fn name(&self) -> &str;
    fn supports(&self, runner: &str) -> bool {
        runner == self.name()
    }
    fn execute(
        &self,
        manifest: &Manifest,
        module_dir: &Path,
        input: &ModuleInput,
        options: &RunOptions,
    ) -> Execution;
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
        run_module(manifest, module_dir, input, options)
    }
}

/// Default run using the native adapter.
pub fn run_module(
    manifest: &Manifest,
    module_dir: &Path,
    input: &ModuleInput,
    options: &RunOptions,
) -> Execution {
    let started = Instant::now();
    let mut errors = Vec::new();

    let module_dir = module_dir
        .canonicalize()
        .unwrap_or_else(|_| module_dir.to_path_buf());
    let entrypoint = module_dir.join(&manifest.entrypoint);

    // Validate entrypoint stays inside the module directory (threat model S-004).
    if !entrypoint.starts_with(&module_dir) {
        errors.push(ModuleError {
            code: "ENTRYPOINT_ESCAPE".to_string(),
            message: "entrypoint resolves outside module directory".to_string(),
            path: Some(entrypoint.display().to_string()),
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

    let mut child = match Command::new(&entrypoint)
        .args(&options.extra_args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .current_dir(&module_dir)
        .spawn()
    {
        Ok(child) => child,
        Err(e) => {
            errors.push(ModuleError {
                code: "SPAWN_FAILED".to_string(),
                message: format!("failed to spawn {}: {e}", entrypoint.display()),
                path: Some(entrypoint.display().to_string()),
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

    // Write the input payload to stdin.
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

    // Wait with timeout.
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
        // Try ModuleOutput first (authoritative final result).
        if let Ok(out) = serde_json::from_str::<ModuleOutput>(line) {
            let validation_errors = crate::validate::validate_output(&out, &manifest.id);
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
        // Then try a stream event.
        if let Ok(event) = serde_json::from_str::<StreamEvent>(line) {
            let validation_errors = crate::validate::validate_stream_event(&event);
            for ve in validation_errors {
                errors.push(ModuleError {
                    code: ve.code,
                    message: ve.message,
                    path: None,
                    recoverable: true,
                });
            }
            stream_events.push(event);
        }
        // Unrecognized lines are ignored (could be plain-text diagnostics).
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

/// Resolve a module directory from a category/id pair.
pub fn module_dir(modules_root: &Path, category: &str, id: &str) -> PathBuf {
    let nested = modules_root.join(category).join(id);
    if nested.exists() {
        nested
    } else {
        modules_root.join(id)
    }
}
