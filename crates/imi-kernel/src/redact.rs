//! Secret-redaction filters for findings (threat model T4).
//!
//! Findings and evidence must never leak passwords, tokens, private keys,
//! or cloud credentials into reports or logs. This module applies conservative
//! regex-based redaction to all human-readable strings in a `Finding`.

use imi_module_api::Finding;
use regex::Regex;
use std::sync::OnceLock;

struct Patterns {
    credential: Regex,
    pem: Regex,
    aws: Regex,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| Patterns {
        // key = value / key: value where key looks credential-like
        credential: Regex::new(
            r#"(?i)\b(password|passwd|pwd|secret|token|api[_-]?key|apikey|authorization|auth|bearer)\s*([=:])\s*[^\s;,]+"#,
        )
        .unwrap(),
        // PEM private key blocks
        pem: Regex::new(r"-----BEGIN [A-Z ]*PRIVATE KEY-----").unwrap(),
        // AWS access key ids
        aws: Regex::new(r"\bAKIA[0-9A-Z]{16}\b").unwrap(),
    })
}

/// Redact secrets in a single string.
pub fn redact_text(input: &str) -> String {
    let p = patterns();
    let out = p.credential.replace_all(input, "$1$2[REDACTED]");
    let out = p.pem.replace_all(&out, "[REDACTED PRIVATE KEY]");
    p.aws.replace_all(&out, "[REDACTED AWS KEY]").into_owned()
}

/// Recursively redact a finding's string fields in place.
pub fn redact_finding(finding: &mut Finding) {
    finding.title = redact_text(&finding.title);
    if let Some(v) = &mut finding.description {
        *v = redact_text(v);
    }
    if let Some(ev) = &mut finding.evidence {
        if let Some(v) = &mut ev.observed {
            *v = redact_text(v);
        }
        if let Some(v) = &mut ev.path {
            *v = redact_text(v);
        }
        for (_, value) in ev.extra.iter_mut() {
            if let Some(s) = value.as_str() {
                *value = serde_json::Value::String(redact_text(s));
            }
        }
    }
    if let Some(v) = &mut finding.expected {
        *v = redact_text(v);
    }
    if let Some(v) = &mut finding.actual {
        *v = redact_text(v);
    }
    if let Some(v) = &mut finding.recommendation {
        *v = redact_text(v);
    }
}

/// Redact all findings in a slice.
pub fn redact_findings(findings: &mut [Finding]) {
    for finding in findings.iter_mut() {
        redact_finding(finding);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_password() {
        assert_eq!(
            redact_text("password=supersecret123 host=db"),
            "password=[REDACTED] host=db"
        );
    }

    #[test]
    fn redacts_pem_and_aws() {
        let s = "-----BEGIN RSA PRIVATE KEY----- AKIA1234567890ABCDEF";
        let out = redact_text(s);
        assert!(out.contains("[REDACTED PRIVATE KEY]"));
        assert!(out.contains("[REDACTED AWS KEY"));
    }

    #[test]
    fn keeps_normal_text() {
        let s = "PermitRootLogin yes in /etc/ssh/sshd_config";
        assert_eq!(redact_text(s), s);
    }
}
