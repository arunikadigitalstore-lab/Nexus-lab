use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MentionCandidate {
  pub id: String,
  pub handle: String,
  pub display_name: String,
  #[serde(default)]
  pub aliases: Vec<String>,
}

impl MentionCandidate {
  pub fn from_member(id: &str, display_name: &str, provider_tag: Option<&str>) -> Self {
    let clean_name = display_name.trim().to_string();
    let handle: String = clean_name
      .chars()
      .map(|c| {
        if c.is_alphanumeric() {
          c.to_ascii_lowercase()
        } else {
          '_'
        }
      })
      .collect::<String>()
      .split('_')
      .filter(|s| !s.is_empty())
      .collect::<Vec<_>>()
      .join("_");

    let mut aliases = Vec::new();
    let no_spaces: String = clean_name.chars().filter(|c| !c.is_whitespace()).collect();
    if !no_spaces.is_empty() && no_spaces != clean_name {
      aliases.push(no_spaces);
    }
    // Support dotted acronyms like "Y.U.N.A." -> "Yuna" or "YUNA"
    let alnum_only: String = clean_name.chars().filter(|c| c.is_alphanumeric()).collect();
    if !alnum_only.is_empty() && alnum_only != clean_name {
      aliases.push(alnum_only);
    }
    if let Some(tag) = provider_tag.map(str::trim).filter(|s| !s.is_empty()) {
      aliases.push(format!("{clean_name}({tag})"));
      aliases.push(format!("{tag}:{clean_name}"));
    }

    Self {
      id: id.to_string(),
      handle: if handle.is_empty() {
        id.to_string()
      } else {
        handle
      },
      display_name: clean_name,
      aliases,
    }
  }

  pub fn all_tokens(&self) -> Vec<String> {
    let mut tokens = Vec::new();
    for raw in std::iter::once(self.display_name.as_str())
      .chain(std::iter::once(self.handle.as_str()))
      .chain(std::iter::once(self.id.as_str()))
      .chain(self.aliases.iter().map(String::as_str))
    {
      let trimmed = raw.trim();
      if trimmed.is_empty() {
        continue;
      }
      if !tokens.iter().any(|t: &String| t.eq_ignore_ascii_case(trimmed)) {
        tokens.push(trimmed.to_string());
      }
    }
    tokens
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MentionParseResult {
  pub mention_all: bool,
  pub mentioned_ids: Vec<String>,
}

fn is_valid_at_prefix(before: &str) -> bool {
  let Some(prev) = before.chars().next_back() else {
    return true;
  };
  prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | '"' | '\'' | '/' | ',' | ':')
}

fn is_token_boundary(after: &str, token: &str) -> bool {
  let Some(next) = after.chars().next() else {
    return true;
  };
  let last_is_word = token
    .chars()
    .next_back()
    .is_some_and(|c| c.is_alphanumeric() || c == '_');
  if !last_is_word {
    return true;
  }
  if next.is_alphanumeric() || next == '_' || next == '-' {
    return false;
  }
  // Ignore trailing email domains such as tes@contoh.com
  if next == '.' && after.chars().nth(1).is_some_and(|c| c.is_alphanumeric()) {
    return false;
  }
  true
}

fn strip_prefix_ignore_case<'a>(haystack: &'a str, needle: &str) -> Option<(usize, &'a str)> {
  let needle_chars = needle.chars().count();
  let mut end_byte = 0usize;
  let mut hay_iter = haystack.char_indices();
  for n_ch in needle.chars() {
    let (_, h_ch) = hay_iter.next()?;
    if !h_ch
      .to_lowercase()
      .eq(n_ch.to_lowercase())
    {
      return None;
    }
    end_byte += h_ch.len_utf8();
  }
  let _ = needle_chars;
  Some((end_byte, &haystack[end_byte..]))
}

pub fn parse_mentions(
  content: &str,
  candidates: &[MentionCandidate],
  exclude_sender_id: Option<&str>,
) -> MentionParseResult {
  let mut token_pairs: Vec<(&str, String)> = Vec::new();
  for cand in candidates {
    for tok in cand.all_tokens() {
      token_pairs.push((cand.id.as_str(), tok));
    }
  }
  // Longest-Match-First so "@Yoon Jung" wins before "@Yoon"
  token_pairs.sort_by(|a, b| {
    b.1
      .chars()
      .count()
      .cmp(&a.1.chars().count())
      .then_with(|| a.1.cmp(&b.1))
  });

  let mut mention_all = false;
  let mut mentioned_ids: Vec<String> = Vec::new();

  for (idx, ch) in content.char_indices() {
    if ch != '@' {
      continue;
    }
    if !is_valid_at_prefix(&content[..idx]) {
      continue;
    }
    let after = &content[idx + 1..];

    let mut matched_all = false;
    for kw in ["all", "semua", "全体成员", "所有人", "全体"] {
      if let Some((_, rem)) = strip_prefix_ignore_case(after, kw) {
        if is_token_boundary(rem, kw) {
          mention_all = true;
          matched_all = true;
          break;
        }
      }
    }
    if matched_all {
      continue;
    }

    for (cand_id, tok) in &token_pairs {
      if let Some((_, rem)) = strip_prefix_ignore_case(after, tok) {
        if is_token_boundary(rem, tok) {
          if exclude_sender_id == Some(*cand_id) {
            break;
          }
          if !mentioned_ids.iter().any(|id| id == cand_id) {
            mentioned_ids.push((*cand_id).to_string());
          }
          break;
        }
      }
    }
  }

  if mention_all {
    let all_ids = candidates
      .iter()
      .filter(|c| exclude_sender_id != Some(c.id.as_str()))
      .map(|c| c.id.clone())
      .collect();
    return MentionParseResult {
      mention_all: true,
      mentioned_ids: all_ids,
    };
  }

  MentionParseResult {
    mention_all: false,
    mentioned_ids,
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomPolicy {
  #[default]
  OpenDiscussion,
  MentionOnly,
}

impl RoomPolicy {
  pub fn parse(raw: &str) -> Self {
    match raw.trim().to_ascii_lowercase().as_str() {
      "mention_only" | "mention" => Self::MentionOnly,
      _ => Self::OpenDiscussion,
    }
  }

  pub fn as_str(&self) -> &'static str {
    match self {
      Self::OpenDiscussion => "open",
      Self::MentionOnly => "mention_only",
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CascadeConfig {
  pub max_hops: u8,
  pub max_ai_messages: usize,
  pub max_per_ai_quota: usize,
}

impl CascadeConfig {
  pub fn for_room(debate_mode: bool) -> Self {
    Self {
      max_hops: 2,
      max_ai_messages: 6,
      max_per_ai_quota: if debate_mode { 2 } else { 1 },
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CascadeTurnItem {
  pub sender_id: String,
  pub hop: u8,
  pub reply_to_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeferredCascadeTarget {
  pub sender_id: String,
  pub name: String,
  pub reply_to_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CascadeStatusEvent {
  pub room_id: String,
  pub turn_id: String,
  pub active_name: Option<String>,
  pub queued_names: Vec<String>,
  pub limit_reason: Option<String>,
  pub deferred_targets: Vec<DeferredCascadeTarget>,
  pub policy_hint: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RoomCascadeState {
  pub config: CascadeConfig,
  pub candidates: Vec<MentionCandidate>,
  pub queue: VecDeque<CascadeTurnItem>,
  pub counts_per_ai: HashMap<String, usize>,
  pub total_ai_dispatched: usize,
  pub limit_reason: Option<String>,
  pub deferred_targets: Vec<DeferredCascadeTarget>,
  pub policy_hint: Option<String>,
}

impl RoomCascadeState {
  pub fn plan_human_turn(
    config: CascadeConfig,
    policy: RoomPolicy,
    candidates: Vec<MentionCandidate>,
    human_msg_id: &str,
    human_text: &str,
    replied_ai_sender_id: Option<&str>,
    explicit_ui_targets: Option<&[String]>,
  ) -> Self {
    let parsed = parse_mentions(human_text, &candidates, None);
    let mut initial_ids: Vec<String> = Vec::new();
    let mut policy_hint: Option<String> = None;

    if parsed.mention_all || !parsed.mentioned_ids.is_empty() {
      initial_ids = parsed.mentioned_ids;
    } else if let Some(ui_targets) = explicit_ui_targets.filter(|v| !v.is_empty()) {
      for id in ui_targets {
        if candidates.iter().any(|c| &c.id == id) && !initial_ids.contains(id) {
          initial_ids.push(id.clone());
        }
      }
    } else if let Some(replied_id) = replied_ai_sender_id {
      if candidates.iter().any(|c| c.id == replied_id) {
        initial_ids.push(replied_id.to_string());
      }
    }

    if initial_ids.is_empty() {
      match policy {
        RoomPolicy::OpenDiscussion => {
          initial_ids = candidates.iter().map(|c| c.id.clone()).collect();
        }
        RoomPolicy::MentionOnly => {
          policy_hint = Some("Ketik @Nama untuk memanggil AI".to_string());
        }
      }
    }

    let mut queue = VecDeque::new();
    let mut queued_set = HashSet::new();
    for id in initial_ids {
      if queued_set.insert(id.clone()) && queue.len() < config.max_ai_messages {
        queue.push_back(CascadeTurnItem {
          sender_id: id,
          hop: 1,
          reply_to_id: human_msg_id.to_string(),
        });
      }
    }

    Self {
      config,
      candidates,
      queue,
      counts_per_ai: HashMap::new(),
      total_ai_dispatched: 0,
      limit_reason: None,
      deferred_targets: Vec::new(),
      policy_hint,
    }
  }

  pub fn pop_next(&mut self) -> Option<CascadeTurnItem> {
    while let Some(item) = self.queue.pop_front() {
      if self.total_ai_dispatched >= self.config.max_ai_messages {
        self.limit_reason = Some(format!(
          "Batas global {} balasan AI per topik tercapai",
          self.config.max_ai_messages
        ));
        self.queue.clear();
        return None;
      }
      let used = self.counts_per_ai.get(&item.sender_id).copied().unwrap_or(0);
      if used >= self.config.max_per_ai_quota {
        continue;
      }
      self
        .counts_per_ai
        .insert(item.sender_id.clone(), used + 1);
      self.total_ai_dispatched += 1;
      return Some(item);
    }
    None
  }

  /// Processes a newly finalized AI message for @mentions to other AIs.
  pub fn process_ai_finalized(
    &mut self,
    sender_id: &str,
    msg_id: &str,
    hop: u8,
    final_text: &str,
  ) {
    let parsed = parse_mentions(final_text, &self.candidates, Some(sender_id));
    if parsed.mentioned_ids.is_empty() {
      return;
    }

    let next_hop = hop.saturating_add(1);
    if next_hop > self.config.max_hops {
      self.limit_reason = Some(format!(
        "Batas otomatis {} hop tercapai — perlu persetujuan Pemilik untuk melanjutkan",
        self.config.max_hops
      ));
      for target_id in parsed.mentioned_ids {
        let name = self
          .candidates
          .iter()
          .find(|c| c.id == target_id)
          .map(|c| c.display_name.clone())
          .unwrap_or_else(|| target_id.clone());
        if !self
          .deferred_targets
          .iter()
          .any(|d| d.sender_id == target_id)
        {
          self.deferred_targets.push(DeferredCascadeTarget {
            sender_id: target_id,
            name,
            reply_to_id: msg_id.to_string(),
          });
        }
      }
      return;
    }

    let mut queued_or_done: HashSet<String> =
      self.queue.iter().map(|q| q.sender_id.clone()).collect();
    for target_id in parsed.mentioned_ids {
      let used = self.counts_per_ai.get(&target_id).copied().unwrap_or(0);
      if used >= self.config.max_per_ai_quota {
        continue;
      }
      if self.total_ai_dispatched + self.queue.len() >= self.config.max_ai_messages {
        self.limit_reason = Some(format!(
          "Batas global {} balasan AI tercapai",
          self.config.max_ai_messages
        ));
        break;
      }
      if queued_or_done.insert(target_id.clone()) {
        self.queue.push_back(CascadeTurnItem {
          sender_id: target_id,
          hop: next_hop,
          reply_to_id: msg_id.to_string(),
        });
      }
    }
  }

  pub fn queued_names(&self) -> Vec<String> {
    self
      .queue
      .iter()
      .map(|item| {
        self
          .candidates
          .iter()
          .find(|c| c.id == item.sender_id)
          .map(|c| c.display_name.clone())
          .unwrap_or_else(|| item.sender_id.clone())
      })
      .collect()
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  fn team_candidates() -> Vec<MentionCandidate> {
    vec![
      MentionCandidate::from_member("ai1", "Dara", Some("Muse")),
      MentionCandidate::from_member("ai2", "Aira", Some("Muse")),
      MentionCandidate::from_member("ai3", "Y.U.N.A.", Some("API")),
      MentionCandidate::from_member("ai4", "Yoon Jung", Some("API")),
      MentionCandidate::from_member("ai5", "OneDay", Some("Muse")),
      MentionCandidate::from_member("ai6", "Yoon", Some("API")),
    ]
  }

  #[test]
  fn t01_mention_at_start_middle_and_end() {
    let c = team_candidates();
    assert_eq!(parse_mentions("@Dara halo", &c, None).mentioned_ids, vec!["ai1"]);
    assert_eq!(
      parse_mentions("halo, tolong cek ya @Aira!", &c, None).mentioned_ids,
      vec!["ai2"]
    );
    assert_eq!(
      parse_mentions("tolong cek @Aira dulu sekarang", &c, None).mentioned_ids,
      vec!["ai2"]
    );
  }

  #[test]
  fn t02_ignores_email_addresses() {
    let c = team_candidates();
    let res = parse_mentions(
      "email tes@contoh.com dan admin@Dara.com tidak usah dibalas, cukup @Aira saja.",
      &c,
      None,
    );
    assert!(!res.mention_all);
    assert_eq!(res.mentioned_ids, vec!["ai2"]);
  }

  #[test]
  fn t03_longest_match_first_yoon_jung_before_yoon() {
    let c = team_candidates();
    let res = parse_mentions("Tolong @Yoon Jung cek ulang lalu beri info ke @Yoon.", &c, None);
    assert_eq!(res.mentioned_ids, vec!["ai4", "ai6"]);
  }

  #[test]
  fn t04_case_insensitive_and_punctuation_stripping() {
    let c = team_candidates();
    let res = parse_mentions("(@oneday), bagaimana menurut @DARA? atau @AIRA:", &c, None);
    assert_eq!(res.mentioned_ids, vec!["ai5", "ai1", "ai2"]);
  }

  #[test]
  fn t05_handle_underscore_and_dotted_acronym_aliases() {
    let c = team_candidates();
    let res = parse_mentions("minta @yoon_jung dan @Yuna cek hasil", &c, None);
    assert_eq!(res.mentioned_ids, vec!["ai4", "ai3"]);
  }

  #[test]
  fn t06_mention_all_and_semua_excludes_sender() {
    let c = team_candidates();
    let human_all = parse_mentions("tolong @semua tanggapi ini", &c, None);
    assert!(human_all.mention_all);
    assert_eq!(human_all.mentioned_ids.len(), 6);

    let ai_all = parse_mentions("Bagaimana pendapat @all?", &c, Some("ai1"));
    assert!(ai_all.mention_all);
    assert!(!ai_all.mentioned_ids.contains(&"ai1".to_string()));
    assert_eq!(ai_all.mentioned_ids.len(), 5);
  }

  #[test]
  fn t07_blocks_self_mention_and_deduplicates() {
    let c = team_candidates();
    let res = parse_mentions("@Dara @Aira @Dara @Aira @Aira", &c, Some("ai1"));
    assert_eq!(res.mentioned_ids, vec!["ai2"]);
  }

  #[test]
  fn t08_preceding_opening_brackets_work() {
    let c = team_candidates();
    let res = parse_mentions("Diskusi [@Dara, @Aira] dan \"@OneDay\"", &c, None);
    assert_eq!(res.mentioned_ids, vec!["ai1", "ai2", "ai5"]);
  }

  #[test]
  fn t09_open_discussion_vs_mention_only_policy() {
    let c = team_candidates();
    let open = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::OpenDiscussion,
      c.clone(),
      "h1",
      "Bahas arsitektur hari ini",
      None,
      None,
    );
    assert_eq!(open.queue.len(), 6);
    assert!(open.policy_hint.is_none());

    let mention_only = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::MentionOnly,
      c,
      "h2",
      "Bahas arsitektur hari ini",
      None,
      None,
    );
    assert!(mention_only.queue.is_empty());
    assert_eq!(
      mention_only.policy_hint.as_deref(),
      Some("Ketik @Nama untuk memanggil AI")
    );
  }

  #[test]
  fn t10_reply_to_ai_auto_mentions_in_mention_only_mode() {
    let c = team_candidates();
    let st = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::MentionOnly,
      c,
      "h3",
      "Apakah kamu setuju dengan poin itu?",
      Some("ai2"),
      None,
    );
    assert_eq!(st.queue.len(), 1);
    assert_eq!(st.queue[0].sender_id, "ai2");
    assert_eq!(st.queue[0].hop, 1);
  }

  #[test]
  fn t11_ai_without_mention_triggers_nobody() {
    let c = team_candidates();
    let mut st = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::MentionOnly,
      c,
      "h1",
      "@Dara jelaskan singkat",
      None,
      None,
    );
    let first = st.pop_next().unwrap();
    st.process_ai_finalized(&first.sender_id, "m1", first.hop, "Ini penjelasannya tanpa tag.");
    assert!(st.pop_next().is_none());
    assert!(st.deferred_targets.is_empty());
  }

  #[test]
  fn t12_ai_to_ai_cascade_and_max_hops_2_loop_breaker() {
    let c = team_candidates();
    let mut st = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::MentionOnly,
      c,
      "h1",
      "@Dara tanyakan ke @Aira dan minta balik tag",
      None,
      None,
    );
    // Hop 1: Dara runs and tags @Aira (hop 2)
    let t1 = st.pop_next().unwrap();
    assert_eq!(t1.sender_id, "ai1");
    assert_eq!(t1.hop, 1);
    st.process_ai_finalized("ai1", "m1", t1.hop, "Halo @Aira silakan lanjut.");

    // AI2 (from initial human prompt) runs and tags @Yuna -> exceeds hop 2!
    let t2 = st.pop_next().unwrap();
    assert_eq!(t2.sender_id, "ai2");
    assert_eq!(t2.hop, 1);
    st.process_ai_finalized("ai2", "m2", t2.hop, "Sebentar cek ke @Yuna ya.");

    let t3 = st.pop_next().unwrap();
    assert_eq!(t3.sender_id, "ai3");
    assert_eq!(t3.hop, 2);
    st.process_ai_finalized("ai3", "m3", t3.hop, "Bagaimana @OneDay?");

    // Hop 3 MUST NOT auto-queue, must surface deferred_targets for manual approval
    assert!(st.pop_next().is_none());
    assert!(st.limit_reason.is_some());
    assert_eq!(st.deferred_targets.len(), 1);
    assert_eq!(st.deferred_targets[0].sender_id, "ai5");
  }

  #[test]
  fn t13_per_ai_quota_prevents_ping_pong_in_normal_vs_debate_mode() {
    let c = team_candidates();
    // Normal mode: max 1 reply per AI per cascade
    let mut normal = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::MentionOnly,
      c.clone(),
      "h1",
      "@Dara cek ini",
      None,
      None,
    );
    let t1 = normal.pop_next().unwrap();
    normal.process_ai_finalized("ai1", "m1", t1.hop, "Menurutmu @Aira?");
    let t2 = normal.pop_next().unwrap();
    assert_eq!(t2.sender_id, "ai2");
    // Aira tags back Dara while still inside hop 2? Wait: t2.hop == 2 -> hits max_hops anyway.
    // Even if hop limit wasn't hit (e.g. Dara tagged Aira AND OneDay), Dara already used quota=1:
    let mut pingpong = RoomCascadeState::plan_human_turn(
      CascadeConfig {
        max_hops: 4,
        max_ai_messages: 6,
        max_per_ai_quota: 1,
      },
      RoomPolicy::MentionOnly,
      c.clone(),
      "h1",
      "@Dara mulai",
      None,
      None,
    );
    let p1 = pingpong.pop_next().unwrap();
    pingpong.process_ai_finalized("ai1", "m1", p1.hop, "Coba @Aira");
    let p2 = pingpong.pop_next().unwrap();
    pingpong.process_ai_finalized("ai2", "m2", p2.hop, "Balik ke @Dara");
    assert!(pingpong.pop_next().is_none());

    // Debate mode allows 2 turns per AI per cascade
    let mut debate = RoomCascadeState::plan_human_turn(
      CascadeConfig {
        max_hops: 4,
        max_ai_messages: 6,
        max_per_ai_quota: 2,
      },
      RoomPolicy::MentionOnly,
      c,
      "h1",
      "@Dara mulai",
      None,
      None,
    );
    let d1 = debate.pop_next().unwrap();
    debate.process_ai_finalized("ai1", "m1", d1.hop, "Coba @Aira");
    let d2 = debate.pop_next().unwrap();
    debate.process_ai_finalized("ai2", "m2", d2.hop, "Balik ke @Dara");
    let d3 = debate.pop_next().unwrap();
    assert_eq!(d3.sender_id, "ai1");
  }

  #[test]
  fn t14_global_cap_limits_cascade_to_6_ai_messages() {
    let mut c = team_candidates();
    c.push(MentionCandidate::from_member("ai7", "Extra1", None));
    c.push(MentionCandidate::from_member("ai8", "Extra2", None));
    let mut st = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::OpenDiscussion,
      c,
      "h1",
      "@semua diskusikan",
      None,
      None,
    );
    assert_eq!(st.queue.len(), 6);
    let mut ran = 0usize;
    while let Some(item) = st.pop_next() {
      ran += 1;
      st.process_ai_finalized(&item.sender_id, "m", 1, "Coba tanya @Extra2");
    }
    assert_eq!(ran, 6);
  }

  #[test]
  fn t15_queue_fifo_preserves_mention_order_and_dedupes() {
    let c = team_candidates();
    let mut st = RoomCascadeState::plan_human_turn(
      CascadeConfig::for_room(false),
      RoomPolicy::MentionOnly,
      c,
      "h1",
      "Bandingkan pendapat @Yuna, @Dara, lalu @Yuna lagi.",
      None,
      None,
    );
    assert_eq!(st.pop_next().unwrap().sender_id, "ai3");
    assert_eq!(st.pop_next().unwrap().sender_id, "ai1");
    assert!(st.pop_next().is_none());
  }
}
