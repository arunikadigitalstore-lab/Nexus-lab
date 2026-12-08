use base64::Engine as _;
use flate2::read::ZlibDecoder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const MAX_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_EXTRACTED_TEXT_CHARS: usize = 16_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAttachmentRow {
  pub id: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub message_id: Option<String>,
  pub kind: String,
  pub file_name: String,
  pub mime_type: String,
  pub local_rel_path: String,
  pub size_bytes: i64,
  pub sha256: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub extracted_text: Option<String>,
}

fn sanitize_filename(raw: &str) -> String {
  let base = Path::new(raw.trim())
    .file_name()
    .and_then(|s| s.to_str())
    .unwrap_or("lampiran");
  let clean: String = base
    .chars()
    .map(|c| {
      if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
        c
      } else {
        '_'
      }
    })
    .take(120)
    .collect();
  if clean.trim().is_empty() {
    "lampiran.bin".to_string()
  } else {
    clean.trim().to_string()
  }
}

fn resolve_ext_and_kind(file_name: &str, mime_type: &str) -> (&'static str, &'static str) {
  let ext = Path::new(file_name)
    .extension()
    .and_then(|s| s.to_str())
    .unwrap_or("")
    .to_ascii_lowercase();
  let mime = mime_type.trim().to_ascii_lowercase();

  if mime.starts_with("image/png") || ext == "png" {
    return ("png", "image");
  }
  if mime.starts_with("image/webp") || ext == "webp" {
    return ("webp", "image");
  }
  if mime.starts_with("image/gif") || ext == "gif" {
    return ("gif", "image");
  }
  if mime.starts_with("image/") || matches!(ext.as_str(), "jpg" | "jpeg") {
    return ("jpg", "image");
  }
  if mime.starts_with("audio/webm") || ext == "webm" {
    return ("webm", "audio");
  }
  if mime.starts_with("audio/ogg") || ext == "ogg" {
    return ("ogg", "audio");
  }
  if mime.starts_with("audio/wav") || ext == "wav" {
    return ("wav", "audio");
  }
  if mime.starts_with("audio/") || matches!(ext.as_str(), "m4a" | "mp4" | "aac" | "mp3") {
    return ("m4a", "audio");
  }
  if mime == "application/pdf" || ext == "pdf" {
    return ("pdf", "document");
  }
  if ext == "md" || mime == "text/markdown" {
    return ("md", "document");
  }
  if ext == "csv" || mime == "text/csv" {
    return ("csv", "document");
  }
  if ext == "json" || mime == "application/json" {
    return ("json", "document");
  }
  if mime.starts_with("text/") || matches!(ext.as_str(), "txt" | "log" | "yaml" | "yml") {
    return ("txt", "document");
  }
  ("bin", "document")
}

fn decode_pdf_literal_string(bytes: &[u8], start_idx: usize) -> (String, usize) {
  let mut out = Vec::new();
  let mut depth = 1i32;
  let mut i = start_idx + 1;
  while i < bytes.len() && depth > 0 {
    let b = bytes[i];
    if b == b'\\' && i + 1 < bytes.len() {
      let next = bytes[i + 1];
      match next {
        b'n' => {
          out.push(b'\n');
          i += 2;
        }
        b'r' => {
          out.push(b'\r');
          i += 2;
        }
        b't' => {
          out.push(b'\t');
          i += 2;
        }
        b'b' | b'f' => {
          i += 2;
        }
        b'(' | b')' | b'\\' => {
          out.push(next);
          i += 2;
        }
        b'0'..=b'7' => {
          let mut val = (next - b'0') as u8;
          let mut step = 2usize;
          for k in 2..=3 {
            if i + k < bytes.len() && matches!(bytes[i + k], b'0'..=b'7') {
              val = val.wrapping_mul(8).wrapping_add(bytes[i + k] - b'0');
              step += 1;
            } else {
              break;
            }
          }
          out.push(val);
          i += step;
        }
        _ => {
          out.push(next);
          i += 2;
        }
      }
      continue;
    }
    if b == b'(' {
      depth += 1;
      out.push(b);
    } else if b == b')' {
      depth -= 1;
      if depth > 0 {
        out.push(b);
      }
    } else {
      out.push(b);
    }
    i += 1;
  }
  (String::from_utf8_lossy(&out).to_string(), i)
}

fn extract_text_from_pdf_stream(raw: &[u8]) -> String {
  let mut parts: Vec<String> = Vec::new();
  let mut current_line = String::new();
  let mut in_text_obj = false;
  let mut i = 0usize;

  while i < raw.len() {
    if raw[i..].starts_with(b"BT")
      && (i == 0 || raw[i - 1].is_ascii_whitespace())
      && raw.get(i + 2).is_none_or(|b| b.is_ascii_whitespace())
    {
      in_text_obj = true;
      i += 2;
      continue;
    }
    if raw[i..].starts_with(b"ET")
      && (i == 0 || raw[i - 1].is_ascii_whitespace())
      && raw.get(i + 2).is_none_or(|b| b.is_ascii_whitespace())
    {
      in_text_obj = false;
      if !current_line.trim().is_empty() {
        parts.push(current_line.trim().to_string());
        current_line.clear();
      }
      i += 2;
      continue;
    }
    if in_text_obj && raw[i] == b'(' {
      let (txt, next_i) = decode_pdf_literal_string(raw, i);
      let after = &raw[next_i..];
      let trimmed_after = after.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
      let op = after.get(trimmed_after..trimmed_after + 2).unwrap_or(b"");
      current_line.push_str(&txt);
      if op == b"Tj" || op.starts_with(b"'") || op.starts_with(b"\"") {
        current_line.push(' ');
      }
      i = next_i;
      continue;
    }
    if in_text_obj
      && raw[i] == b'['
      && raw[i..].windows(2).take(512).any(|w| w == b"TJ")
    {
      let mut j = i + 1;
      let mut arr_str = String::new();
      while j < raw.len() && raw[j] != b']' {
        if raw[j] == b'(' {
          let (s, nj) = decode_pdf_literal_string(raw, j);
          arr_str.push_str(&s);
          j = nj;
        } else {
          if raw[j] == b'-' && raw.get(j + 1).is_some_and(|b| b.is_ascii_digit()) {
            // Large negative kerning indicates a word space
            let digits: String = raw[j + 1..]
              .iter()
              .take_while(|b| b.is_ascii_digit())
              .map(|&b| b as char)
              .collect();
            if digits.parse::<i32>().unwrap_or(0) >= 150 {
              arr_str.push(' ');
            }
          }
          j += 1;
        }
      }
      if !arr_str.trim().is_empty() {
        current_line.push_str(arr_str.trim());
        current_line.push(' ');
      }
      i = (j + 1).min(raw.len());
      continue;
    }
    if in_text_obj
      && (raw[i..].starts_with(b"T*") || raw[i..].starts_with(b"Td") || raw[i..].starts_with(b"TD"))
      && !current_line.trim().is_empty()
    {
      parts.push(current_line.trim().to_string());
      current_line.clear();
    }
    i += 1;
  }

  if !current_line.trim().is_empty() {
    parts.push(current_line.trim().to_string());
  }
  parts.join("\n")
}

/// Pure-Rust best-effort PDF text extractor handling raw and FlateDecode content streams.
pub fn extract_text_from_pdf(bytes: &[u8]) -> Option<String> {
  let mut collected = Vec::new();
  let mut cursor = 0usize;

  while cursor < bytes.len() {
    let Some(stream_rel) = bytes[cursor..].windows(6).position(|w| w == b"stream") else {
      break;
    };
    let stream_kw = cursor + stream_rel;
    let dict_start = stream_kw.saturating_sub(512);
    let header_slice = &bytes[dict_start..stream_kw];
    let is_flate = header_slice.windows(11).any(|w| w == b"FlateDecode");

    let mut data_start = stream_kw + 6;
    if bytes.get(data_start) == Some(&b'\r') {
      data_start += 1;
    }
    if bytes.get(data_start) == Some(&b'\n') {
      data_start += 1;
    }
    let Some(end_rel) = bytes[data_start..]
      .windows(9)
      .position(|w| w == b"endstream")
    else {
      break;
    };
    let raw_stream = &bytes[data_start..data_start + end_rel];
    let decoded = if is_flate {
      let mut dec = ZlibDecoder::new(raw_stream);
      let mut out = Vec::new();
      if dec.read_to_end(&mut out).is_ok() {
        Some(out)
      } else {
        None
      }
    } else {
      Some(raw_stream.to_vec())
    };
    if let Some(stream_bytes) = decoded {
      let txt = extract_text_from_pdf_stream(&stream_bytes);
      if !txt.trim().is_empty() {
        collected.push(txt);
      }
    }
    cursor = data_start + end_rel + 9;
    if collected.iter().map(|s| s.chars().count()).sum::<usize>() >= MAX_EXTRACTED_TEXT_CHARS {
      break;
    }
  }

  if collected.is_empty() {
    let fallback = extract_text_from_pdf_stream(bytes);
    if !fallback.trim().is_empty() {
      collected.push(fallback);
    }
  }

  let merged = collected.join("\n\n").trim().to_string();
  if merged.is_empty() {
    None
  } else {
    Some(merged.chars().take(MAX_EXTRACTED_TEXT_CHARS).collect())
  }
}

pub fn save_attachment_bytes(
  app_data_dir: &Path,
  file_name: &str,
  mime_type: &str,
  raw_bytes: &[u8],
) -> Result<SavedAttachmentRow, String> {
  if raw_bytes.is_empty() {
    return Err("File lampiran kosong".to_string());
  }
  if raw_bytes.len() > MAX_ATTACHMENT_BYTES {
    return Err("Ukuran lampiran melebihi batas maksimal 10 MB".to_string());
  }

  let clean_name = sanitize_filename(file_name);
  let (ext, kind) = resolve_ext_and_kind(&clean_name, mime_type);
  let clean_mime = if mime_type.trim().is_empty() {
    match ext {
      "png" => "image/png",
      "webp" => "image/webp",
      "gif" => "image/gif",
      "jpg" => "image/jpeg",
      "pdf" => "application/pdf",
      "webm" => "audio/webm",
      "ogg" => "audio/ogg",
      "wav" => "audio/wav",
      "m4a" => "audio/mp4",
      "md" => "text/markdown",
      "txt" => "text/plain",
      _ => "application/octet-stream",
    }
    .to_string()
  } else {
    mime_type.trim().to_string()
  };

  let digest = Sha256::digest(raw_bytes);
  let sha256: String = digest.iter().map(|b| format!("{b:02x}")).collect();

  let dir = app_data_dir.join("attachments");
  fs::create_dir_all(&dir).map_err(|e| format!("Gagal membuat folder attachments: {e}"))?;

  let stored_name = format!("{sha256}.{ext}");
  let abs_path = dir.join(&stored_name);
  if !abs_path.exists() {
    let tmp_path = dir.join(format!("{stored_name}.tmp-{}", Uuid::new_v4().hyphenated()));
    fs::write(&tmp_path, raw_bytes).map_err(|e| format!("Gagal menulis lampiran ke disk: {e}"))?;
    fs::rename(&tmp_path, &abs_path).map_err(|e| {
      let _ = fs::remove_file(&tmp_path);
      format!("Gagal menyimpan lampiran permanen: {e}")
    })?;
  }

  let extracted_text = if ext == "pdf" {
    extract_text_from_pdf(raw_bytes)
  } else if kind == "document" && matches!(ext, "txt" | "md" | "csv" | "json") {
    let text = String::from_utf8_lossy(raw_bytes).trim().to_string();
    if text.is_empty() {
      None
    } else {
      Some(text.chars().take(MAX_EXTRACTED_TEXT_CHARS).collect())
    }
  } else {
    None
  };

  Ok(SavedAttachmentRow {
    id: Uuid::now_v7().hyphenated().to_string(),
    message_id: None,
    kind: kind.to_string(),
    file_name: clean_name,
    mime_type: clean_mime,
    local_rel_path: format!("attachments/{stored_name}"),
    size_bytes: raw_bytes.len() as i64,
    sha256,
    extracted_text,
  })
}

pub fn resolve_attachment_abs_path(
  app_data_dir: &Path,
  local_rel_path: &str,
) -> Result<PathBuf, String> {
  let clean_rel = local_rel_path.trim().replace('\\', "/");
  if !clean_rel.starts_with("attachments/")
    || clean_rel.contains("..")
    || clean_rel.contains('\0')
  {
    return Err("Path lampiran tidak valid".to_string());
  }
  let file_part = clean_rel.trim_start_matches("attachments/");
  if file_part.contains('/') || file_part.is_empty() {
    return Err("Path lampiran tidak valid".to_string());
  }
  Ok(app_data_dir.join("attachments").join(file_part))
}

pub fn read_attachment_bytes(app_data_dir: &Path, local_rel_path: &str) -> Result<Vec<u8>, String> {
  let path = resolve_attachment_abs_path(app_data_dir, local_rel_path)?;
  fs::read(&path).map_err(|e| format!("Gagal membaca file lampiran: {e}"))
}

pub fn read_attachment_as_data_url(
  app_data_dir: &Path,
  local_rel_path: &str,
  mime_type: &str,
) -> Result<String, String> {
  let bytes = read_attachment_bytes(app_data_dir, local_rel_path)?;
  let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
  Ok(format!("data:{};base64,{b64}", mime_type.trim()))
}

#[cfg(test)]
mod tests {
  use super::*;
  use flate2::write::ZlibEncoder;
  use flate2::Compression;
  use std::io::Write;

  #[test]
  fn saves_persists_inside_app_data_dir_and_extracts_txt() {
    let tmp = std::env::temp_dir().join(format!("nexus-att-test-{}", Uuid::new_v4()));
    let saved = save_attachment_bytes(
      &tmp,
      "catatan.txt",
      "text/plain",
      b"Kode rahasia halaman 1: NEXUS-8842",
    )
    .expect("save txt");
    assert_eq!(saved.kind, "document");
    assert!(saved.local_rel_path.starts_with("attachments/"));
    assert_eq!(
      saved.extracted_text.as_deref(),
      Some("Kode rahasia halaman 1: NEXUS-8842")
    );
    let data_url =
      read_attachment_as_data_url(&tmp, &saved.local_rel_path, &saved.mime_type).unwrap();
    assert!(data_url.starts_with("data:text/plain;base64,"));
    let _ = fs::remove_dir_all(&tmp);
  }

  #[test]
  fn rejects_oversized_attachment_over_10mb() {
    let tmp = std::env::temp_dir().join(format!("nexus-att-big-{}", Uuid::new_v4()));
    let big = vec![b'a'; MAX_ATTACHMENT_BYTES + 1];
    let err = save_attachment_bytes(&tmp, "huge.txt", "text/plain", &big).unwrap_err();
    assert!(err.contains("10 MB"));
    let _ = fs::remove_dir_all(&tmp);
  }

  #[test]
  fn extracts_text_from_flate_compressed_pdf_stream() {
    let content_stream = b"BT\n/F1 12 Tf\n72 720 Td\n(Judul Dokumen Halaman 1: Arsitektur Nexus) Tj\nET";
    let mut enc = ZlibEncoder::new(Vec::new(), Compression::default());
    enc.write_all(content_stream).unwrap();
    let compressed = enc.finish().unwrap();

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n1 0 obj\n<< /Length ");
    pdf.extend_from_slice(compressed.len().to_string().as_bytes());
    pdf.extend_from_slice(b" /Filter /FlateDecode >>\nstream\n");
    pdf.extend_from_slice(&compressed);
    pdf.extend_from_slice(b"\nendstream\nendobj\n%%EOF");

    let tmp = std::env::temp_dir().join(format!("nexus-att-pdf-{}", Uuid::new_v4()));
    let saved = save_attachment_bytes(&tmp, "spec.pdf", "application/pdf", &pdf).unwrap();
    assert_eq!(saved.kind, "document");
    assert!(saved
      .extracted_text
      .as_deref()
      .unwrap_or("")
      .contains("Arsitektur Nexus"));
    let _ = fs::remove_dir_all(&tmp);
  }
}
