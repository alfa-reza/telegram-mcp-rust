use std::borrow::Cow;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use schemars::JsonSchema;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Chat identifier accepting either a numeric Telegram ID (`123456789`, `-100123...`)
/// or a `@username` string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatId(pub String);

impl ChatId {
    pub fn as_json_value(&self) -> Value {
        if let Ok(id) = self.0.trim().parse::<i64>() {
            Value::Number(id.into())
        } else {
            Value::String(self.0.trim().to_string())
        }
    }

    pub fn as_str(&self) -> &str {
        self.0.trim()
    }
}

impl Serialize for ChatId {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.as_json_value() {
            Value::Number(n) => serializer.serialize_i64(n.as_i64().unwrap_or_default()),
            Value::String(s) => serializer.serialize_str(&s),
            _ => unreachable!(),
        }
    }
}

impl<'de> Deserialize<'de> for ChatId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ChatIdVisitor;
        impl Visitor<'_> for ChatIdVisitor {
            type Value = ChatId;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a Telegram integer chat ID or @username string")
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> Result<ChatId, E> {
                Ok(ChatId(v.to_string()))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<ChatId, E> {
                Ok(ChatId(v.to_string()))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<ChatId, E> {
                Ok(ChatId(v.to_string()))
            }
        }
        deserializer.deserialize_any(ChatIdVisitor)
    }
}

impl JsonSchema for ChatId {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("ChatId")
    }

    fn inline_schema() -> bool {
        true
    }

    fn json_schema(_gen: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({
            "type": ["string", "integer"]
        })
    }
}

/// Inline keyboard button for `send_message` and `edit_message`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct InlineButton {
    /// Label text displayed on the button.
    pub text: String,
    /// Callback data sent in a `callback_query` update when pressed (1-64 bytes).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub callback_data: Option<String>,
    /// HTTPS or `tg://` URL opened when pressed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

/// Response returned by `get_updates`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct UpdatesResult {
    /// Filtered Telegram `Update` objects allowed by `TELEGRAM_ALLOWED_USERS` (if configured).
    pub updates: Vec<Value>,
    /// Suggested `offset` to pass on the next `get_updates` call to acknowledge all received updates.
    pub next_offset: Option<i64>,
    /// Number of updates dropped because the sender was not in `TELEGRAM_ALLOWED_USERS`.
    pub filtered_count: usize,
}

/// Response returned by `download_file`.
#[derive(Debug, Clone, Serialize, JsonSchema)]
pub struct DownloadedFile {
    /// Absolute local path to the downloaded file.
    pub path: String,
    /// Telegram `file_id`.
    pub file_id: String,
    /// Unique identifier for this file across bots.
    pub file_unique_id: Option<String>,
    /// File size in bytes, if known.
    pub file_size: Option<u64>,
    /// Telegram-side relative file path.
    pub remote_path: String,
}

// --- Tool parameter structs ---

fn default_updates_limit() -> u8 {
    20
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetUpdatesParams {
    #[serde(default)]
    #[schemars(
        description = "Identifier of the first update to return (typically next_offset from the previous call to acknowledge processed updates)."
    )]
    pub offset: Option<i64>,
    #[serde(default = "default_updates_limit")]
    #[schemars(description = "Maximum number of updates to retrieve (1-100). Defaults to 20.")]
    pub limit: u8,
    #[serde(default)]
    #[schemars(description = "Long-polling timeout in seconds (0-50). Defaults to 0.")]
    pub timeout: u64,
    #[serde(default)]
    #[schemars(
        description = "Optional list of update types to receive (e.g. [\"message\", \"callback_query\"]). Pass [] for Telegram defaults."
    )]
    pub allowed_updates: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SendMessageParams {
    #[serde(default)]
    #[schemars(
        description = "Target chat ID (e.g. 123456789, -1001234567890) or @username. Optional if TELEGRAM_DEFAULT_CHAT_ID or a single TELEGRAM_ALLOWED_USERS ID is configured."
    )]
    pub chat_id: Option<ChatId>,
    #[serde(default)]
    #[schemars(
        description = "Text to send (1-4096 chars for text, or 0-1024 chars caption when sending files)."
    )]
    pub text: String,
    #[serde(default)]
    #[schemars(
        description = "Optional local file paths to attach (1 file sends photo/document; 2-10 files send an album)."
    )]
    pub file_path: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(description = "Optional formatting mode: \"MarkdownV2\", \"Markdown\", or \"HTML\".")]
    pub parse_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional message ID to reply to.")]
    pub reply_to_message_id: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Optional forum/private-chat topic thread ID.")]
    pub message_thread_id: Option<i64>,
    #[serde(default)]
    #[schemars(description = "Send silently without notification sound. Defaults to false.")]
    pub disable_notification: bool,
    #[serde(default)]
    #[schemars(description = "Optional inline keyboard rows attached below the message.")]
    pub inline_keyboard: Option<Vec<Vec<InlineButton>>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SendMessageDraftParams {
    #[serde(default)]
    #[schemars(
        description = "Target private chat numeric user ID. Optional if TELEGRAM_DEFAULT_CHAT_ID or a single TELEGRAM_ALLOWED_USERS ID is configured."
    )]
    pub chat_id: Option<ChatId>,
    #[schemars(
        description = "Non-zero draft ID. Reusing the same draft_id animates streaming updates in the user's private chat."
    )]
    pub draft_id: i64,
    #[serde(default)]
    #[schemars(description = "Partial text (0-4096 chars; empty string shows 'Thinking...').")]
    pub text: String,
    #[serde(default)]
    #[schemars(description = "Optional formatting mode: \"MarkdownV2\", \"Markdown\", or \"HTML\".")]
    pub parse_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional topic thread ID.")]
    pub message_thread_id: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct EditMessageParams {
    #[serde(default)]
    #[schemars(
        description = "Target chat ID or @username. Optional if TELEGRAM_DEFAULT_CHAT_ID or a single TELEGRAM_ALLOWED_USERS ID is configured."
    )]
    pub chat_id: Option<ChatId>,
    #[schemars(description = "Identifier of the bot message to edit.")]
    pub message_id: i64,
    #[schemars(description = "New text for the message (1-4096 chars).")]
    pub text: String,
    #[serde(default)]
    #[schemars(description = "Optional formatting mode: \"MarkdownV2\", \"Markdown\", or \"HTML\".")]
    pub parse_mode: Option<String>,
    #[serde(default)]
    #[schemars(description = "Optional updated inline keyboard rows.")]
    pub inline_keyboard: Option<Vec<Vec<InlineButton>>>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DeleteMessageParams {
    #[serde(default)]
    #[schemars(
        description = "Target chat ID or @username. Optional if TELEGRAM_DEFAULT_CHAT_ID or a single TELEGRAM_ALLOWED_USERS ID is configured."
    )]
    pub chat_id: Option<ChatId>,
    #[schemars(description = "IDs of the messages to delete (1 or more; automatically batched in groups of 100).")]
    pub message_ids: Vec<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct GetChatParams {
    #[serde(default)]
    #[schemars(
        description = "Target chat ID or @username. Optional if TELEGRAM_DEFAULT_CHAT_ID or a single TELEGRAM_ALLOWED_USERS ID is configured."
    )]
    pub chat_id: Option<ChatId>,
}

fn default_chat_action() -> String {
    "typing".to_string()
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SendChatActionParams {
    #[serde(default)]
    #[schemars(
        description = "Target chat ID or @username. Optional if TELEGRAM_DEFAULT_CHAT_ID or a single TELEGRAM_ALLOWED_USERS ID is configured."
    )]
    pub chat_id: Option<ChatId>,
    #[serde(default = "default_chat_action")]
    #[schemars(
        description = "Action type: typing, upload_photo, record_video, upload_video, record_voice, upload_voice, upload_document, choose_sticker, find_location, record_video_note, upload_video_note. Defaults to \"typing\"."
    )]
    pub action: String,
    #[serde(default)]
    #[schemars(description = "Optional topic thread ID.")]
    pub message_thread_id: Option<i64>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct DownloadFileParams {
    #[schemars(description = "Telegram `file_id` from an incoming message or update.")]
    pub file_id: String,
    #[serde(default)]
    #[schemars(
        description = "Optional directory path to save the file. Defaults to $XDG_STATE_HOME/telegram-mcp-rs/downloads."
    )]
    pub path: Option<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct AnswerCallbackQueryParams {
    #[schemars(description = "Unique identifier for the callback query from an incoming update.")]
    pub callback_query_id: String,
    #[serde(default)]
    #[schemars(description = "Optional notification text shown to the user (0-200 chars).")]
    pub text: Option<String>,
    #[serde(default)]
    #[schemars(description = "If true, show an alert dialog instead of a brief toast. Defaults to false.")]
    pub show_alert: bool,
}

/// Return `$XDG_STATE_HOME/telegram-mcp-rs` (with platform fallbacks).
pub fn state_dir() -> PathBuf {
    let base = std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(dirs::state_dir)
        .or_else(dirs::data_local_dir)
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("telegram-mcp-rs")
}

/// Generate a safe, unique local filename from a Telegram `file_path` (stripping traversal segments).
pub fn unique_download_name(remote_path: &str, file_id: &str) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let suffix = format!("{nanos:x}_{seq}");

    let base_name = Path::new(remote_path)
        .file_name()
        .and_then(|n| n.to_str())
        .filter(|n| !n.is_empty());

    if let Some(name) = base_name {
        let p = Path::new(name);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
        match p.extension().and_then(|e| e.to_str()) {
            Some(ext) if !ext.is_empty() => format!("{stem}_{suffix}.{ext}"),
            _ => format!("{stem}_{suffix}"),
        }
    } else {
        let safe_prefix: String = file_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .take(16)
            .collect();
        let prefix = if safe_prefix.is_empty() {
            "file"
        } else {
            &safe_prefix
        };
        format!("{prefix}_{suffix}")
    }
}
