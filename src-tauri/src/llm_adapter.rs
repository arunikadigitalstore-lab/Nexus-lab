use crate::providers::ProviderId;
use crate::storage::ExternalAgentRecord;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderCapabilities {
  pub supports_vision: bool,
  pub supports_stream: bool,
  pub max_tokens: u32,
}

pub trait LlmProviderAdapter {
  fn capabilities(&self) -> ProviderCapabilities;
}

pub struct OpenAiCompatibleAdapter<'a> {
  pub agent: &'a ExternalAgentRecord,
}

impl<'a> LlmProviderAdapter for OpenAiCompatibleAdapter<'a> {
  fn capabilities(&self) -> ProviderCapabilities {
    let model_low = self.agent.model.trim().to_ascii_lowercase();
    let supports_vision = [
      "gpt-4o",
      "gpt-4.1",
      "gpt-4.5",
      "gpt-4-vision",
      "o1",
      "o3",
      "o4",
      "gemini",
      "claude-3",
      "claude-4",
      "claude-sonnet",
      "claude-opus",
      "claude-haiku",
      "qwen-vl",
      "qwen2-vl",
      "qwen2.5-vl",
      "qvq",
      "llava",
      "pixtral",
      "grok-2-vision",
      "grok-vision",
      "vision",
    ]
    .iter()
    .any(|kw| model_low.contains(kw));

    ProviderCapabilities {
      supports_vision,
      supports_stream: true,
      max_tokens: 4096,
    }
  }
}

pub struct WebProtocolAdapter<'a> {
  pub provider_id: &'a ProviderId,
}

impl<'a> LlmProviderAdapter for WebProtocolAdapter<'a> {
  fn capabilities(&self) -> ProviderCapabilities {
    ProviderCapabilities {
      supports_vision: self.provider_id.is_muse(),
      supports_stream: true,
      max_tokens: 8192,
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::storage::ExternalAgentKind;

  fn dummy_api(model: &str) -> ExternalAgentRecord {
    ExternalAgentRecord {
      id: "1".into(),
      kind: ExternalAgentKind::OpenaiApi,
      name: "Test".into(),
      base_url: "https://api.example.com/v1".into(),
      api_key: "sk-x".into(),
      model: model.into(),
      command: String::new(),
      args: vec![],
      workdir: None,
      created_at_ms: 0,
    }
  }

  #[test]
  fn detects_vision_and_text_only_models_accurately() {
    assert!(OpenAiCompatibleAdapter { agent: &dummy_api("gpt-4o-mini") }
      .capabilities()
      .supports_vision);
    assert!(OpenAiCompatibleAdapter { agent: &dummy_api("gemini-2.5-pro") }
      .capabilities()
      .supports_vision);
    assert!(!OpenAiCompatibleAdapter { agent: &dummy_api("deepseek-chat") }
      .capabilities()
      .supports_vision);
    assert!(WebProtocolAdapter {
      provider_id: &ProviderId::muse()
    }
    .capabilities()
    .supports_vision);
    assert!(!WebProtocolAdapter {
      provider_id: &ProviderId::cue()
    }
    .capabilities()
    .supports_vision);
  }
}
