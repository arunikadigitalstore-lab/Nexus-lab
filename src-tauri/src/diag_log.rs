use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::Mutex;

pub const MAX_DIAG_LOG_LINES: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagLogEntry {
  pub ts: String,
  pub level: String,
  pub category: String,
  pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DbHealthStatus {
  pub journal_mode: String,
  pub busy_timeout_ms: i64,
  pub total_messages: i64,
  pub total_shared_memory: i64,
  pub db_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticLogSnapshot {
  pub db_status: DbHealthStatus,
  pub entries: Vec<DiagLogEntry>,
  pub plain_text: String,
}

pub struct DiagLogger {
  entries: Mutex<VecDeque<DiagLogEntry>>,
}

impl Default for DiagLogger {
  fn default() -> Self {
    Self::new()
  }
}

impl DiagLogger {
  pub fn new() -> Self {
    Self {
      entries: Mutex::new(VecDeque::with_capacity(MAX_DIAG_LOG_LINES)),
    }
  }

  pub fn sanitize_log_message(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len().min(600));
    let mut rest = raw.trim();
    // Redact common secret prefixes while keeping surrounding diagnostic context.
    let mut chars_taken = 0usize;
    while !rest.is_empty() && chars_taken < 600 {
      let lower = rest.to_ascii_lowercase();
      if lower.starts_with("bearer ") {
        out.push_str("Bearer [REDACTED]");
        rest = rest[7..].trim_start();
        let skip = rest
          .find(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '"' || c == '\'')
          .unwrap_or(rest.len());
        rest = &rest[skip..];
        chars_taken += 17;
        continue;
      }
      if lower.starts_with("cookie:") {
        out.push_str("Cookie: [REDACTED]");
        break;
      }
      if lower.starts_with("sk-") && rest.len() > 10 {
        out.push_str("sk-[REDACTED]");
        let skip = rest
          .find(|c: char| c.is_whitespace() || c == ',' || c == ';' || c == '"' || c == '\'')
          .unwrap_or(rest.len());
        rest = &rest[skip..];
        chars_taken += 13;
        continue;
      }
      if let Some(prefix_len) = ["api_key=", "apikey=", "secret_key=", "access_token=", "refresh_token="]
        .iter()
        .find_map(|p| if lower.starts_with(p) { Some(p.len()) } else { None })
      {
        out.push_str(&rest[..prefix_len]);
        out.push_str("[REDACTED]");
        rest = &rest[prefix_len..];
        let skip = rest
          .find(|c: char| c.is_whitespace() || c == '&' || c == ',' || c == ';')
          .unwrap_or(rest.len());
        rest = &rest[skip..];
        chars_taken += prefix_len + 10;
        continue;
      }
      if let Some(ch) = rest.chars().next() {
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
        chars_taken += 1;
      } else {
        break;
      }
    }
    out
  }

  pub fn log(&self, level: &str, category: &str, msg: impl AsRef<str>) {
    let clean_msg = Self::sanitize_log_message(msg.as_ref());
    let ts = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
    let lvl = level.trim().to_ascii_uppercase();
    let cat = category.trim().to_string();
    eprintln!("[diag][{lvl}][{cat}] {clean_msg}");
    if let Ok(mut guard) = self.entries.lock() {
      if guard.len() >= MAX_DIAG_LOG_LINES {
        guard.pop_front();
      }
      guard.push_back(DiagLogEntry {
        ts,
        level: lvl,
        category: cat,
        message: clean_msg,
      });
    }
  }

  pub fn info(&self, category: &str, msg: impl AsRef<str>) {
    self.log("INFO", category, msg);
  }

  pub fn warn(&self, category: &str, msg: impl AsRef<str>) {
    self.log("WARN", category, msg);
  }

  pub fn error(&self, category: &str, msg: impl AsRef<str>) {
    self.log("ERROR", category, msg);
  }

  pub fn snapshot(&self, db_status: DbHealthStatus) -> DiagnosticLogSnapshot {
    let entries: Vec<DiagLogEntry> = self
      .entries
      .lock()
      .map(|g| g.iter().cloned().collect())
      .unwrap_or_default();

    let mut lines = Vec::with_capacity(entries.len() + 6);
    lines.push(format!(
      "SQLite Status: journal_mode={}, busy_timeout_ms={}, total_messages={}, total_shared_memory={}",
      db_status.journal_mode,
      db_status.busy_timeout_ms,
      db_status.total_messages,
      db_status.total_shared_memory
    ));
    lines.push(format!("DB Path: {}", db_status.db_path));
    lines.push(format!("Log Entries ({}/{} max):", entries.len(), MAX_DIAG_LOG_LINES));
    lines.push("---".to_string());
    if entries.is_empty() {
      lines.push("(Belum ada entri log pada sesi ini)".to_string());
    } else {
      for e in &entries {
        lines.push(format!("{} [{}] [{}] {}", e.ts, e.level, e.category, e.message));
      }
    }
    let plain_text = lines.join("\n");
    DiagnosticLogSnapshot {
      db_status,
      entries,
      plain_text,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn diag_logger_caps_at_100_and_redacts_secrets() {
    let logger = DiagLogger::new();
    for idx in 0..125 {
      logger.info("test", format!("line #{idx}"));
    }
    logger.error(
      "api",
      "Auth failed Bearer secret_tok_12345 and sk-abcdefghijklmnop",
    );
    let snap = logger.snapshot(DbHealthStatus {
      journal_mode: "wal".to_string(),
      busy_timeout_ms: 5000,
      total_messages: 10,
      total_shared_memory: 2,
      db_path: "/tmp/test.db".to_string(),
    });
    assert_eq!(snap.entries.len(), MAX_DIAG_LOG_LINES);
    let last = snap.entries.last().unwrap();
    assert!(last.message.contains("Bearer [REDACTED]"));
    assert!(last.message.contains("sk-[REDACTED]"));
    assert!(!last.message.contains("secret_tok_12345"));
    assert!(!last.message.contains("abcdefghijklmnop"));
    assert!(snap.plain_text.contains("journal_mode=wal"));
  }
}
