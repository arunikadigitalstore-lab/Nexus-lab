use crate::attachments::SavedAttachmentRow;
use crate::diag_log::DbHealthStatus;
use crate::providers::ProviderId;
use crate::storage::{
  now_ms, AccountKey, GroupChatRecord, GroupReplyStatus, SharedMemoryEntry, WorkspaceTask,
  WorkspaceTaskComment,
};
use chrono::{DateTime, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use uuid::Uuid;

pub const MAX_SHARED_MEMORY_PER_ROOM: usize = 200;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageReactionSummary {
  pub emoji: String,
  pub count: i64,
  pub reacted_by_me: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PollVoteRow {
  pub voter_id: String,
  pub option_index: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomPolicyConfig {
  pub room_id: String,
  pub policy: String,
  pub debate_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomMessagesPage {
  pub messages: Vec<RoomMessage>,
  pub has_older: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomMessage {
  pub id: String,
  pub room_id: String,
  pub seq: i64,
  pub turn_id: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub client_dedupe_key: Option<String>,
  pub sender_type: String,
  pub sender_id: String,
  pub sender_name: String,
  pub msg_type: String,
  pub content_text: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub reply_to_id: Option<String>,
  #[serde(default)]
  pub mentions: Vec<String>,
  pub status: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub error_detail: Option<String>,
  pub is_pinned: bool,
  pub created_at: String,
  #[serde(default)]
  pub attachments: Vec<SavedAttachmentRow>,
  #[serde(default)]
  pub reactions: Vec<MessageReactionSummary>,
  #[serde(default)]
  pub poll_votes: Vec<PollVoteRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomMessageDeltaEvent {
  pub id: String,
  pub room_id: String,
  pub seq: i64,
  pub full_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedMemoryRow {
  pub id: String,
  pub room_id: String,
  pub seq: i64,
  pub kind: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub ref_message_id: Option<String>,
  pub content_text: String,
  pub created_by: String,
  pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewMessageParams {
  pub room_id: String,
  pub turn_id: String,
  pub client_dedupe_key: Option<String>,
  pub sender_type: String,
  pub sender_id: String,
  pub sender_name: String,
  pub msg_type: String,
  pub content_text: String,
  pub reply_to_id: Option<String>,
  pub mentions: Vec<String>,
  pub status: String,
  pub error_detail: Option<String>,
}

pub struct ChatDb {
  conn: Mutex<Connection>,
  db_path: String,
}

fn utc_now_iso() -> String {
  Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn iso_from_ms(ms: u64) -> String {
  DateTime::<Utc>::from_timestamp_millis(ms as i64)
    .map(|dt| dt.to_rfc3339_opts(SecondsFormat::Millis, true))
    .unwrap_or_else(utc_now_iso)
}

fn ms_from_iso(raw: &str) -> u64 {
  DateTime::parse_from_rfc3339(raw)
    .map(|dt| dt.timestamp_millis().max(0) as u64)
    .unwrap_or_else(|_| now_ms())
}

fn row_to_room_message(row: &rusqlite::Row<'_>) -> rusqlite::Result<RoomMessage> {
  let mentions_json: String = row.get(11)?;
  let mentions: Vec<String> = serde_json::from_str(&mentions_json).unwrap_or_default();
  let pinned_int: i64 = row.get(14)?;
  Ok(RoomMessage {
    id: row.get(0)?,
    room_id: row.get(1)?,
    seq: row.get(2)?,
    turn_id: row.get(3)?,
    client_dedupe_key: row.get(4)?,
    sender_type: row.get(5)?,
    sender_id: row.get(6)?,
    sender_name: row.get(7)?,
    msg_type: row.get(8)?,
    content_text: row.get(9)?,
    reply_to_id: row.get(10)?,
    mentions,
    status: row.get(12)?,
    error_detail: row.get(13)?,
    is_pinned: pinned_int != 0,
    created_at: row.get(15)?,
    attachments: Vec::new(),
    reactions: Vec::new(),
    poll_votes: Vec::new(),
  })
}

fn hydrate_messages_conn(conn: &Connection, msgs: &mut [RoomMessage]) -> Result<(), String> {
  if msgs.is_empty() {
    return Ok(());
  }
  let mut idx_by_id: HashMap<String, usize> = HashMap::with_capacity(msgs.len());
  for (i, m) in msgs.iter().enumerate() {
    idx_by_id.insert(m.id.clone(), i);
  }

  // Hydrate attachments
  let mut att_stmt = conn
    .prepare(
      "SELECT id, message_id, kind, file_name, mime_type, local_rel_path, size_bytes, sha256, extracted_text
       FROM message_attachments
       WHERE message_id != ''",
    )
    .map_err(|e| format!("Gagal menyiapkan kueri lampiran: {e}"))?;
  let att_rows = att_stmt
    .query_map([], |r| {
      Ok(SavedAttachmentRow {
        id: r.get(0)?,
        message_id: Some(r.get::<_, String>(1)?),
        kind: r.get(2)?,
        file_name: r.get(3)?,
        mime_type: r.get(4)?,
        local_rel_path: r.get(5)?,
        size_bytes: r.get(6)?,
        sha256: r.get(7)?,
        extracted_text: r.get(8)?,
      })
    })
    .map_err(|e| format!("Gagal membaca lampiran SQLite: {e}"))?;
  for att in att_rows.flatten() {
    if let Some(ref mid) = att.message_id {
      if let Some(&pos) = idx_by_id.get(mid) {
        msgs[pos].attachments.push(att);
      }
    }
  }

  // Hydrate reactions grouped by (message_id, emoji)
  let mut react_stmt = conn
    .prepare("SELECT message_id, actor_id, emoji FROM message_reactions")
    .map_err(|e| format!("Gagal menyiapkan kueri reaksi: {e}"))?;
  let react_rows = react_stmt
    .query_map([], |r| {
      Ok((
        r.get::<_, String>(0)?,
        r.get::<_, String>(1)?,
        r.get::<_, String>(2)?,
      ))
    })
    .map_err(|e| format!("Gagal membaca reaksi SQLite: {e}"))?;
  let mut react_map: HashMap<(String, String), (i64, bool)> = HashMap::new();
  for row in react_rows.flatten() {
    let (mid, actor, emoji) = row;
    if !idx_by_id.contains_key(&mid) {
      continue;
    }
    let entry = react_map.entry((mid, emoji)).or_insert((0, false));
    entry.0 += 1;
    if actor == "owner" {
      entry.1 = true;
    }
  }
  for ((mid, emoji), (count, reacted_by_me)) in react_map {
    if let Some(&pos) = idx_by_id.get(&mid) {
      msgs[pos].reactions.push(MessageReactionSummary {
        emoji,
        count,
        reacted_by_me,
      });
    }
  }
  for m in msgs.iter_mut() {
    m.reactions.sort_by(|a, b| a.emoji.cmp(&b.emoji));
  }

  // Hydrate poll votes
  let mut poll_stmt = conn
    .prepare("SELECT message_id, voter_id, option_index FROM poll_votes")
    .map_err(|e| format!("Gagal menyiapkan kueri poll_votes: {e}"))?;
  let poll_rows = poll_stmt
    .query_map([], |r| {
      Ok((
        r.get::<_, String>(0)?,
        r.get::<_, String>(1)?,
        r.get::<_, i64>(2)?,
      ))
    })
    .map_err(|e| format!("Gagal membaca poll_votes SQLite: {e}"))?;
  for row in poll_rows.flatten() {
    let (mid, voter_id, option_index) = row;
    if let Some(&pos) = idx_by_id.get(&mid) {
      msgs[pos].poll_votes.push(PollVoteRow {
        voter_id,
        option_index,
      });
    }
  }

  Ok(())
}

fn load_single_hydrated_conn(conn: &Connection, id: &str) -> Result<Option<RoomMessage>, String> {
  let sql = format!("SELECT {MESSAGE_SELECT_COLS} FROM messages WHERE id = ?1");
  let Some(msg) = conn
    .query_row(&sql, params![id], row_to_room_message)
    .optional()
    .map_err(|e| format!("Gagal membaca pesan SQLite: {e}"))?
  else {
    return Ok(None);
  };
  let mut vec = vec![msg];
  hydrate_messages_conn(conn, &mut vec)?;
  Ok(vec.into_iter().next())
}

fn row_to_shared_memory(row: &rusqlite::Row<'_>) -> rusqlite::Result<SharedMemoryRow> {
  Ok(SharedMemoryRow {
    id: row.get(0)?,
    room_id: row.get(1)?,
    seq: row.get(2)?,
    kind: row.get(3)?,
    ref_message_id: row.get(4)?,
    content_text: row.get(5)?,
    created_by: row.get(6)?,
    created_at: row.get(7)?,
  })
}

const MESSAGE_SELECT_COLS: &str = "id, room_id, seq, turn_id, client_dedupe_key, sender_type, sender_id, sender_name, msg_type, content_text, reply_to_id, mentions_json, status, error_detail, is_pinned, created_at";

impl ChatDb {
  pub fn open(path: &Path) -> Result<Self, String> {
    if let Some(parent) = path.parent() {
      std::fs::create_dir_all(parent)
        .map_err(|e| format!("Gagal membuat direktori database SQLite: {e}"))?;
    }
    let conn =
      Connection::open(path).map_err(|e| format!("Gagal membuka database SQLite: {e}"))?;
    Self::init_conn(conn, path.to_string_lossy().to_string())
  }

  pub fn open_in_memory() -> Result<Self, String> {
    let conn =
      Connection::open_in_memory().map_err(|e| format!("Gagal membuka SQLite in-memory: {e}"))?;
    Self::init_conn(conn, ":memory:".to_string())
  }

  fn init_conn(conn: Connection, db_path: String) -> Result<Self, String> {
    conn
      .execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 5000;
         PRAGMA foreign_keys = ON;
         PRAGMA synchronous = NORMAL;",
      )
      .map_err(|e| format!("Gagal mengkonfigurasi PRAGMA SQLite: {e}"))?;

    conn
      .execute_batch(
        "CREATE TABLE IF NOT EXISTS messages (
           id TEXT PRIMARY KEY,
           room_id TEXT NOT NULL,
           seq INTEGER NOT NULL,
           turn_id TEXT NOT NULL,
           client_dedupe_key TEXT,
           sender_type TEXT NOT NULL,
           sender_id TEXT NOT NULL,
           sender_name TEXT NOT NULL,
           msg_type TEXT NOT NULL DEFAULT 'text',
           content_text TEXT NOT NULL DEFAULT '',
           reply_to_id TEXT,
           mentions_json TEXT NOT NULL DEFAULT '[]',
           status TEXT NOT NULL,
           error_detail TEXT,
           is_pinned INTEGER NOT NULL DEFAULT 0,
           created_at TEXT NOT NULL,
           UNIQUE(room_id, seq),
           UNIQUE(room_id, client_dedupe_key)
         );
         CREATE INDEX IF NOT EXISTS idx_messages_room_seq
           ON messages(room_id, seq);
         CREATE INDEX IF NOT EXISTS idx_messages_room_status_seq
           ON messages(room_id, status, seq);

         CREATE TABLE IF NOT EXISTS message_attachments (
           id TEXT PRIMARY KEY,
           message_id TEXT NOT NULL,
           kind TEXT NOT NULL,
           file_name TEXT NOT NULL,
           mime_type TEXT NOT NULL,
           local_rel_path TEXT NOT NULL,
           size_bytes INTEGER NOT NULL,
           sha256 TEXT NOT NULL,
           extracted_text TEXT
         );
         CREATE INDEX IF NOT EXISTS idx_attachments_message
           ON message_attachments(message_id);

         CREATE TABLE IF NOT EXISTS message_reactions (
           message_id TEXT NOT NULL,
           actor_id TEXT NOT NULL,
           emoji TEXT NOT NULL,
           PRIMARY KEY (message_id, actor_id, emoji)
         );

         CREATE TABLE IF NOT EXISTS shared_memory (
           id TEXT PRIMARY KEY,
           room_id TEXT NOT NULL,
           seq INTEGER NOT NULL,
           kind TEXT NOT NULL,
           ref_message_id TEXT,
           content_text TEXT NOT NULL,
           created_by TEXT NOT NULL,
           created_at TEXT NOT NULL,
           UNIQUE(room_id, seq)
         );
         CREATE INDEX IF NOT EXISTS idx_shared_memory_room_seq
           ON shared_memory(room_id, seq);

         CREATE TABLE IF NOT EXISTS workspace_tasks (
           id TEXT PRIMARY KEY,
           room_id TEXT NOT NULL,
           title TEXT NOT NULL,
           description TEXT NOT NULL DEFAULT '',
           status TEXT NOT NULL DEFAULT 'todo',
           assignee_provider TEXT,
           assignee_uuid TEXT,
           assignee_name TEXT NOT NULL DEFAULT '',
           created_at_ms INTEGER NOT NULL,
           updated_at_ms INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_workspace_tasks_room
           ON workspace_tasks(room_id, created_at_ms);

         CREATE TABLE IF NOT EXISTS workspace_task_comments (
           id TEXT PRIMARY KEY,
           task_id TEXT NOT NULL,
           room_id TEXT NOT NULL,
           author TEXT NOT NULL,
           text TEXT NOT NULL,
           created_at_ms INTEGER NOT NULL
         );
         CREATE INDEX IF NOT EXISTS idx_workspace_comments_task
           ON workspace_task_comments(task_id, created_at_ms);

         CREATE TABLE IF NOT EXISTS room_settings (
           room_id TEXT PRIMARY KEY,
           policy TEXT NOT NULL DEFAULT 'open',
           debate_mode INTEGER NOT NULL DEFAULT 0
         );

         CREATE TABLE IF NOT EXISTS poll_votes (
           message_id TEXT NOT NULL,
           voter_id TEXT NOT NULL,
           option_index INTEGER NOT NULL,
           created_at TEXT NOT NULL,
           PRIMARY KEY (message_id, voter_id)
         );",
      )
      .map_err(|e| format!("Gagal inisialisasi skema SQLite: {e}"))?;

    // Crash recovery: any turn interrupted by force-close while streaming becomes cancelled.
    conn
      .execute(
        "UPDATE messages
         SET status = 'cancelled',
             error_detail = COALESCE(error_detail, 'Terhenti saat aplikasi ditutup')
         WHERE status = 'streaming'",
        [],
      )
      .map_err(|e| format!("Gagal memulihkan status streaming SQLite: {e}"))?;

    Ok(Self {
      conn: Mutex::new(conn),
      db_path,
    })
  }

  pub fn validate_shared_memory_text(raw: &str) -> Result<String, String> {
    let clean: String = raw.trim().chars().take(500).collect();
    if clean.is_empty() {
      return Err("Isi memori tidak boleh kosong".to_string());
    }
    let lower = clean.to_lowercase();
    for pat in [
      "sk-",
      "bearer ",
      "password",
      "passwd",
      "cookie:",
      "api_key",
      "apikey",
      "secret_key",
      "refresh_token",
      "access_token",
      "ghp_",
      "xoxb-",
    ] {
      if lower.contains(pat) {
        return Err(
          "Memori bersama tidak boleh berisi token, cookie, kata sandi, atau kunci API"
            .to_string(),
        );
      }
    }
    Ok(clean)
  }

  /// Inserts a new canonical message atomically with MAX(seq)+1 in a single SQLite transaction.
  /// Returns `(message, was_deduped)`. If `client_dedupe_key` already exists in `room_id`, returns
  /// the existing row without inserting a duplicate.
  pub fn insert_message(&self, params: NewMessageParams) -> Result<(RoomMessage, bool), String> {
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci tidak wajar".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal memulai transaksi SQLite: {e}"))?;

    if let Some(ref dedupe) = params
      .client_dedupe_key
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
    {
      let sql = format!(
        "SELECT {MESSAGE_SELECT_COLS} FROM messages WHERE room_id = ?1 AND client_dedupe_key = ?2 LIMIT 1"
      );
      if let Some(existing) = tx
        .query_row(&sql, params![&params.room_id, *dedupe], row_to_room_message)
        .optional()
        .map_err(|e| format!("Gagal memeriksa client_dedupe_key SQLite: {e}"))?
      {
        tx.commit()
          .map_err(|e| format!("Gagal commit transaksi dedupe SQLite: {e}"))?;
        return Ok((existing, true));
      }
    }

    let next_seq: i64 = tx
      .query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE room_id = ?1",
        params![&params.room_id],
        |row| row.get(0),
      )
      .map_err(|e| format!("Gagal menghitung seq SQLite: {e}"))?;

    let id = Uuid::now_v7().hyphenated().to_string();
    let created_at = utc_now_iso();
    let clean_dedupe = params
      .client_dedupe_key
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .map(ToString::to_string);
    let clean_msg_type = if params.msg_type.trim().is_empty() {
      "text".to_string()
    } else {
      params.msg_type.trim().to_string()
    };
    let mentions_json =
      serde_json::to_string(&params.mentions).unwrap_or_else(|_| "[]".to_string());

    tx.execute(
      "INSERT INTO messages (
         id, room_id, seq, turn_id, client_dedupe_key, sender_type, sender_id, sender_name,
         msg_type, content_text, reply_to_id, mentions_json, status, error_detail, is_pinned, created_at
       ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, ?15)",
      params![
        &id,
        &params.room_id,
        next_seq,
        &params.turn_id,
        &clean_dedupe,
        &params.sender_type,
        &params.sender_id,
        &params.sender_name,
        &clean_msg_type,
        &params.content_text,
        &params.reply_to_id,
        &mentions_json,
        &params.status,
        &params.error_detail,
        &created_at
      ],
    )
    .map_err(|e| format!("Gagal menyimpan pesan ke SQLite: {e}"))?;

    tx.commit()
      .map_err(|e| format!("Gagal commit pesan SQLite: {e}"))?;

    Ok((
      RoomMessage {
        id,
        room_id: params.room_id,
        seq: next_seq,
        turn_id: params.turn_id,
        client_dedupe_key: clean_dedupe,
        sender_type: params.sender_type,
        sender_id: params.sender_id,
        sender_name: params.sender_name,
        msg_type: clean_msg_type,
        content_text: params.content_text,
        reply_to_id: params.reply_to_id,
        mentions: params.mentions,
        status: params.status,
        error_detail: params.error_detail,
        is_pinned: false,
        created_at,
        attachments: Vec::new(),
        reactions: Vec::new(),
        poll_votes: Vec::new(),
      },
      false,
    ))
  }

  /// Updates content ONLY while status='streaming'. Final/failed/cancelled messages remain immutable.
  pub fn update_streaming_content(&self, id: &str, full_text: &str) -> Result<bool, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let changed = conn
      .execute(
        "UPDATE messages SET content_text = ?1 WHERE id = ?2 AND status = 'streaming'",
        params![full_text, id],
      )
      .map_err(|e| format!("Gagal update streaming SQLite: {e}"))?;
    Ok(changed > 0)
  }

  pub fn finalize_message(&self, id: &str, final_text: &str) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let changed = conn
      .execute(
        "UPDATE messages
         SET status = 'final', content_text = ?1, error_detail = NULL
         WHERE id = ?2 AND status = 'streaming'",
        params![final_text, id],
      )
      .map_err(|e| format!("Gagal finalisasi pesan SQLite: {e}"))?;
    if changed == 0 {
      return Ok(None);
    }
    load_single_hydrated_conn(&conn, id)
  }

  pub fn fail_message(
    &self,
    id: &str,
    error_detail: &str,
    partial_text: Option<&str>,
  ) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let changed = match partial_text {
      Some(txt) => conn.execute(
        "UPDATE messages
         SET status = 'failed', error_detail = ?1, content_text = ?2
         WHERE id = ?3 AND status = 'streaming'",
        params![error_detail, txt, id],
      ),
      None => conn.execute(
        "UPDATE messages
         SET status = 'failed', error_detail = ?1
         WHERE id = ?2 AND status = 'streaming'",
        params![error_detail, id],
      ),
    }
    .map_err(|e| format!("Gagal menandai pesan gagal SQLite: {e}"))?;
    if changed == 0 {
      return Ok(None);
    }
    load_single_hydrated_conn(&conn, id)
  }

  pub fn cancel_message(
    &self,
    id: &str,
    partial_text: Option<&str>,
    reason: Option<&str>,
  ) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let changed = match partial_text {
      Some(txt) => conn.execute(
        "UPDATE messages
         SET status = 'cancelled', content_text = ?1, error_detail = ?2
         WHERE id = ?3 AND status = 'streaming'",
        params![txt, reason, id],
      ),
      None => conn.execute(
        "UPDATE messages
         SET status = 'cancelled', error_detail = ?1
         WHERE id = ?2 AND status = 'streaming'",
        params![reason, id],
      ),
    }
    .map_err(|e| format!("Gagal membatalkan pesan SQLite: {e}"))?;
    if changed == 0 {
      return Ok(None);
    }
    load_single_hydrated_conn(&conn, id)
  }

  /// Transitions a failed/cancelled AI message back to streaming for retry. Never touches 'final' rows.
  pub fn reopen_failed_for_retry(
    &self,
    room_id: &str,
    id: &str,
  ) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let changed = conn
      .execute(
        "UPDATE messages
         SET status = 'streaming', content_text = '', error_detail = NULL
         WHERE id = ?1 AND room_id = ?2 AND sender_type = 'ai' AND status IN ('failed', 'cancelled')",
        params![id, room_id],
      )
      .map_err(|e| format!("Gagal membuka ulang pesan untuk retry SQLite: {e}"))?;
    if changed == 0 {
      return Ok(None);
    }
    load_single_hydrated_conn(&conn, id)
  }

  pub fn cancel_all_streaming_in_room(
    &self,
    room_id: &str,
    reason: &str,
  ) -> Result<Vec<RoomMessage>, String> {
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi cancel_all SQLite: {e}"))?;
    let select_ids_sql =
      "SELECT id FROM messages WHERE room_id = ?1 AND status = 'streaming' ORDER BY seq ASC";
    let ids: Vec<String> = {
      let mut stmt = tx
        .prepare(select_ids_sql)
        .map_err(|e| format!("Gagal menyiapkan kueri cancel_all: {e}"))?;
      let rows = stmt
        .query_map(params![room_id], |r| r.get::<_, String>(0))
        .map_err(|e| format!("Gagal membaca streaming ids: {e}"))?;
      rows.filter_map(Result::ok).collect()
    };
    if ids.is_empty() {
      tx.commit()
        .map_err(|e| format!("Gagal commit cancel_all kosong: {e}"))?;
      return Ok(Vec::new());
    }
    tx.execute(
      "UPDATE messages
       SET status = 'cancelled', error_detail = ?1
       WHERE room_id = ?2 AND status = 'streaming'",
      params![reason, room_id],
    )
    .map_err(|e| format!("Gagal menghentikan streaming SQLite: {e}"))?;

    let mut cancelled = Vec::with_capacity(ids.len());
    let sql = format!("SELECT {MESSAGE_SELECT_COLS} FROM messages WHERE id = ?1");
    for id in ids {
      if let Some(m) = tx
        .query_row(&sql, params![id], row_to_room_message)
        .optional()
        .map_err(|e| format!("Gagal membaca pesan dibatalkan: {e}"))?
      {
        cancelled.push(m);
      }
    }
    tx.commit()
      .map_err(|e| format!("Gagal commit cancel_all SQLite: {e}"))?;
    Ok(cancelled)
  }

  pub fn has_streaming_in_room(&self, room_id: &str) -> Result<bool, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let count: i64 = conn
      .query_row(
        "SELECT COUNT(1) FROM messages WHERE room_id = ?1 AND status = 'streaming'",
        params![room_id],
        |r| r.get(0),
      )
      .map_err(|e| format!("Gagal cek streaming aktif SQLite: {e}"))?;
    Ok(count > 0)
  }

  pub fn get_messages_since(
    &self,
    room_id: &str,
    last_seq: i64,
  ) -> Result<Vec<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let sql = format!(
      "SELECT {MESSAGE_SELECT_COLS}
       FROM messages
       WHERE room_id = ?1 AND seq > ?2
       ORDER BY seq ASC"
    );
    let mut stmt = conn
      .prepare(&sql)
      .map_err(|e| format!("Gagal menyiapkan kueri get_messages_since: {e}"))?;
    let rows = stmt
      .query_map(params![room_id, last_seq], row_to_room_message)
      .map_err(|e| format!("Gagal membaca pesan SQLite: {e}"))?;
    let mut out = Vec::new();
    for item in rows {
      out.push(item.map_err(|e| format!("Gagal parse baris pesan SQLite: {e}"))?);
    }
    hydrate_messages_conn(&conn, &mut out)?;
    Ok(out)
  }

  pub fn get_recent_final_messages(
    &self,
    room_id: &str,
    limit: usize,
  ) -> Result<Vec<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let sql = format!(
      "SELECT {MESSAGE_SELECT_COLS} FROM (
         SELECT {MESSAGE_SELECT_COLS}
         FROM messages
         WHERE room_id = ?1 AND status = 'final'
         ORDER BY seq DESC
         LIMIT ?2
       ) sub
       ORDER BY seq ASC"
    );
    let mut stmt = conn
      .prepare(&sql)
      .map_err(|e| format!("Gagal menyiapkan kueri transkrip SQLite: {e}"))?;
    let rows = stmt
      .query_map(params![room_id, limit as i64], row_to_room_message)
      .map_err(|e| format!("Gagal membaca transkrip SQLite: {e}"))?;
    let mut out = Vec::new();
    for item in rows {
      out.push(item.map_err(|e| format!("Gagal parse baris transkrip SQLite: {e}"))?);
    }
    hydrate_messages_conn(&conn, &mut out)?;
    Ok(out)
  }

  pub fn get_message_by_id(&self, id: &str) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    load_single_hydrated_conn(&conn, id)
  }

  pub fn get_messages_page(
    &self,
    room_id: &str,
    before_seq: Option<i64>,
    limit: usize,
  ) -> Result<RoomMessagesPage, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let take_plus_one = (limit.clamp(1, 200) + 1) as i64;
    let mut fetched = Vec::new();
    if let Some(before) = before_seq {
      let sql = format!(
        "SELECT {MESSAGE_SELECT_COLS}
         FROM messages
         WHERE room_id = ?1 AND seq < ?2
         ORDER BY seq DESC
         LIMIT ?3"
      );
      let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Gagal kueri paginasi SQLite: {e}"))?;
      let rows = stmt
        .query_map(params![room_id, before, take_plus_one], row_to_room_message)
        .map_err(|e| format!("Gagal baca paginasi SQLite: {e}"))?;
      for item in rows {
        fetched.push(item.map_err(|e| format!("Gagal parse paginasi SQLite: {e}"))?);
      }
    } else {
      let sql = format!(
        "SELECT {MESSAGE_SELECT_COLS}
         FROM messages
         WHERE room_id = ?1
         ORDER BY seq DESC
         LIMIT ?2"
      );
      let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("Gagal kueri halaman terakhir SQLite: {e}"))?;
      let rows = stmt
        .query_map(params![room_id, take_plus_one], row_to_room_message)
        .map_err(|e| format!("Gagal baca halaman terakhir SQLite: {e}"))?;
      for item in rows {
        fetched.push(item.map_err(|e| format!("Gagal parse halaman terakhir SQLite: {e}"))?);
      }
    }
    let has_older = fetched.len() > limit.clamp(1, 200);
    if has_older {
      fetched.pop();
    }
    fetched.reverse();
    hydrate_messages_conn(&conn, &mut fetched)?;
    Ok(RoomMessagesPage {
      messages: fetched,
      has_older,
    })
  }

  pub fn search_room_messages(
    &self,
    room_id: &str,
    query: &str,
    limit: usize,
  ) -> Result<Vec<RoomMessage>, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
      return Ok(Vec::new());
    }
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let pattern = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    let sql = format!(
      "SELECT {MESSAGE_SELECT_COLS}
       FROM messages
       WHERE room_id = ?1
         AND (LOWER(content_text) LIKE ?2 ESCAPE '\\' OR LOWER(sender_name) LIKE ?2 ESCAPE '\\')
       ORDER BY seq DESC
       LIMIT ?3"
    );
    let mut stmt = conn
      .prepare(&sql)
      .map_err(|e| format!("Gagal kueri cari pesan SQLite: {e}"))?;
    let rows = stmt
      .query_map(params![room_id, &pattern, limit.clamp(1, 100) as i64], row_to_room_message)
      .map_err(|e| format!("Gagal cari pesan SQLite: {e}"))?;
    let mut out = Vec::new();
    for item in rows {
      out.push(item.map_err(|e| format!("Gagal parse hasil cari SQLite: {e}"))?);
    }
    out.reverse();
    hydrate_messages_conn(&conn, &mut out)?;
    Ok(out)
  }

  pub fn get_room_policy(&self, room_id: &str) -> Result<RoomPolicyConfig, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let row = conn
      .query_row(
        "SELECT policy, debate_mode FROM room_settings WHERE room_id = ?1",
        params![room_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
      )
      .optional()
      .map_err(|e| format!("Gagal membaca kebijakan grup: {e}"))?;
    Ok(match row {
      Some((policy, debate)) => RoomPolicyConfig {
        room_id: room_id.to_string(),
        policy,
        debate_mode: debate != 0,
      },
      None => RoomPolicyConfig {
        room_id: room_id.to_string(),
        policy: "open".to_string(),
        debate_mode: false,
      },
    })
  }

  pub fn set_room_policy(
    &self,
    room_id: &str,
    policy: &str,
    debate_mode: bool,
  ) -> Result<RoomPolicyConfig, String> {
    let norm_policy = if policy.trim().eq_ignore_ascii_case("mention_only")
      || policy.trim().eq_ignore_ascii_case("mention")
    {
      "mention_only"
    } else {
      "open"
    };
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    conn
      .execute(
        "INSERT INTO room_settings (room_id, policy, debate_mode)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(room_id) DO UPDATE SET policy = excluded.policy, debate_mode = excluded.debate_mode",
        params![room_id, norm_policy, if debate_mode { 1i64 } else { 0i64 }],
      )
      .map_err(|e| format!("Gagal menyimpan kebijakan grup: {e}"))?;
    Ok(RoomPolicyConfig {
      room_id: room_id.to_string(),
      policy: norm_policy.to_string(),
      debate_mode,
    })
  }

  pub fn toggle_reaction(
    &self,
    room_id: &str,
    message_id: &str,
    actor_id: &str,
    emoji: &str,
  ) -> Result<Option<RoomMessage>, String> {
    let clean_emoji: String = emoji.trim().chars().take(16).collect();
    if clean_emoji.is_empty() {
      return Err("Emoji reaksi tidak valid".to_string());
    }
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi reaksi: {e}"))?;
    let belongs: Option<String> = tx
      .query_row(
        "SELECT id FROM messages WHERE id = ?1 AND room_id = ?2",
        params![message_id, room_id],
        |r| r.get(0),
      )
      .optional()
      .map_err(|e| format!("Gagal memeriksa pesan reaksi: {e}"))?;
    if belongs.is_none() {
      return Ok(None);
    }
    let deleted = tx
      .execute(
        "DELETE FROM message_reactions WHERE message_id = ?1 AND actor_id = ?2 AND emoji = ?3",
        params![message_id, actor_id, &clean_emoji],
      )
      .map_err(|e| format!("Gagal menghapus reaksi: {e}"))?;
    if deleted == 0 {
      tx.execute(
        "INSERT INTO message_reactions (message_id, actor_id, emoji) VALUES (?1, ?2, ?3)",
        params![message_id, actor_id, &clean_emoji],
      )
      .map_err(|e| format!("Gagal menambah reaksi: {e}"))?;
    }
    tx.commit()
      .map_err(|e| format!("Gagal commit reaksi: {e}"))?;
    load_single_hydrated_conn(&conn, message_id)
  }

  pub fn set_message_pinned(
    &self,
    room_id: &str,
    message_id: &str,
    pinned: bool,
  ) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let changed = conn
      .execute(
        "UPDATE messages SET is_pinned = ?1 WHERE id = ?2 AND room_id = ?3",
        params![if pinned { 1i64 } else { 0i64 }, message_id, room_id],
      )
      .map_err(|e| format!("Gagal mengubah pin pesan: {e}"))?;
    if changed == 0 {
      return Ok(None);
    }
    load_single_hydrated_conn(&conn, message_id)
  }

  pub fn insert_attachment(&self, row: &SavedAttachmentRow) -> Result<(), String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    conn
      .execute(
        "INSERT INTO message_attachments (
           id, message_id, kind, file_name, mime_type, local_rel_path, size_bytes, sha256, extracted_text
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
          &row.id,
          row.message_id.as_deref().unwrap_or(""),
          &row.kind,
          &row.file_name,
          &row.mime_type,
          &row.local_rel_path,
          row.size_bytes,
          &row.sha256,
          &row.extracted_text,
        ],
      )
      .map_err(|e| format!("Gagal menyimpan metadata lampiran: {e}"))?;
    Ok(())
  }

  pub fn link_attachments_to_message(
    &self,
    attachment_ids: &[String],
    message_id: &str,
  ) -> Result<(), String> {
    if attachment_ids.is_empty() {
      return Ok(());
    }
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi link lampiran: {e}"))?;
    for aid in attachment_ids {
      tx.execute(
        "UPDATE message_attachments SET message_id = ?1 WHERE id = ?2 AND message_id = ''",
        params![message_id, aid],
      )
      .map_err(|e| format!("Gagal menautkan lampiran: {e}"))?;
    }
    tx.commit()
      .map_err(|e| format!("Gagal commit link lampiran: {e}"))?;
    Ok(())
  }

  pub fn get_attachment_by_id(&self, id: &str) -> Result<Option<SavedAttachmentRow>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    conn
      .query_row(
        "SELECT id, message_id, kind, file_name, mime_type, local_rel_path, size_bytes, sha256, extracted_text
         FROM message_attachments WHERE id = ?1",
        params![id],
        |r| {
          let mid: String = r.get(1)?;
          Ok(SavedAttachmentRow {
            id: r.get(0)?,
            message_id: if mid.is_empty() { None } else { Some(mid) },
            kind: r.get(2)?,
            file_name: r.get(3)?,
            mime_type: r.get(4)?,
            local_rel_path: r.get(5)?,
            size_bytes: r.get(6)?,
            sha256: r.get(7)?,
            extracted_text: r.get(8)?,
          })
        },
      )
      .optional()
      .map_err(|e| format!("Gagal membaca metadata lampiran: {e}"))
  }

  pub fn list_room_attachments(&self, room_id: &str) -> Result<Vec<SavedAttachmentRow>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let mut stmt = conn
      .prepare(
        "SELECT a.id, a.message_id, a.kind, a.file_name, a.mime_type, a.local_rel_path, a.size_bytes, a.sha256, a.extracted_text
         FROM message_attachments a
         INNER JOIN messages m ON m.id = a.message_id
         WHERE m.room_id = ?1
         ORDER BY m.seq DESC",
      )
      .map_err(|e| format!("Gagal menyiapkan kueri daftar lampiran grup: {e}"))?;
    let rows = stmt
      .query_map(params![room_id], |r| {
        Ok(SavedAttachmentRow {
          id: r.get(0)?,
          message_id: Some(r.get::<_, String>(1)?),
          kind: r.get(2)?,
          file_name: r.get(3)?,
          mime_type: r.get(4)?,
          local_rel_path: r.get(5)?,
          size_bytes: r.get(6)?,
          sha256: r.get(7)?,
          extracted_text: r.get(8)?,
        })
      })
      .map_err(|e| format!("Gagal membaca daftar lampiran grup: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
  }

  pub fn vote_poll(
    &self,
    room_id: &str,
    message_id: &str,
    voter_id: &str,
    option_index: i64,
  ) -> Result<Option<RoomMessage>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let msg_type: Option<String> = conn
      .query_row(
        "SELECT msg_type FROM messages WHERE id = ?1 AND room_id = ?2",
        params![message_id, room_id],
        |r| r.get(0),
      )
      .optional()
      .map_err(|e| format!("Gagal memeriksa pesan voting: {e}"))?;
    if msg_type.as_deref() != Some("poll") {
      return Ok(None);
    }
    conn
      .execute(
        "INSERT INTO poll_votes (message_id, voter_id, option_index, created_at)
         VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(message_id, voter_id) DO UPDATE SET option_index = excluded.option_index, created_at = excluded.created_at",
        params![message_id, voter_id, option_index, utc_now_iso()],
      )
      .map_err(|e| format!("Gagal menyimpan suara voting: {e}"))?;
    load_single_hydrated_conn(&conn, message_id)
  }

  pub fn clear_room_messages(&self, room_id: &str) -> Result<(), String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    conn
      .execute("DELETE FROM messages WHERE room_id = ?1", params![room_id])
      .map_err(|e| format!("Gagal membersihkan pesan grup SQLite: {e}"))?;
    Ok(())
  }

  pub fn delete_room_data(&self, room_id: &str) -> Result<(), String> {
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi hapus grup SQLite: {e}"))?;
    tx.execute(
      "DELETE FROM message_reactions WHERE message_id IN (SELECT id FROM messages WHERE room_id = ?1)",
      params![room_id],
    )
    .map_err(|e| format!("Gagal hapus reaksi grup: {e}"))?;
    tx.execute(
      "DELETE FROM message_attachments WHERE message_id IN (SELECT id FROM messages WHERE room_id = ?1)",
      params![room_id],
    )
    .map_err(|e| format!("Gagal hapus lampiran grup: {e}"))?;
    tx.execute(
      "DELETE FROM poll_votes WHERE message_id IN (SELECT id FROM messages WHERE room_id = ?1)",
      params![room_id],
    )
    .map_err(|e| format!("Gagal hapus voting grup: {e}"))?;
    tx.execute(
      "DELETE FROM room_settings WHERE room_id = ?1",
      params![room_id],
    )
    .map_err(|e| format!("Gagal hapus pengaturan grup: {e}"))?;
    tx.execute("DELETE FROM messages WHERE room_id = ?1", params![room_id])
      .map_err(|e| format!("Gagal hapus pesan grup: {e}"))?;
    tx.execute("DELETE FROM shared_memory WHERE room_id = ?1", params![room_id])
      .map_err(|e| format!("Gagal hapus memori bersama grup: {e}"))?;
    tx.execute(
      "DELETE FROM workspace_task_comments WHERE room_id = ?1",
      params![room_id],
    )
    .map_err(|e| format!("Gagal hapus komentar tugas grup: {e}"))?;
    tx.execute(
      "DELETE FROM workspace_tasks WHERE room_id = ?1",
      params![room_id],
    )
    .map_err(|e| format!("Gagal hapus tugas grup: {e}"))?;
    tx.commit()
      .map_err(|e| format!("Gagal commit hapus grup SQLite: {e}"))?;
    Ok(())
  }

  pub fn add_shared_memory(
    &self,
    room_id: &str,
    kind: &str,
    ref_message_id: Option<&str>,
    content_text: &str,
    created_by: &str,
  ) -> Result<SharedMemoryRow, String> {
    let clean_text = Self::validate_shared_memory_text(content_text)?;
    let clean_kind = match kind.trim().to_ascii_lowercase().as_str() {
      "summary" | "decision" | "task" | "pin" | "file" => kind.trim().to_ascii_lowercase(),
      _ => "decision".to_string(),
    };
    let clean_author: String = {
      let a = created_by.trim();
      if a.is_empty() {
        "Pemilik".to_string()
      } else {
        a.chars().take(48).collect()
      }
    };
    let clean_ref = ref_message_id
      .map(str::trim)
      .filter(|s| !s.is_empty())
      .map(ToString::to_string);

    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi shared_memory SQLite: {e}"))?;

    if let Some(ref mid) = clean_ref {
      let ref_status: Option<String> = tx
        .query_row(
          "SELECT status FROM messages WHERE id = ?1 AND room_id = ?2",
          params![mid, room_id],
          |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Gagal memeriksa ref_message_id: {e}"))?;
      match ref_status.as_deref() {
        Some("final") => {}
        Some(_) => {
          return Err(
            "Hanya pesan yang sudah final yang boleh masuk ke Memori Bersama".to_string(),
          )
        }
        None => return Err("Pesan rujukan untuk Memori Bersama tidak ditemukan".to_string()),
      }
    }

    let next_seq: i64 = tx
      .query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM shared_memory WHERE room_id = ?1",
        params![room_id],
        |r| r.get(0),
      )
      .map_err(|e| format!("Gagal menghitung seq shared_memory: {e}"))?;

    let id = Uuid::now_v7().hyphenated().to_string();
    let created_at = utc_now_iso();
    tx.execute(
      "INSERT INTO shared_memory (id, room_id, seq, kind, ref_message_id, content_text, created_by, created_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
      params![
        &id,
        room_id,
        next_seq,
        &clean_kind,
        &clean_ref,
        &clean_text,
        &clean_author,
        &created_at
      ],
    )
    .map_err(|e| format!("Gagal menyimpan Memori Bersama ke SQLite: {e}"))?;

    tx.execute(
      "DELETE FROM shared_memory
       WHERE room_id = ?1
         AND id NOT IN (
           SELECT id FROM shared_memory
           WHERE room_id = ?1
           ORDER BY seq DESC
           LIMIT ?2
         )",
      params![room_id, MAX_SHARED_MEMORY_PER_ROOM as i64],
    )
    .map_err(|e| format!("Gagal memangkas batas Memori Bersama: {e}"))?;

    tx.commit()
      .map_err(|e| format!("Gagal commit shared_memory SQLite: {e}"))?;

    Ok(SharedMemoryRow {
      id,
      room_id: room_id.to_string(),
      seq: next_seq,
      kind: clean_kind,
      ref_message_id: clean_ref,
      content_text: clean_text,
      created_by: clean_author,
      created_at,
    })
  }

  pub fn delete_shared_memory(&self, room_id: &str, entry_id: &str) -> Result<(), String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    conn
      .execute(
        "DELETE FROM shared_memory WHERE room_id = ?1 AND id = ?2",
        params![room_id, entry_id],
      )
      .map_err(|e| format!("Gagal menghapus Memori Bersama SQLite: {e}"))?;
    Ok(())
  }

  pub fn list_shared_memory(&self, room_id: &str) -> Result<Vec<SharedMemoryRow>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let mut stmt = conn
      .prepare(
        "SELECT id, room_id, seq, kind, ref_message_id, content_text, created_by, created_at
         FROM shared_memory
         WHERE room_id = ?1 AND kind != 'chat'
         ORDER BY seq ASC",
      )
      .map_err(|e| format!("Gagal menyiapkan kueri shared_memory: {e}"))?;
    let rows = stmt
      .query_map(params![room_id], row_to_shared_memory)
      .map_err(|e| format!("Gagal membaca shared_memory SQLite: {e}"))?;
    let mut out = Vec::new();
    for item in rows {
      out.push(item.map_err(|e| format!("Gagal parse baris shared_memory: {e}"))?);
    }
    Ok(out)
  }

  pub fn list_shared_memory_entries(&self, room_id: &str) -> Result<Vec<SharedMemoryEntry>, String> {
    let rows = self.list_shared_memory(room_id)?;
    Ok(
      rows
        .into_iter()
        .map(|r| SharedMemoryEntry {
          id: r.id,
          text: r.content_text,
          source: r.kind,
          author: Some(r.created_by),
          created_at_ms: ms_from_iso(&r.created_at),
          tags: r.ref_message_id.into_iter().collect(),
        })
        .collect(),
    )
  }

  pub fn upsert_workspace_task(
    &self,
    room_id: &str,
    task_id: Option<&str>,
    title: &str,
    description: &str,
    status: &str,
    assignee: Option<&AccountKey>,
    assignee_name: &str,
  ) -> Result<(), String> {
    let clean_title: String = title.trim().chars().take(160).collect();
    if clean_title.is_empty() {
      return Err("Judul tugas tidak boleh kosong".to_string());
    }
    let clean_desc: String = description.trim().chars().take(2000).collect();
    let norm_status = match status.trim().to_lowercase().as_str() {
      "in_progress" | "dikerjakan" => "in_progress",
      "review" | "tinjauan" | "qc" => "review",
      "done" | "selesai" => "done",
      _ => "todo",
    };
    let ts = now_ms() as i64;
    let assignee_provider = assignee.map(|k| k.provider_id.as_str().to_string());
    let assignee_uuid = assignee.map(|k| k.uuid.clone());

    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi tugas workspace SQLite: {e}"))?;

    if let Some(tid) = task_id.map(str::trim).filter(|s| !s.is_empty()) {
      let updated = tx
        .execute(
          "UPDATE workspace_tasks
           SET title = ?1, description = ?2, status = ?3,
               assignee_provider = ?4, assignee_uuid = ?5, assignee_name = ?6,
               updated_at_ms = ?7
           WHERE id = ?8 AND room_id = ?9",
          params![
            &clean_title,
            &clean_desc,
            norm_status,
            &assignee_provider,
            &assignee_uuid,
            assignee_name,
            ts,
            tid,
            room_id
          ],
        )
        .map_err(|e| format!("Gagal update tugas workspace SQLite: {e}"))?;
      if updated == 0 {
        return Err("Tugas tidak ditemukan".to_string());
      }
    } else {
      let id = Uuid::now_v7().hyphenated().to_string();
      tx.execute(
        "INSERT INTO workspace_tasks (
           id, room_id, title, description, status, assignee_provider, assignee_uuid, assignee_name, created_at_ms, updated_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
          &id,
          room_id,
          &clean_title,
          &clean_desc,
          norm_status,
          &assignee_provider,
          &assignee_uuid,
          assignee_name,
          ts,
          ts
        ],
      )
      .map_err(|e| format!("Gagal membuat tugas workspace SQLite: {e}"))?;
      tx.execute(
        "DELETE FROM workspace_tasks
         WHERE room_id = ?1
           AND id NOT IN (
             SELECT id FROM workspace_tasks WHERE room_id = ?1 ORDER BY created_at_ms DESC LIMIT 200
           )",
        params![room_id],
      )
      .map_err(|e| format!("Gagal memangkas tugas workspace: {e}"))?;
    }

    tx.commit()
      .map_err(|e| format!("Gagal commit tugas workspace SQLite: {e}"))?;
    Ok(())
  }

  pub fn delete_workspace_task(&self, room_id: &str, task_id: &str) -> Result<(), String> {
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi hapus tugas SQLite: {e}"))?;
    tx.execute(
      "DELETE FROM workspace_task_comments WHERE room_id = ?1 AND task_id = ?2",
      params![room_id, task_id],
    )
    .map_err(|e| format!("Gagal hapus komentar tugas SQLite: {e}"))?;
    tx.execute(
      "DELETE FROM workspace_tasks WHERE room_id = ?1 AND id = ?2",
      params![room_id, task_id],
    )
    .map_err(|e| format!("Gagal hapus tugas SQLite: {e}"))?;
    tx.commit()
      .map_err(|e| format!("Gagal commit hapus tugas SQLite: {e}"))?;
    Ok(())
  }

  pub fn add_workspace_task_comment(
    &self,
    room_id: &str,
    task_id: &str,
    author: &str,
    text: &str,
  ) -> Result<(), String> {
    let clean_text: String = text.trim().chars().take(1000).collect();
    if clean_text.is_empty() {
      return Err("Komentar tidak boleh kosong".to_string());
    }
    let clean_author: String = {
      let t = author.trim();
      if t.is_empty() {
        "Pemilik".to_string()
      } else {
        t.chars().take(48).collect()
      }
    };
    let ts = now_ms() as i64;
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal transaksi komentar tugas SQLite: {e}"))?;

    let exists: i64 = tx
      .query_row(
        "SELECT COUNT(1) FROM workspace_tasks WHERE id = ?1 AND room_id = ?2",
        params![task_id, room_id],
        |r| r.get(0),
      )
      .map_err(|e| format!("Gagal cek tugas SQLite: {e}"))?;
    if exists == 0 {
      return Err("Tugas tidak ditemukan".to_string());
    }

    let comment_id = Uuid::now_v7().hyphenated().to_string();
    tx.execute(
      "INSERT INTO workspace_task_comments (id, task_id, room_id, author, text, created_at_ms)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      params![&comment_id, task_id, room_id, &clean_author, &clean_text, ts],
    )
    .map_err(|e| format!("Gagal menyimpan komentar tugas SQLite: {e}"))?;
    tx.execute(
      "UPDATE workspace_tasks SET updated_at_ms = ?1 WHERE id = ?2 AND room_id = ?3",
      params![ts, task_id, room_id],
    )
    .map_err(|e| format!("Gagal update waktu tugas SQLite: {e}"))?;
    tx.commit()
      .map_err(|e| format!("Gagal commit komentar tugas SQLite: {e}"))?;
    Ok(())
  }

  pub fn list_workspace_tasks(&self, room_id: &str) -> Result<Vec<WorkspaceTask>, String> {
    let conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let mut task_stmt = conn
      .prepare(
        "SELECT id, title, description, status, assignee_provider, assignee_uuid, assignee_name, created_at_ms, updated_at_ms
         FROM workspace_tasks
         WHERE room_id = ?1
         ORDER BY created_at_ms ASC",
      )
      .map_err(|e| format!("Gagal menyiapkan kueri workspace_tasks: {e}"))?;

    let mut tasks: Vec<WorkspaceTask> = task_stmt
      .query_map(params![room_id], |r| {
        let ap: Option<String> = r.get(4)?;
        let au: Option<String> = r.get(5)?;
        let assignee = match (ap, au) {
          (Some(pid), Some(uuid)) => ProviderId::parse(&pid).map(|provider_id| AccountKey {
            provider_id,
            uuid,
          }),
          _ => None,
        };
        Ok(WorkspaceTask {
          id: r.get(0)?,
          title: r.get(1)?,
          description: r.get(2)?,
          status: r.get(3)?,
          assignee,
          assignee_name: r.get(6)?,
          created_at_ms: r.get::<_, i64>(7)?.max(0) as u64,
          updated_at_ms: r.get::<_, i64>(8)?.max(0) as u64,
          comments: Vec::new(),
        })
      })
      .map_err(|e| format!("Gagal membaca workspace_tasks: {e}"))?
      .filter_map(Result::ok)
      .collect();

    let mut comment_stmt = conn
      .prepare(
        "SELECT id, task_id, author, text, created_at_ms
         FROM workspace_task_comments
         WHERE room_id = ?1
         ORDER BY created_at_ms ASC",
      )
      .map_err(|e| format!("Gagal menyiapkan kueri komentar tugas: {e}"))?;
    let comment_rows = comment_stmt
      .query_map(params![room_id], |r| {
        Ok((
          r.get::<_, String>(1)?,
          WorkspaceTaskComment {
            id: r.get(0)?,
            author: r.get(2)?,
            text: r.get(3)?,
            created_at_ms: r.get::<_, i64>(4)?.max(0) as u64,
          },
        ))
      })
      .map_err(|e| format!("Gagal membaca komentar tugas: {e}"))?;

    for row in comment_rows {
      if let Ok((tid, comment)) = row {
        if let Some(task) = tasks.iter_mut().find(|t| t.id == tid) {
          task.comments.push(comment);
        }
      }
    }

    Ok(tasks)
  }

  /// One-time idempotent migration from legacy `accounts.json` group records into SQLite.
  pub fn migrate_legacy_group_if_empty(
    &self,
    group: &GroupChatRecord,
  ) -> Result<(usize, usize, usize), String> {
    let mut conn = self
      .conn
      .lock()
      .map_err(|_| "Kunci SQLite terkunci".to_string())?;
    let tx = conn
      .transaction_with_behavior(TransactionBehavior::Immediate)
      .map_err(|e| format!("Gagal memulai transaksi migrasi SQLite: {e}"))?;

    let msg_count: i64 = tx
      .query_row(
        "SELECT COUNT(1) FROM messages WHERE room_id = ?1",
        params![&group.id],
        |r| r.get(0),
      )
      .map_err(|e| format!("Gagal menghitung pesan migrasi: {e}"))?;
    let mut migrated_msgs = 0usize;
    if msg_count == 0 && !group.messages.is_empty() {
      let mut seq = 1i64;
      let mut cur_turn_id = Uuid::now_v7().hyphenated().to_string();
      for m in &group.messages {
        let status = match m.status {
          GroupReplyStatus::Done => "final",
          GroupReplyStatus::Error | GroupReplyStatus::NeedsAuth => "failed",
          GroupReplyStatus::Queued | GroupReplyStatus::Sending | GroupReplyStatus::Streaming | GroupReplyStatus::WaitingApproval => "cancelled",
        };
        let is_human = m.role == "user";
        if is_human {
          cur_turn_id = Uuid::now_v7().hyphenated().to_string();
        }
        let sender_type = if is_human { "human" } else { "ai" };
        let sender_id = if is_human {
          "owner".to_string()
        } else if let Some(ref sk) = m.sender {
          format!("{}:{}", sk.provider_id.as_str(), sk.uuid)
        } else {
          "ai".to_string()
        };
        let sender_name = if is_human {
          "Owner".to_string()
        } else if m.sender_name.trim().is_empty() {
          "AI".to_string()
        } else {
          m.sender_name.trim().to_string()
        };
        let mentions_vec: Vec<String> = m
          .targets
          .iter()
          .map(|k| format!("{}:{}", k.provider_id.as_str(), k.uuid))
          .collect();
        let mentions_json = serde_json::to_string(&mentions_vec).unwrap_or_else(|_| "[]".to_string());
        let id = if m.id.trim().is_empty() {
          Uuid::now_v7().hyphenated().to_string()
        } else {
          m.id.clone()
        };
        let created_at = iso_from_ms(m.created_at_ms);
        tx.execute(
          "INSERT OR IGNORE INTO messages (
             id, room_id, seq, turn_id, client_dedupe_key, sender_type, sender_id, sender_name,
             msg_type, content_text, reply_to_id, mentions_json, status, error_detail, is_pinned, created_at
           ) VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, 'text', ?8, ?9, ?10, ?11, ?12, 0, ?13)",
          params![
            &id,
            &group.id,
            seq,
            &cur_turn_id,
            sender_type,
            &sender_id,
            &sender_name,
            &m.content,
            &m.reply_to,
            &mentions_json,
            status,
            &m.error,
            &created_at
          ],
        )
        .map_err(|e| format!("Gagal migrasi pesan ke SQLite: {e}"))?;
        seq += 1;
        migrated_msgs += 1;
      }
    }

    let mem_count: i64 = tx
      .query_row(
        "SELECT COUNT(1) FROM shared_memory WHERE room_id = ?1",
        params![&group.id],
        |r| r.get(0),
      )
      .map_err(|e| format!("Gagal hitung shared_memory migrasi: {e}"))?;
    let mut migrated_mems = 0usize;
    if mem_count == 0 && !group.shared_memory.is_empty() {
      let mut seq = 1i64;
      for entry in &group.shared_memory {
        if Self::validate_shared_memory_text(&entry.text).is_err() {
          continue;
        }
        let kind = match entry.source.trim().to_ascii_lowercase().as_str() {
          "summary" | "decision" | "task" | "pin" | "file" => entry.source.trim().to_ascii_lowercase(),
          _ => "decision".to_string(),
        };
        let created_by = entry.author.as_deref().unwrap_or("Pemilik");
        let created_at = iso_from_ms(entry.created_at_ms);
        tx.execute(
          "INSERT OR IGNORE INTO shared_memory (id, room_id, seq, kind, ref_message_id, content_text, created_by, created_at)
           VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7)",
          params![&entry.id, &group.id, seq, &kind, &entry.text, created_by, &created_at],
        )
        .map_err(|e| format!("Gagal migrasi shared_memory SQLite: {e}"))?;
        seq += 1;
        migrated_mems += 1;
      }
    }

    let task_count: i64 = tx
      .query_row(
        "SELECT COUNT(1) FROM workspace_tasks WHERE room_id = ?1",
        params![&group.id],
        |r| r.get(0),
      )
      .map_err(|e| format!("Gagal hitung workspace_tasks migrasi: {e}"))?;
    let mut migrated_tasks = 0usize;
    if task_count == 0 && !group.workspace_tasks.is_empty() {
      for t in &group.workspace_tasks {
        let ap = t.assignee.as_ref().map(|k| k.provider_id.as_str().to_string());
        let au = t.assignee.as_ref().map(|k| k.uuid.clone());
        tx.execute(
          "INSERT OR IGNORE INTO workspace_tasks (
             id, room_id, title, description, status, assignee_provider, assignee_uuid, assignee_name, created_at_ms, updated_at_ms
           ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
          params![
            &t.id,
            &group.id,
            &t.title,
            &t.description,
            &t.status,
            &ap,
            &au,
            &t.assignee_name,
            t.created_at_ms as i64,
            t.updated_at_ms as i64
          ],
        )
        .map_err(|e| format!("Gagal migrasi tugas workspace SQLite: {e}"))?;
        for c in &t.comments {
          tx.execute(
            "INSERT OR IGNORE INTO workspace_task_comments (id, task_id, room_id, author, text, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![&c.id, &t.id, &group.id, &c.author, &c.text, c.created_at_ms as i64],
          )
          .map_err(|e| format!("Gagal migrasi komentar tugas SQLite: {e}"))?;
        }
        migrated_tasks += 1;
      }
    }

    tx.commit()
      .map_err(|e| format!("Gagal commit migrasi SQLite: {e}"))?;
    Ok((migrated_msgs, migrated_mems, migrated_tasks))
  }

  pub fn health_status(&self) -> DbHealthStatus {
    let Ok(conn) = self.conn.lock() else {
      return DbHealthStatus {
        journal_mode: "lock_error".to_string(),
        busy_timeout_ms: 0,
        total_messages: 0,
        total_shared_memory: 0,
        db_path: self.db_path.clone(),
      };
    };
    let journal_mode: String = conn
      .query_row("PRAGMA journal_mode", [], |r| r.get(0))
      .unwrap_or_else(|_| "unknown".to_string());
    let busy_timeout_ms: i64 = conn
      .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
      .unwrap_or(0);
    let total_messages: i64 = conn
      .query_row("SELECT COUNT(1) FROM messages", [], |r| r.get(0))
      .unwrap_or(0);
    let total_shared_memory: i64 = conn
      .query_row("SELECT COUNT(1) FROM shared_memory", [], |r| r.get(0))
      .unwrap_or(0);
    DbHealthStatus {
      journal_mode,
      busy_timeout_ms,
      total_messages,
      total_shared_memory,
      db_path: self.db_path.clone(),
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use std::fs;

  fn temp_db_path(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
      "nexus-lab-test-{}-{}.db",
      name,
      Uuid::new_v4().hyphenated()
    ))
  }

  #[test]
  fn wal_mode_and_busy_timeout_configured_on_disk_db() {
    let path = temp_db_path("wal");
    let db = ChatDb::open(&path).expect("open db");
    let health = db.health_status();
    assert_eq!(health.journal_mode.to_ascii_lowercase(), "wal");
    assert_eq!(health.busy_timeout_ms, 5000);
    drop(db);
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(format!("{}-wal", path.display()));
    let _ = fs::remove_file(format!("{}-shm", path.display()));
  }

  #[test]
  fn monotonic_seq_and_client_dedupe_key_prevent_duplicates() {
    let db = ChatDb::open_in_memory().unwrap();
    let (m1, deduped1) = db
      .insert_message(NewMessageParams {
        room_id: "room-1".into(),
        turn_id: "turn-1".into(),
        client_dedupe_key: Some("k-1".into()),
        sender_type: "human".into(),
        sender_id: "owner".into(),
        sender_name: "Owner".into(),
        msg_type: "text".into(),
        content_text: "Halo semua".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "final".into(),
        error_detail: None,
      })
      .unwrap();
    assert!(!deduped1);
    assert_eq!(m1.seq, 1);

    // Retry with same client_dedupe_key must return existing message
    let (m1_dup, deduped2) = db
      .insert_message(NewMessageParams {
        room_id: "room-1".into(),
        turn_id: "turn-99".into(),
        client_dedupe_key: Some("k-1".into()),
        sender_type: "human".into(),
        sender_id: "owner".into(),
        sender_name: "Owner".into(),
        msg_type: "text".into(),
        content_text: "Duplikat".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "final".into(),
        error_detail: None,
      })
      .unwrap();
    assert!(deduped2);
    assert_eq!(m1_dup.id, m1.id);
    assert_eq!(m1_dup.seq, 1);

    let (m2, _) = db
      .insert_message(NewMessageParams {
        room_id: "room-1".into(),
        turn_id: "turn-1".into(),
        client_dedupe_key: None,
        sender_type: "ai".into(),
        sender_id: "muse:a1".into(),
        sender_name: "OneDay".into(),
        msg_type: "text".into(),
        content_text: "".into(),
        reply_to_id: Some(m1.id.clone()),
        mentions: vec![],
        status: "streaming".into(),
        error_detail: None,
      })
      .unwrap();
    assert_eq!(m2.seq, 2);

    // Different room starts its own seq from 1
    let (r2_m1, _) = db
      .insert_message(NewMessageParams {
        room_id: "room-2".into(),
        turn_id: "turn-2".into(),
        client_dedupe_key: Some("k-1".into()),
        sender_type: "human".into(),
        sender_id: "owner".into(),
        sender_name: "Owner".into(),
        msg_type: "text".into(),
        content_text: "Room 2".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "final".into(),
        error_detail: None,
      })
      .unwrap();
    assert_eq!(r2_m1.seq, 1);
  }

  #[test]
  fn finalized_messages_are_immutable_and_anti_stacking_holds() {
    let db = ChatDb::open_in_memory().unwrap();
    let (ai1, _) = db
      .insert_message(NewMessageParams {
        room_id: "r1".into(),
        turn_id: "t1".into(),
        client_dedupe_key: None,
        sender_type: "ai".into(),
        sender_id: "muse:oneday".into(),
        sender_name: "OneDay".into(),
        msg_type: "text".into(),
        content_text: "".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "streaming".into(),
        error_detail: None,
      })
      .unwrap();
    assert!(db.update_streaming_content(&ai1.id, "Jawaban 1 parsial").unwrap());
    let finalized = db.finalize_message(&ai1.id, "Jawaban pertama final").unwrap().unwrap();
    assert_eq!(finalized.status, "final");

    // Attempt to append/overwrite finalized row MUST be rejected
    assert!(!db.update_streaming_content(&ai1.id, "Ditumpuk").unwrap());
    assert!(db.reopen_failed_for_retry("r1", &ai1.id).unwrap().is_none());

    // Second AI reply inserts a separate bubble row
    let (ai2, _) = db
      .insert_message(NewMessageParams {
        room_id: "r1".into(),
        turn_id: "t2".into(),
        client_dedupe_key: None,
        sender_type: "ai".into(),
        sender_id: "muse:oneday".into(),
        sender_name: "OneDay".into(),
        msg_type: "text".into(),
        content_text: "".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "streaming".into(),
        error_detail: None,
      })
      .unwrap();
    db.finalize_message(&ai2.id, "Jawaban kedua terpisah").unwrap();

    let all = db.get_messages_since("r1", 0).unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].content_text, "Jawaban pertama final");
    assert_eq!(all[1].content_text, "Jawaban kedua terpisah");
    assert_ne!(all[0].id, all[1].id);
  }

  #[test]
  fn persistence_across_reopen_crash_recovery_and_since_query() {
    let path = temp_db_path("persist");
    {
      let db = ChatDb::open(&path).unwrap();
      let _ = db
        .insert_message(NewMessageParams {
          room_id: "r1".into(),
          turn_id: "t1".into(),
          client_dedupe_key: None,
          sender_type: "human".into(),
          sender_id: "owner".into(),
          sender_name: "Owner".into(),
          msg_type: "text".into(),
          content_text: "Pesan 1".into(),
          reply_to_id: None,
          mentions: vec![],
          status: "final".into(),
          error_detail: None,
        })
        .unwrap();
      let (ai_done, _) = db
        .insert_message(NewMessageParams {
          room_id: "r1".into(),
          turn_id: "t1".into(),
          client_dedupe_key: None,
          sender_type: "ai".into(),
          sender_id: "muse:dara".into(),
          sender_name: "Dara".into(),
          msg_type: "text".into(),
          content_text: "".into(),
          reply_to_id: None,
          mentions: vec![],
          status: "streaming".into(),
          error_detail: None,
        })
        .unwrap();
      db.finalize_message(&ai_done.id, "Selesai").unwrap();

      // Simulate crash while ai_stale is still streaming
      let (ai_stale, _) = db
        .insert_message(NewMessageParams {
          room_id: "r1".into(),
          turn_id: "t2".into(),
          client_dedupe_key: None,
          sender_type: "ai".into(),
          sender_id: "muse:aira".into(),
          sender_name: "Aira".into(),
          msg_type: "text".into(),
          content_text: "Setengah".into(),
          reply_to_id: None,
          mentions: vec![],
          status: "streaming".into(),
          error_detail: None,
        })
        .unwrap();
      assert_eq!(ai_stale.seq, 3);
    }

    let reopened = ChatDb::open(&path).unwrap();
    let since_1 = reopened.get_messages_since("r1", 1).unwrap();
    assert_eq!(since_1.len(), 2);
    assert_eq!(since_1[0].seq, 2);
    assert_eq!(since_1[0].status, "final");
    assert_eq!(since_1[1].seq, 3);
    assert_eq!(since_1[1].status, "cancelled");
    assert_eq!(since_1[1].content_text, "Setengah");

    drop(reopened);
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(format!("{}-wal", path.display()));
    let _ = fs::remove_file(format!("{}-shm", path.display()));
  }

  #[test]
  fn shared_memory_enforces_secret_filter_final_only_and_200_cap() {
    let db = ChatDb::open_in_memory().unwrap();
    let err = db
      .add_shared_memory("r1", "decision", None, "api_key=abc12345678", "Owner")
      .unwrap_err();
    assert!(err.contains("token"));

    let (streaming_msg, _) = db
      .insert_message(NewMessageParams {
        room_id: "r1".into(),
        turn_id: "t1".into(),
        client_dedupe_key: None,
        sender_type: "ai".into(),
        sender_id: "muse:yuna".into(),
        sender_name: "Yuna".into(),
        msg_type: "text".into(),
        content_text: "Belum final".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "streaming".into(),
        error_detail: None,
      })
      .unwrap();
    let ref_err = db
      .add_shared_memory(
        "r1",
        "pin",
        Some(&streaming_msg.id),
        "Belum final",
        "Owner",
      )
      .unwrap_err();
    assert!(ref_err.contains("final"));

    db.finalize_message(&streaming_msg.id, "Sudah final").unwrap();
    db.add_shared_memory(
      "r1",
      "pin",
      Some(&streaming_msg.id),
      "Keputusan final tercatat",
      "Owner",
    )
    .unwrap();

    for i in 0..210 {
      db.add_shared_memory("r1", "decision", None, &format!("Entri #{i}"), "Owner")
        .unwrap();
    }
    let rows = db.list_shared_memory("r1").unwrap();
    assert_eq!(rows.len(), MAX_SHARED_MEMORY_PER_ROOM);
    assert!(rows.last().unwrap().content_text.contains("209"));
  }

  #[test]
  fn reactions_pins_search_pagination_attachments_and_polls_persist() {
    let path = temp_db_path("tahap34");
    let poll_id;
    let m1_id;
    {
      let db = ChatDb::open(&path).unwrap();
      let (m1, _) = db
        .insert_message(NewMessageParams {
          room_id: "r1".into(),
          turn_id: "t1".into(),
          client_dedupe_key: None,
          sender_type: "human".into(),
          sender_id: "owner".into(),
          sender_name: "Owner".into(),
          msg_type: "text".into(),
          content_text: "Pembahasan arsitektur database penting".into(),
          reply_to_id: None,
          mentions: vec![],
          status: "final".into(),
          error_detail: None,
        })
        .unwrap();
      m1_id = m1.id.clone();
      let _ = db
        .insert_message(NewMessageParams {
          room_id: "r1".into(),
          turn_id: "t1".into(),
          client_dedupe_key: None,
          sender_type: "ai".into(),
          sender_id: "muse:dara".into(),
          sender_name: "Dara".into(),
          msg_type: "text".into(),
          content_text: "Siap dikerjakan".into(),
          reply_to_id: Some(m1.id.clone()),
          mentions: vec![],
          status: "final".into(),
          error_detail: None,
        })
        .unwrap();
      let (poll, _) = db
        .insert_message(NewMessageParams {
          room_id: "r1".into(),
          turn_id: "t2".into(),
          client_dedupe_key: None,
          sender_type: "human".into(),
          sender_id: "owner".into(),
          sender_name: "Owner".into(),
          msg_type: "poll".into(),
          content_text: serde_json::json!({
            "question": "Pilih jadwal rilis?",
            "options": ["Besok", "Lusa"]
          })
          .to_string(),
          reply_to_id: None,
          mentions: vec![],
          status: "final".into(),
          error_detail: None,
        })
        .unwrap();
      poll_id = poll.id.clone();

      db.toggle_reaction("r1", &m1_id, "owner", "🔥").unwrap();
      db.set_message_pinned("r1", &m1_id, true).unwrap();
      db.vote_poll("r1", &poll_id, "owner", 1).unwrap();
      db.set_room_policy("r1", "mention_only", true).unwrap();
    }

    let db2 = ChatDb::open(&path).unwrap();
    let policy = db2.get_room_policy("r1").unwrap();
    assert_eq!(policy.policy, "mention_only");
    assert!(policy.debate_mode);

    let hits = db2.search_room_messages("r1", "arsitektur", 20).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].seq, 1);
    assert!(hits[0].is_pinned);
    assert_eq!(hits[0].reactions[0].emoji, "🔥");
    assert_eq!(hits[0].reactions[0].count, 1);

    let page1 = db2.get_messages_page("r1", None, 2).unwrap();
    assert!(page1.has_older);
    assert_eq!(page1.messages.len(), 2);
    assert_eq!(page1.messages[0].seq, 2);
    assert_eq!(page1.messages[1].seq, 3);
    assert_eq!(page1.messages[1].poll_votes[0].option_index, 1);

    let page2 = db2.get_messages_page("r1", Some(2), 2).unwrap();
    assert!(!page2.has_older);
    assert_eq!(page2.messages.len(), 1);
    assert_eq!(page2.messages[0].seq, 1);

    drop(db2);
    let _ = fs::remove_file(&path);
    let _ = fs::remove_file(format!("{}-wal", path.display()));
    let _ = fs::remove_file(format!("{}-shm", path.display()));
  }
}
