use crate::attachments::read_attachment_as_data_url;
use crate::chat_db::{ChatDb, RoomMessage};
use crate::group_transport::{build_openai_endpoint, extract_openai_sse_delta};
use crate::storage::{ExternalAgentRecord, WorkspaceTask};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAiChatMessage {
  pub role: String,
  pub content: String,
  #[serde(skip)]
  pub image_data_urls: Vec<String>,
}

impl OpenAiChatMessage {
  pub fn to_api_value(&self) -> Value {
    if self.image_data_urls.is_empty() {
      serde_json::json!({
        "role": self.role,
        "content": self.content
      })
    } else {
      let mut parts = vec![serde_json::json!({
        "type": "text",
        "text": self.content
      })];
      for url in &self.image_data_urls {
        parts.push(serde_json::json!({
          "type": "image_url",
          "image_url": { "url": url }
        }));
      }
      serde_json::json!({
        "role": self.role,
        "content": parts
      })
    }
  }
}

#[derive(Debug, Clone, Default)]
pub struct TranscriptTargetInfo {
  pub sender_id: String,
  pub name: String,
  pub role_hint: Option<String>,
  pub peer_names: Vec<String>,
  pub shared_context: String,
  pub supports_vision: bool,
  pub app_data_dir: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct BuiltTranscript {
  pub system_prompt: String,
  pub messages: Vec<OpenAiChatMessage>,
  pub history_count: usize,
}

fn clip_unicode(text: &str, max_chars: usize) -> String {
  let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
  let trimmed = collapsed.trim();
  let mut chars = trimmed.chars();
  let head: String = chars.by_ref().take(max_chars).collect();
  if chars.next().is_some() {
    format!("{head}...")
  } else {
    head
  }
}

impl BuiltTranscript {
  pub fn build_from_db(
    db: &ChatDb,
    room_id: &str,
    target: &TranscriptTargetInfo,
  ) -> Result<Self, String> {
    let recent = db.get_recent_final_messages(room_id, 40)?;
    let by_id: HashMap<String, RoomMessage> =
      recent.iter().map(|m| (m.id.clone(), m.clone())).collect();

    let memories = db.list_shared_memory(room_id)?;
    let tasks: Vec<WorkspaceTask> = db
      .list_workspace_tasks(room_id)?
      .into_iter()
      .filter(|t| t.status != "done")
      .collect();

    let peers_desc = if target.peer_names.is_empty() {
      "Owner".to_string()
    } else {
      let peer_list = target
        .peer_names
        .iter()
        .map(|n| format!("@{n}"))
        .collect::<Vec<_>>()
        .join(", ");
      format!("Owner dan {} AI lain: {peer_list}", target.peer_names.len())
    };

    let mut sys_parts = vec![format!(
      "Kamu adalah {} (@{}). Kamu berada di grup diskusi Nexus Lab bersama {}. Jawab langsung sebagai dirimu sendiri dalam Bahasa Indonesia tanpa menulis ulang awalan '[{}]:'.",
      target.name, target.name, peers_desc, target.name
    )];

    if let Some(role) = target
      .role_hint
      .as_deref()
      .map(str::trim)
      .filter(|s| !s.is_empty())
    {
      sys_parts.push(format!("[Peran Anggota]\nFokuskan jawabanmu dari peran: {role}"));
    }

    if !target.shared_context.trim().is_empty() {
      let clipped_ctx: String = target.shared_context.trim().chars().take(1500).collect();
      sys_parts.push(format!("[Konteks Grup]\n{clipped_ctx}"));
    }

    if !memories.is_empty() {
      let mut mem_lines = Vec::new();
      let mut chars = 0usize;
      for row in memories.iter().rev() {
        let line = format!("- [{} | {}] {}", row.kind, row.created_by, row.content_text.trim());
        let len = line.chars().count();
        if chars + len > 1500 && !mem_lines.is_empty() {
          break;
        }
        chars += len;
        mem_lines.push(line);
      }
      mem_lines.reverse();
      sys_parts.push(format!("[Memori Bersama Grup]\n{}", mem_lines.join("\n")));
    }

    if !tasks.is_empty() {
      let mut task_lines = Vec::new();
      let mut chars = 0usize;
      for t in tasks.iter().rev() {
        let pic = if t.assignee_name.trim().is_empty() {
          "belum ditugaskan"
        } else {
          t.assignee_name.trim()
        };
        let mut line = format!("- [{} | PIC: {}] {}", t.status, pic, t.title.trim());
        if !t.description.trim().is_empty() {
          line.push_str(&format!(" — {}", clip_unicode(&t.description, 120)));
        }
        if !t.comments.is_empty() {
          let latest: Vec<String> = t
            .comments
            .iter()
            .rev()
            .take(2)
            .rev()
            .map(|c| format!("{}: {}", c.author, clip_unicode(&c.text, 80)))
            .collect();
          line.push_str(&format!(" (Komentar: {})", latest.join(" | ")));
        }
        let len = line.chars().count();
        if chars + len > 1500 && !task_lines.is_empty() {
          break;
        }
        chars += len;
        task_lines.push(line);
      }
      task_lines.reverse();
      sys_parts.push(format!("[Tugas Workspace Aktif]\n{}", task_lines.join("\n")));
    }

    sys_parts.push(
      "Hanya gunakan @NamaAI jika kamu benar-benar membutuhkan jawaban atau verifikasi dari AI tersebut. Jangan men-tag semua orang di akhir pesan jika diskusi sudah cukup terjawab.".to_string(),
    );

    let system_prompt = sys_parts.join("\n\n");
    let mut messages = Vec::with_capacity(recent.len() + 1);
    messages.push(OpenAiChatMessage {
      role: "system".to_string(),
      content: system_prompt.clone(),
      image_data_urls: Vec::new(),
    });

    for (idx, m) in recent.iter().enumerate() {
      if m.content_text.trim().is_empty() && m.attachments.is_empty() {
        continue;
      }
      if m.sender_type == "ai" && m.sender_id == target.sender_id {
        messages.push(OpenAiChatMessage {
          role: "assistant".to_string(),
          content: m.content_text.clone(),
          image_data_urls: Vec::new(),
        });
      } else {
        let mut body = String::new();
        if let Some(ref reply_id) = m.reply_to_id {
          let parent_opt = by_id
            .get(reply_id)
            .cloned()
            .or_else(|| db.get_message_by_id(reply_id).ok().flatten());
          if let Some(parent) = parent_opt {
            let snippet = clip_unicode(&parent.content_text, 80);
            body.push_str(&format!(
              "(Membalas #{} oleh {}: \"{}\")\n",
              parent.seq, parent.sender_name, snippet
            ));
          }
        }
        let formatted_content = if m.msg_type == "poll" {
          if let Ok(v) = serde_json::from_str::<Value>(&m.content_text) {
            let q = v.get("question").and_then(|x| x.as_str()).unwrap_or("Voting");
            let opts = v
              .get("options")
              .and_then(|x| x.as_array())
              .map(|arr| {
                arr
                  .iter()
                  .filter_map(|o| o.as_str())
                  .collect::<Vec<_>>()
                  .join(" | ")
              })
              .unwrap_or_default();
            format!("[Voting: {q}] Opsi: {opts}")
          } else {
            m.content_text.clone()
          }
        } else {
          m.content_text.clone()
        };
        body.push_str(&format!("[{} | #{}]: {}", m.sender_name, m.seq, formatted_content));

        let mut image_urls = Vec::new();
        let attach_vision = target.supports_vision && idx + 3 >= recent.len();
        for att in &m.attachments {
          body.push_str(&format!("\n[Lampiran {}: {}]", att.kind, att.file_name));
          if let Some(ref extracted) = att.extracted_text {
            let clipped = clip_unicode(extracted, 3000);
            body.push_str(&format!("\n[Isi Dokumen/Transkrip]: {clipped}"));
          } else if att.kind == "image" {
            if attach_vision {
              if let Some(ref dir) = target.app_data_dir {
                if let Ok(url) =
                  read_attachment_as_data_url(dir, &att.local_rel_path, &att.mime_type)
                {
                  image_urls.push(url);
                }
              }
            } else if !target.supports_vision {
              body.push_str(" (catatan: gambar terlampir, model ini hanya memproses teks)");
            }
          }
        }

        messages.push(OpenAiChatMessage {
          role: "user".to_string(),
          content: body,
          image_data_urls: image_urls,
        });
      }
    }

    Ok(Self {
      system_prompt,
      messages,
      history_count: recent.len(),
    })
  }

  /// Renders a deterministic single-turn prompt string for web-session protocols (Muse/Hark/Cue/Dot/Xiaodou).
  pub fn render_single_turn_prompt(&self, target_name: &str) -> String {
    let mut sections = vec![self.system_prompt.clone()];
    let mut transcript_lines = Vec::new();
    for msg in &self.messages {
      if msg.role == "system" {
        continue;
      }
      if msg.role == "assistant" {
        transcript_lines.push(format!("[{target_name} (kamu)]: {}", msg.content));
      } else {
        transcript_lines.push(msg.content.clone());
      }
    }
    if !transcript_lines.is_empty() {
      sections.push(format!("[Transkrip Diskusi Grup]\n{}", transcript_lines.join("\n")));
    }
    sections.push(format!(
      "[Instruksi Giliran]\nBerikan hanya 1 balasan terbaru dari dirimu sebagai {target_name} untuk menanggapi pesan terbaru di atas. Jangan mengulang jawabanmu sebelumnya dan jangan menulis awalan '[{target_name}]:'."
    ));
    sections.join("\n\n")
  }
}

pub enum OpenAiTurnOutcome {
  Completed(String),
  Cancelled(String),
  Failed(String),
}

/// Streams a structured multi-turn OpenAI-compatible request with cancellation support.
pub async fn execute_openai_api_messages<F>(
  agent: &ExternalAgentRecord,
  messages: &[OpenAiChatMessage],
  mut on_progress: F,
  mut cancel_rx: tokio::sync::watch::Receiver<bool>,
) -> OpenAiTurnOutcome
where
  F: FnMut(String),
{
  let endpoint = build_openai_endpoint(&agent.base_url);
  let client = match crate::platform::new_reqwest_client_builder()
    .connect_timeout(Duration::from_secs(15))
    .timeout(Duration::from_secs(90))
    .build()
  {
    Ok(c) => c,
    Err(e) => return OpenAiTurnOutcome::Failed(format!("Gagal inisialisasi HTTP client: {e}")),
  };

  let api_messages: Vec<Value> = messages.iter().map(OpenAiChatMessage::to_api_value).collect();
  let body = serde_json::json!({
    "model": agent.model,
    "stream": true,
    "messages": api_messages,
  });
  let body_bytes = match serde_json::to_vec(&body) {
    Ok(b) => b,
    Err(e) => return OpenAiTurnOutcome::Failed(format!("Gagal serialisasi payload API: {e}")),
  };

  let mut req = client
    .post(&endpoint)
    .header(reqwest::header::CONTENT_TYPE, "application/json")
    .body(body_bytes);
  if !agent.api_key.trim().is_empty() {
    req = req.bearer_auth(agent.api_key.trim());
  }

  let send_res = tokio::select! {
    _ = wait_until_cancelled(&mut cancel_rx) => return OpenAiTurnOutcome::Cancelled(String::new()),
    res = req.send() => res,
  };
  let mut resp = match send_res {
    Ok(r) => r,
    Err(e) => return OpenAiTurnOutcome::Failed(format!("Request API gagal: {e}")),
  };

  let status = resp.status();
  if !status.is_success() {
    let raw_err = resp.text().await.unwrap_or_default();
    let msg = serde_json::from_str::<Value>(&raw_err)
      .ok()
      .and_then(|v| {
        v.get("error")
          .and_then(|e| e.get("message"))
          .and_then(|m| m.as_str())
          .map(ToString::to_string)
      })
      .unwrap_or_else(|| raw_err.chars().take(240).collect());
    return OpenAiTurnOutcome::Failed(format!("HTTP {}: {}", status.as_u16(), msg.trim()));
  }

  let content_type = resp
    .headers()
    .get(reqwest::header::CONTENT_TYPE)
    .and_then(|v| v.to_str().ok())
    .unwrap_or("")
    .to_ascii_lowercase();

  if !content_type.contains("text/event-stream") && content_type.contains("json") {
    let text_res = tokio::select! {
      _ = wait_until_cancelled(&mut cancel_rx) => return OpenAiTurnOutcome::Cancelled(String::new()),
      res = resp.text() => res,
    };
    let raw_json = match text_res {
      Ok(t) => t,
      Err(e) => return OpenAiTurnOutcome::Failed(format!("Gagal membaca JSON API: {e}")),
    };
    let Ok(parsed) = serde_json::from_str::<Value>(&raw_json) else {
      return OpenAiTurnOutcome::Failed("Respons JSON API tidak valid".to_string());
    };
    let Some(reply) = parsed
      .get("choices")
      .and_then(|c| c.get(0))
      .and_then(|c0| c0.get("message"))
      .and_then(|m| m.get("content"))
      .and_then(|v| v.as_str())
      .map(|s| s.trim().to_string())
      .filter(|s| !s.is_empty())
    else {
      return OpenAiTurnOutcome::Failed("JSON API tidak berisi teks balasan".to_string());
    };
    return OpenAiTurnOutcome::Completed(reply);
  }

  let mut accumulated = String::new();
  let mut line_buf: Vec<u8> = Vec::new();
  let mut raw_fallback: Vec<u8> = Vec::new();
  let mut last_emit = Instant::now() - Duration::from_secs(1);

  loop {
    let chunk_res = tokio::select! {
      _ = wait_until_cancelled(&mut cancel_rx) => {
        return OpenAiTurnOutcome::Cancelled(accumulated.trim().to_string());
      }
      res = resp.chunk() => res,
    };
    match chunk_res {
      Ok(Some(chunk)) => {
        if raw_fallback.len() < 16384 {
          let take = (16384 - raw_fallback.len()).min(chunk.len());
          raw_fallback.extend_from_slice(&chunk[..take]);
        }
        line_buf.extend_from_slice(&chunk);
        while let Some(pos) = line_buf.iter().position(|&b| b == b'\n') {
          let line_bytes: Vec<u8> = line_buf.drain(..=pos).collect();
          let line = String::from_utf8_lossy(&line_bytes);
          if let Some(delta) = extract_openai_sse_delta(&line) {
            accumulated.push_str(&delta);
          }
        }
        if !accumulated.is_empty() && last_emit.elapsed() >= Duration::from_millis(45) {
          last_emit = Instant::now();
          on_progress(accumulated.trim().to_string());
        }
      }
      Ok(None) => break,
      Err(e) => {
        if *cancel_rx.borrow() {
          return OpenAiTurnOutcome::Cancelled(accumulated.trim().to_string());
        }
        return OpenAiTurnOutcome::Failed(format!("Stream API terputus: {e}"));
      }
    }
  }

  if !line_buf.is_empty() {
    let line = String::from_utf8_lossy(&line_buf);
    if let Some(delta) = extract_openai_sse_delta(&line) {
      accumulated.push_str(&delta);
    }
  }

  if accumulated.trim().is_empty() && !raw_fallback.is_empty() {
    let fallback_txt = String::from_utf8_lossy(&raw_fallback);
    if let Ok(parsed) = serde_json::from_str::<Value>(fallback_txt.trim()) {
      if let Some(content) = parsed
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c0| c0.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|v| v.as_str())
      {
        accumulated = content.to_string();
      }
    }
  }

  let final_text = accumulated.trim().to_string();
  if final_text.is_empty() {
    OpenAiTurnOutcome::Failed("API tidak mengembalikan teks balasan".to_string())
  } else {
    OpenAiTurnOutcome::Completed(final_text)
  }
}

async fn wait_until_cancelled(rx: &mut tokio::sync::watch::Receiver<bool>) {
  if *rx.borrow() {
    return;
  }
  while rx.changed().await.is_ok() {
    if *rx.borrow() {
      return;
    }
  }
  std::future::pending::<()>().await;
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::chat_db::NewMessageParams;

  fn insert_final(
    db: &ChatDb,
    room_id: &str,
    sender_type: &str,
    sender_id: &str,
    sender_name: &str,
    content: &str,
    reply_to_id: Option<String>,
  ) -> RoomMessage {
    let (msg, _) = db
      .insert_message(NewMessageParams {
        room_id: room_id.to_string(),
        turn_id: "turn-x".to_string(),
        client_dedupe_key: None,
        sender_type: sender_type.to_string(),
        sender_id: sender_id.to_string(),
        sender_name: sender_name.to_string(),
        msg_type: "text".to_string(),
        content_text: content.to_string(),
        reply_to_id,
        mentions: vec![],
        status: "final".to_string(),
        error_detail: None,
      })
      .unwrap();
    msg
  }

  #[test]
  fn transcript_builder_uses_last_40_final_ascending_and_ignores_streaming() {
    let db = ChatDb::open_in_memory().unwrap();
    for i in 1..=45 {
      insert_final(
        &db,
        "room-a",
        "human",
        "owner",
        "Owner",
        &format!("Pesan ke-{i}"),
        None,
      );
    }
    // Streaming / failed / cancelled messages must NOT leak into transcript
    let _ = db
      .insert_message(NewMessageParams {
        room_id: "room-a".into(),
        turn_id: "t-live".into(),
        client_dedupe_key: None,
        sender_type: "ai".into(),
        sender_id: "muse:aira".into(),
        sender_name: "Aira".into(),
        msg_type: "text".into(),
        content_text: "Sedang mengetik rahasia".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "streaming".into(),
        error_detail: None,
      })
      .unwrap();

    let built = BuiltTranscript::build_from_db(
      &db,
      "room-a",
      &TranscriptTargetInfo {
        sender_id: "muse:dara".into(),
        name: "Dara".into(),
        role_hint: None,
        peer_names: vec!["Aira".into(), "Yuna".into()],
        shared_context: String::new(),
        ..Default::default()
      },
    )
    .unwrap();

    assert_eq!(built.history_count, 40);
    // 1 system + 40 messages
    assert_eq!(built.messages.len(), 41);
    assert!(built.messages[1].content.contains("[Owner | #6]: Pesan ke-6"));
    assert!(built.messages[40].content.contains("[Owner | #45]: Pesan ke-45"));
    assert!(!built
      .messages
      .iter()
      .any(|m| m.content.contains("Sedang mengetik rahasia")));
  }

  #[test]
  fn transcript_builder_maps_target_assistant_others_user_and_reply_snippet() {
    let db = ChatDb::open_in_memory().unwrap();
    let owner1 = insert_final(
      &db,
      "room-b",
      "human",
      "owner",
      "Owner",
      "Tolong bahas arsitektur database SQLite WAL yang panjang sekali supaya terpotong 80 karakter dengan rapi di konteks balasan nanti.",
      None,
    );
    let _dara1 = insert_final(
      &db,
      "room-b",
      "ai",
      "muse:dara",
      "Dara",
      "Saya setuju pakai WAL agar concurrent reads aman.",
      Some(owner1.id.clone()),
    );
    let aira1 = insert_final(
      &db,
      "room-b",
      "ai",
      "muse:aira",
      "Aira",
      "Angka unik saya 719, pastikan busy_timeout = 5000.",
      Some(owner1.id.clone()),
    );
    let _owner2 = insert_final(
      &db,
      "room-b",
      "human",
      "owner",
      "Owner",
      "Bagaimana tanggapanmu Dara?",
      Some(aira1.id.clone()),
    );

    let built = BuiltTranscript::build_from_db(
      &db,
      "room-b",
      &TranscriptTargetInfo {
        sender_id: "muse:dara".into(),
        name: "Dara".into(),
        role_hint: Some("Arsitek Backend".into()),
        peer_names: vec!["Aira".into(), "Yuna".into(), "YoonJung".into(), "Oneday".into()],
        shared_context: "Fokus Android 15".into(),
        ..Default::default()
      },
    )
    .unwrap();

    assert!(built.system_prompt.contains("Kamu adalah Dara (@Dara)."));
    assert!(built.system_prompt.contains("@Aira, @Yuna, @YoonJung, @Oneday"));
    assert!(built.system_prompt.contains("[Peran Anggota]\nFokuskan jawabanmu dari peran: Arsitek Backend"));
    assert!(built.system_prompt.contains("[Konteks Grup]\nFokus Android 15"));

    assert_eq!(built.messages[1].role, "user");
    assert_eq!(built.messages[1].content, format!("[Owner | #1]: {}", owner1.content_text));

    // Target AI own turn -> assistant role without user prefix
    assert_eq!(built.messages[2].role, "assistant");
    assert_eq!(
      built.messages[2].content,
      "Saya setuju pakai WAL agar concurrent reads aman."
    );

    // Other AI turn -> user role with [Name | #seq]: prefix and reply_to 80-char snippet
    assert_eq!(built.messages[3].role, "user");
    assert!(built.messages[3]
      .content
      .starts_with("(Membalas #1 oleh Owner: \""));
    assert!(built.messages[3]
      .content
      .contains("[Aira | #3]: Angka unik saya 719, pastikan busy_timeout = 5000."));

    // Owner replying to Aira -> references #3 by Aira
    assert!(built.messages[4]
      .content
      .contains("(Membalas #3 oleh Aira: \"Angka unik saya 719, pastikan busy_timeout = 5000.\")"));
    assert!(built.messages[4]
      .content
      .contains("[Owner | #4]: Bagaimana tanggapanmu Dara?"));
  }

  #[test]
  fn transcript_builder_includes_shared_memory_and_active_tasks() {
    let db = ChatDb::open_in_memory().unwrap();
    db.add_shared_memory("room-m", "decision", None, "Pakai SQLite WAL saja", "Owner")
      .unwrap();
    db.upsert_workspace_task(
      "room-m",
      None,
      "Implementasi ChatDb",
      "Schema messages dan seq",
      "in_progress",
      None,
      "OneDay",
    )
    .unwrap();
    db.upsert_workspace_task(
      "room-m",
      None,
      "Tugas sudah beres",
      "Harus disembunyikan",
      "done",
      None,
      "Dara",
    )
    .unwrap();
    insert_final(&db, "room-m", "human", "owner", "Owner", "Cek progres", None);

    let built = BuiltTranscript::build_from_db(
      &db,
      "room-m",
      &TranscriptTargetInfo {
        sender_id: "muse:yuna".into(),
        name: "Yuna".into(),
        role_hint: None,
        peer_names: vec![],
        shared_context: String::new(),
        ..Default::default()
      },
    )
    .unwrap();

    assert!(built.system_prompt.contains("[Memori Bersama Grup]"));
    assert!(built.system_prompt.contains("Pakai SQLite WAL saja"));
    assert!(built.system_prompt.contains("[Tugas Workspace Aktif]"));
    assert!(built.system_prompt.contains("Implementasi ChatDb"));
    assert!(!built.system_prompt.contains("Tugas sudah beres"));
  }

  #[test]
  fn transcript_builder_at02_identical_transcript_allows_ai4_to_see_all_three_secret_numbers() {
    let db = ChatDb::open_in_memory().unwrap();
    insert_final(
      &db,
      "room-at02",
      "human",
      "owner",
      "Owner",
      "@AI1 @AI2 @AI3 masing-masing sebutkan 1 angka rahasia unik",
      None,
    );
    insert_final(&db, "room-at02", "ai", "api:ai1", "Dara", "Angka saya 314", None);
    insert_final(&db, "room-at02", "ai", "api:ai2", "Aira", "Angka saya 772", None);
    insert_final(&db, "room-at02", "ai", "api:ai3", "Yuna", "Angka saya 905", None);
    insert_final(
      &db,
      "room-at02",
      "human",
      "owner",
      "Owner",
      "@Oneday sebutkan ketiga angka tadi",
      None,
    );

    let built = BuiltTranscript::build_from_db(
      &db,
      "room-at02",
      &TranscriptTargetInfo {
        sender_id: "muse:ai4".into(),
        name: "Oneday".into(),
        role_hint: None,
        peer_names: vec!["Dara".into(), "Aira".into(), "Yuna".into()],
        shared_context: String::new(),
        ..Default::default()
      },
    )
    .unwrap();

    let joined_openai: String = built
      .messages
      .iter()
      .map(|m| m.content.as_str())
      .collect::<Vec<_>>()
      .join("\n");
    assert!(joined_openai.contains("[Dara | #2]: Angka saya 314"));
    assert!(joined_openai.contains("[Aira | #3]: Angka saya 772"));
    assert!(joined_openai.contains("[Yuna | #4]: Angka saya 905"));

    let single_turn = built.render_single_turn_prompt("Oneday");
    assert!(single_turn.contains("[Dara | #2]: Angka saya 314"));
    assert!(single_turn.contains("[Aira | #3]: Angka saya 772"));
    assert!(single_turn.contains("[Yuna | #4]: Angka saya 905"));
    assert!(single_turn.contains("[Owner | #5]: @Oneday sebutkan ketiga angka tadi"));
  }

  #[test]
  fn transcript_builder_handles_vision_vs_text_only_and_extracted_doc() {
    let tmp = std::env::temp_dir().join(format!("nexus-tb-vis-{}", uuid::Uuid::new_v4()));
    let img = crate::attachments::save_attachment_bytes(&tmp, "foto.png", "image/png", b"\x89PNG\r\n\x1a\n").unwrap();
    let doc = crate::attachments::save_attachment_bytes(&tmp, "doc.txt", "text/plain", b"Baris dokumen penting").unwrap();

    let db = ChatDb::open_in_memory().unwrap();
    db.insert_attachment(&img).unwrap();
    db.insert_attachment(&doc).unwrap();
    let (h, _) = db
      .insert_message(NewMessageParams {
        room_id: "r-vis".into(),
        turn_id: "t1".into(),
        client_dedupe_key: None,
        sender_type: "human".into(),
        sender_id: "owner".into(),
        sender_name: "Owner".into(),
        msg_type: "text".into(),
        content_text: "Cek gambar dan dokumen ini".into(),
        reply_to_id: None,
        mentions: vec![],
        status: "final".into(),
        error_detail: None,
      })
      .unwrap();
    db.link_attachments_to_message(&[img.id.clone(), doc.id.clone()], &h.id)
      .unwrap();

    let text_only = BuiltTranscript::build_from_db(
      &db,
      "r-vis",
      &TranscriptTargetInfo {
        sender_id: "api:text".into(),
        name: "TextBot".into(),
        supports_vision: false,
        app_data_dir: Some(tmp.clone()),
        ..Default::default()
      },
    )
    .unwrap();
    assert!(text_only.messages[1].image_data_urls.is_empty());
    assert!(text_only.messages[1].content.contains("Baris dokumen penting"));
    assert!(text_only.messages[1].content.contains("hanya memproses teks"));

    let vision = BuiltTranscript::build_from_db(
      &db,
      "r-vis",
      &TranscriptTargetInfo {
        sender_id: "api:vis".into(),
        name: "VisionBot".into(),
        supports_vision: true,
        app_data_dir: Some(tmp.clone()),
        ..Default::default()
      },
    )
    .unwrap();
    assert_eq!(vision.messages[1].image_data_urls.len(), 1);
    assert!(vision.messages[1].to_api_value()["content"].is_array());

    let _ = std::fs::remove_dir_all(&tmp);
  }
}
