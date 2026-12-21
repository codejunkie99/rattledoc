//! Native AI Agent Writer & Live MCP Studio Bridge for RattleDoc Studio.
//! - Supports external MCP agents (Claude Code, Cursor, Claude Desktop, Windsurf, Antigravity)
//!   via 1-click config copy + Live Studio Sync watcher (`~/.rattledoc/live-studio.rdoc`).
//! - Supports built-in AI document generation (BYOK Anthropic Claude, OpenAI, Google Gemini, or
//!   Local Ollama) on a background thread so the GPU Light Table stays 60fps and updates the
//!   instant the agent finishes writing.

use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread;

use rattledoc::json::{escape_json, parse_json};
use rune::Waker;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AgentProvider {
    Anthropic,
    OpenAI,
    Gemini,
    Ollama,
}

impl AgentProvider {
    pub fn label(self) -> &'static str {
        match self {
            AgentProvider::Anthropic => "Claude",
            AgentProvider::OpenAI => "OpenAI",
            AgentProvider::Gemini => "Gemini",
            AgentProvider::Ollama => "Ollama Local",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            AgentProvider::Anthropic => "claude-sonnet-4-20250514",
            AgentProvider::OpenAI => "gpt-4.1",
            AgentProvider::Gemini => "gemini-2.5-flash",
            AgentProvider::Ollama => "llama3.2",
        }
    }

    pub fn env_key_name(self) -> Option<&'static str> {
        match self {
            AgentProvider::Anthropic => Some("ANTHROPIC_API_KEY"),
            AgentProvider::OpenAI => Some("OPENAI_API_KEY"),
            AgentProvider::Gemini => Some("GEMINI_API_KEY"),
            AgentProvider::Ollama => None,
        }
    }
}

pub struct AgentResult {
    pub content: Result<String, String>,
    pub provider_label: &'static str,
}

pub type SharedAgentSlot = Arc<Mutex<Option<AgentResult>>>;

/// Path watched by RattleDoc Studio for live streaming from external MCP agents (`rattledoc mcp`).
pub fn live_studio_sync_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    Some(PathBuf::from(home).join(".rattledoc").join("live-studio.rdoc"))
}

pub fn claude_code_mcp_command() -> String {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("rattledoc")))
        .filter(|p| p.is_file())
        .and_then(|p| p.to_str().map(String::from))
        .unwrap_or_else(|| "rattledoc".to_string());
    format!("claude mcp add rattledoc -- \"{exe}\" mcp")
}

pub fn cursor_mcp_json() -> String {
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("rattledoc")))
        .filter(|p| p.is_file())
        .and_then(|p| p.to_str().map(String::from))
        .unwrap_or_else(|| "rattledoc".to_string());
    format!(
        r#"{{
  "mcpServers": {{
    "rattledoc": {{
      "command": "{exe}",
      "args": ["mcp"]
    }}
  }}
}}"#
    )
}

const SYSTEM_PROMPT: &str = "You are RattleDoc AI, an elite document architect. Output ONLY clean, ready-to-render RattleDoc/Markdown source (no surrounding prose or triple-backtick wrapper around the whole response). Start with YAML frontmatter (`---\\nmode: report\\npage: a4\\ntheme: slate\\ntitle: ...\\nfooter: ... · Page {page} of {pages}\\n---`). Use rich structure where helpful: `:::cover`, `:::toc`, `#`/`##` headings, `:::kpi`, `:::table`, `:::chart bar`, `:::callout info`, `$$...$$` LaTeX equations, syntax-highlighted fenced code blocks, `:::signature`, and `===` page breaks for multi-page spreads.";

fn strip_outer_fence(raw: &str) -> String {
    let t = raw.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let after_lang = match rest.find('\n') {
            Some(idx) => &rest[idx + 1..],
            None => rest,
        };
        if let Some(body) = after_lang.strip_suffix("```") {
            return body.trim().to_string();
        }
    }
    t.to_string()
}

fn call_provider(
    provider: AgentProvider,
    model: &str,
    api_key: &str,
    user_prompt: &str,
    current_doc: &str,
) -> Result<String, String> {
    let resolved_key = if !api_key.trim().is_empty() {
        api_key.trim().to_string()
    } else if let Some(env_name) = provider.env_key_name() {
        std::env::var(env_name).unwrap_or_default()
    } else {
        String::new()
    };

    if provider != AgentProvider::Ollama && resolved_key.is_empty() {
        let env_hint = provider.env_key_name().unwrap_or("API_KEY");
        return Err(format!(
            "Add your {} API key in MCP & Agents (or set {}) — or switch to Ollama Local.",
            provider.label(),
            env_hint
        ));
    }

    let combined_user = if current_doc.trim().is_empty() {
        user_prompt.to_string()
    } else {
        let snippet: String = current_doc.chars().take(1800).collect();
        format!("User request: {user_prompt}\n\nCurrent document context (you may revise or replace as requested):\n{snippet}")
    };

    let (url, headers, body) = match provider {
        AgentProvider::Anthropic => {
            let body = format!(
                r#"{{"model":"{}","max_tokens":4096,"system":"{}","messages":[{{"role":"user","content":"{}"}}]}}"#,
                escape_json(model),
                escape_json(SYSTEM_PROMPT),
                escape_json(&combined_user),
            );
            (
                "https://api.anthropic.com/v1/messages".to_string(),
                vec![
                    format!("x-api-key: {resolved_key}"),
                    "anthropic-version: 2023-06-01".to_string(),
                    "content-type: application/json".to_string(),
                ],
                body,
            )
        }
        AgentProvider::OpenAI => {
            let body = format!(
                r#"{{"model":"{}","messages":[{{"role":"system","content":"{}"}},{{"role":"user","content":"{}"}}]}}"#,
                escape_json(model),
                escape_json(SYSTEM_PROMPT),
                escape_json(&combined_user),
            );
            (
                "https://api.openai.com/v1/chat/completions".to_string(),
                vec![
                    format!("Authorization: Bearer {resolved_key}"),
                    "Content-Type: application/json".to_string(),
                ],
                body,
            )
        }
        AgentProvider::Gemini => {
            let body = format!(
                r#"{{"system_instruction":{{"parts":[{{"text":"{}"}}]}},"contents":[{{"parts":[{{"text":"{}"}}]}}]}}"#,
                escape_json(SYSTEM_PROMPT),
                escape_json(&combined_user),
            );
            (
                format!(
                    "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
                    model, resolved_key
                ),
                vec!["Content-Type: application/json".to_string()],
                body,
            )
        }
        AgentProvider::Ollama => {
            let body = format!(
                r#"{{"model":"{}","stream":false,"messages":[{{"role":"system","content":"{}"}},{{"role":"user","content":"{}"}}]}}"#,
                escape_json(model),
                escape_json(SYSTEM_PROMPT),
                escape_json(&combined_user),
            );
            (
                "http://127.0.0.1:11434/api/chat".to_string(),
                vec!["Content-Type: application/json".to_string()],
                body,
            )
        }
    };

    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "--max-time", "60", "-X", "POST"]);
    for h in &headers {
        cmd.args(["-H", h]);
    }
    cmd.args(["-d", &body, &url]);

    let out = cmd
        .output()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Agent HTTP error: {}", stderr.trim()));
    }

    let raw = String::from_utf8_lossy(&out.stdout);
    let parsed = parse_json(&raw).map_err(|e| format!("Invalid JSON response: {e}"))?;

    if let Some(err) = parsed.get("error") {
        let msg = err
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Provider returned an API error");
        return Err(msg.to_string());
    }

    let extracted = match provider {
        AgentProvider::Anthropic => parsed
            .get("content")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("text"))
            .and_then(|v| v.as_str()),
        AgentProvider::OpenAI => parsed
            .get("choices")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("message"))
            .and_then(|m| m.get("content"))
            .and_then(|v| v.as_str()),
        AgentProvider::Gemini => parsed
            .get("candidates")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
            .and_then(|c| c.get("content"))
            .and_then(|ct| ct.get("parts"))
            .and_then(|p| p.as_array())
            .and_then(|pa| pa.first())
            .and_then(|pt| pt.get("text"))
            .and_then(|v| v.as_str()),
        AgentProvider::Ollama => parsed
            .get("message")
            .and_then(|m| m.get("content"))
            .and_then(|v| v.as_str()),
    };

    match extracted {
        Some(text) if !text.trim().is_empty() => Ok(strip_outer_fence(text)),
        _ => Err("Agent returned an empty document".to_string()),
    }
}

/// Spawn an async AI agent generation task on a background OS thread and wake Rune on completion.
pub fn spawn_agent_write(
    provider: AgentProvider,
    model: String,
    api_key: String,
    prompt: String,
    current_doc: String,
    slot: SharedAgentSlot,
    waker: Option<Waker>,
) {
    thread::spawn(move || {
        let content = call_provider(provider, &model, &api_key, &prompt, &current_doc);
        if let Ok(mut guard) = slot.lock() {
            *guard = Some(AgentResult {
                content,
                provider_label: provider.label(),
            });
        }
        if let Some(w) = waker {
            w();
        }
    });
}
