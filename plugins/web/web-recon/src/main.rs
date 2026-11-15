use imi_core::protocol::{PluginMessage, send_finding, send_log, read_messages, LogLevel, FindingSeverity};
use serde::Serialize;

/// Main entry point for the web-recon Rust plugin
fn main() {
    // Read all JSONL messages from stdin
    let messages = read_messages();

    for msg in &messages {
        match msg {
            PluginMessage::Input { target, flag_regex, options } => {
                // Log start of analysis
                println!("{}", send_log(
                    LogLevel::Info,
                    &format!("Starting web scan of: {}", target)
                ));

                // Simulate scanning based on target type
                if target.starts_with("http://") || target.starts_with("https://") {
                    // Web target - check for common issues
                    println!("{}", send_log(
                        LogLevel::Info,
                        &format!("Analyzing HTTP headers and endpoints for: {}", target)
                    ));

                    // Send finding for HTTP server header
                    println!("{}", send_finding(
                        "HTTP Server Detected",
                        &format!("Server header analysis completed for: {}", target),
                        Some(FindingSeverity::Low)
                    ));

                    // Simulate JWT check if flag_regex provided
                    if let Some(regex) = flag_regex {
                        println!("{}", send_finding(
                            "Flag Pattern Search",
                            &format!("Searched for pattern: {} in: {}", regex, target),
                            Some(FindingSeverity::Medium)
                        ));
                    }
                } else {
                    // Not a URL - inform user
                    println!("{}", send_log(
                        LogLevel::Warn,
                        &format!("Target '{}' does not appear to be a URL", target)
                    ));
                }
            }
            _ => {}
        }
    }

    // Signal completion with exit code 0
    println!("{}", imi_core::protocol::send_exit(0));
}
