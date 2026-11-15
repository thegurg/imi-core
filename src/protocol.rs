//! JSONL Protocol for IMI Core <-> Plugin communication
//! 
//! All plugins must read from stdin and write to stdout in JSON Lines format.
//! The core closes stdin after sending the initial payload.
//! 
//! Message format:
//!   {"type": "input", "target": "...", "flag_regex": "...", "options": {...}}
//!   
//!   {"type": "log", "level": "info|warn|error", "msg": "..."}
//!   
//!   {"type": "progress", "percent": 0-100, "msg": "..."}
//!   
//!   {"type": "finding", "title": "...", "data": "..."}
//!   
//!   {"type": "exit", "code": 0} - plugin signaling completion

use serde::{Deserialize, Serialize};
use std::fmt;

/// Types of messages exchanged between core and plugins
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type")]
pub enum PluginMessage {
    /// Initial input payload sent by core to plugin
    #[serde(rename = "input")]
    Input {
        /// Target to analyze (URL, file path, etc.)
        target: String,
        /// Optional flag regex to search for in results
        flag_regex: Option<String>,
        /// Additional options/parameters
        options: PluginOptions,
    },

    /// Log message (info, warn, error)
    #[serde(rename = "log")]
    Log {
        /// Log level
        level: LogLevel,
        /// Message
        msg: String,
    },

    /// Progress update (0-100%)
    #[serde(rename = "progress")]
    Progress {
        /// Progress percentage
        percent: u8,
        /// Description message
        msg: String,
    },

    /// Found item - potential flag, vulnerability, etc.
    #[serde(rename = "finding")]
    Finding {
        /// Title/description of finding
        title: String,
        /// Data/payload associated with finding
        data: String,
        /// Optional severity
        severity: Option<FindingSeverity>,
    },

    /// Plugin completion signal
    #[serde(rename = "exit")]
    Exit {
        /// Exit code
        code: i32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PluginOptions {
    pub threads: Option<u32>,
    pub timeout: Option<u32>,
    pub any: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum FindingSeverity {
    Low,
    Medium,
    High,
    Critical,
}

impl fmt::Display for LogLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LogLevel::Info => write!(f, "info"),
            LogLevel::Warn => write!(f, "warn"),
            LogLevel::Error => write!(f, "error"),
        }
    }
}

impl fmt::Display for FindingSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FindingSeverity::Low => write!(f, "low"),
            FindingSeverity::Medium => write!(f, "medium"),
            FindingSeverity::High => write!(f, "high"),
            FindingSeverity::Critical => write!(f, "critical"),
        }
    }
}

/// Parse a single JSON line from input
pub fn parse_message(line: &str) -> Option<PluginMessage> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    
    let msg: PluginMessage = serde_json::from_str(trimmed).ok()?;
    Some(msg)
}

/// Send an input message to plugin (core -> plugin)
pub fn send_input(target: &str, flag_regex: Option<&str>, options: &PluginOptions) -> String {
    let msg = PluginMessage::Input {
        target: target.to_string(),
        flag_regex: flag_regex.map(|s| s.to_string()),
        options: options.clone(),
    };
    serde_json::to_string(&msg).unwrap()
}

/// Send a log message from plugin (plugin -> core)
pub fn send_log(level: LogLevel, msg: &str) -> String {
    let m = PluginMessage::Log {
        level,
        msg: msg.to_string(),
    };
    serde_json::to_string(&m).unwrap()
}

/// Send progress update from plugin
pub fn send_progress(percent: u8, msg: &str) -> String {
    let m = PluginMessage::Progress {
        percent,
        msg: msg.to_string(),
    };
    serde_json::to_string(&m).unwrap()
}

/// Send finding from plugin to core
pub fn send_finding(title: &str, data: &str, severity: Option<FindingSeverity>) -> String {
    let m = PluginMessage::Finding {
        title: title.to_string(),
        data: data.to_string(),
        severity,
    };
    serde_json::to_string(&m).unwrap()
}

/// Send exit signal from plugin
pub fn send_exit(code: i32) -> String {
    let m = PluginMessage::Exit { code };
    serde_json::to_string(&m).unwrap()
}

/// Read all messages from stdin (core usage)
pub fn read_messages() -> Vec<PluginMessage> {
    use std::io::BufRead;
    
    let stdin = std::io::stdin();
    let mut messages = Vec::new();
    
    for line in stdin.lock().lines() {
        match line {
            Ok(line) => {
                if let Some(msg) = parse_message(&line) {
                    messages.push(msg);
                }
            }
            Err(_) => break,
        }
    }
    
    messages
}

/// Read single message (blocks until one available)
pub fn read_next_message() -> Option<PluginMessage> {
    use std::io::BufRead;
    
    let stdin = std::io::stdin().lock();
    if let Some(Ok(line)) = stdin.lines().next() {
        parse_message(&line)
    } else {
        None
    }
}