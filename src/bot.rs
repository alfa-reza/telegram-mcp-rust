use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use reqwest::Client;
use reqwest::multipart::{Form, Part};
use serde_json::{Map, Value, json};

use crate::types::{ChatId, DownloadedFile, InlineButton, UpdatesResult, state_dir, unique_download_name};

const MAX_PHOTO_BYTES: u64 = 10 * 1024 * 1024;
const MAX_DOC_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Clone)]
pub struct TelegramBot {
    http: Client,
    token: String,
    api_base: String,
    allowed_users: Vec<i64>,
    default_chat_id: Option<ChatId>,
    downloads_dir: PathBuf,
}

impl TelegramBot {
    /// Build a `TelegramBot` from environment variables:
    /// - `TELEGRAM_BOT_TOKEN` (fallback `BOT_TOKEN`)
    /// - `TELEGRAM_ALLOWED_USERS` (optional comma-separated numeric user IDs)
    /// - `TELEGRAM_DEFAULT_CHAT_ID` (optional default target chat ID or @username)
    /// - `TELEGRAM_API_BASE` (optional, defaults to `https://api.telegram.org`)
    pub fn from_env() -> Result<Self> {
        let token = std::env::var("TELEGRAM_BOT_TOKEN")
            .or_else(|_| std::env::var("BOT_TOKEN"))
            .context("TELEGRAM_BOT_TOKEN environment variable is required")?;
        let token = token.trim().to_string();
        if token.is_empty() || !token.contains(':') {
            bail!("TELEGRAM_BOT_TOKEN must be a valid @BotFather token (<bot_id>:<secret>)");
        }

        let allowed_raw = std::env::var("TELEGRAM_ALLOWED_USERS").unwrap_or_default();
        let allowed_users = parse_allowed_users(&allowed_raw)?;

        let default_chat_id = std::env::var("TELEGRAM_DEFAULT_CHAT_ID")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .map(ChatId)
            .or_else(|| {
                if allowed_users.len() == 1 {
                    Some(ChatId(allowed_users[0].to_string()))
                } else {
                    None
                }
            });

        let api_base = std::env::var("TELEGRAM_API_BASE")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "https://api.telegram.org".to_string());

        let downloads_dir = state_dir().join("downloads");
        let http = Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .context("failed to build HTTP client")?;

        Ok(Self {
            http,
            token,
            api_base,
            allowed_users,
            default_chat_id,
            downloads_dir,
        })
    }

    pub fn allowed_users(&self) -> &[i64] {
        &self.allowed_users
    }

    pub fn default_chat_id(&self) -> Option<&ChatId> {
        self.default_chat_id.as_ref()
    }

    fn method_url(&self, method: &str) -> String {
        format!("{}/bot{}/{}", self.api_base, self.token, method)
    }

    fn file_url(&self, file_path: &str) -> String {
        format!(
            "{}/file/bot{}/{}",
            self.api_base,
            self.token,
            file_path.trim_start_matches('/')
        )
    }

    fn redact(&self, text: &str) -> String {
        text.replace(&self.token, "<REDACTED>")
    }

    fn resolve_chat_id(&self, chat_id: Option<&ChatId>) -> Result<ChatId> {
        if let Some(id) = chat_id
            && !id.as_str().is_empty()
        {
            return Ok(id.clone());
        }
        self.default_chat_id.clone().ok_or_else(|| {
            anyhow!("chat_id is required (or set TELEGRAM_DEFAULT_CHAT_ID / a single TELEGRAM_ALLOWED_USERS ID)")
        })
    }

    async fn call_json(&self, method: &str, body: Value, timeout: Option<Duration>) -> Result<Value> {
        let mut req = self.http.post(self.method_url(method)).json(&body);
        if let Some(t) = timeout {
            req = req.timeout(t);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| anyhow!("Telegram API {method} request failed: {}", e.without_url()))?;
        self.parse_api_response(method, resp).await
    }

    async fn call_multipart(&self, method: &str, form: Form) -> Result<Value> {
        let resp = self
            .http
            .post(self.method_url(method))
            .multipart(form)
            .send()
            .await
            .map_err(|e| anyhow!("Telegram API {method} upload failed: {}", e.without_url()))?;
        self.parse_api_response(method, resp).await
    }

    async fn parse_api_response(&self, method: &str, resp: reqwest::Response) -> Result<Value> {
        let status = resp.status();
        let payload: Value = resp
            .json()
            .await
            .map_err(|e| anyhow!("Failed to decode Telegram API {method} response ({status}): {}", e.without_url()))?;

        if payload.get("ok").and_then(Value::as_bool) == Some(true) {
            return Ok(payload.get("result").cloned().unwrap_or(Value::Null));
        }

        let code = payload.get("error_code").and_then(Value::as_i64).unwrap_or(status.as_u16() as i64);
        let desc = payload
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("unknown Telegram API error");
        bail!("Telegram API {method} error {code}: {}", self.redact(desc));
    }

    pub async fn get_me(&self) -> Result<Value> {
        self.call_json("getMe", json!({}), None).await
    }

    pub async fn get_updates(
        &self,
        offset: Option<i64>,
        limit: u8,
        timeout: u64,
        allowed_updates: Option<Vec<String>>,
    ) -> Result<UpdatesResult> {
        let limit = limit.clamp(1, 100);
        let timeout = timeout.min(50);

        let mut body = Map::new();
        if let Some(off) = offset {
            body.insert("offset".into(), json!(off));
        }
        body.insert("limit".into(), json!(limit));
        body.insert("timeout".into(), json!(timeout));
        if let Some(allowed) = allowed_updates {
            body.insert("allowed_updates".into(), json!(allowed));
        }

        let result = self
            .call_json(
                "getUpdates",
                Value::Object(body),
                Some(Duration::from_secs(timeout + 15)),
            )
            .await?;

        let raw_updates = result.as_array().cloned().unwrap_or_default();
        let next_offset = raw_updates
            .iter()
            .filter_map(|u| u.get("update_id").and_then(Value::as_i64))
            .max()
            .map(|id| id + 1);

        let mut filtered_count = 0usize;
        let updates = if self.allowed_users.is_empty() {
            raw_updates
        } else {
            raw_updates
                .into_iter()
                .filter(|u| {
                    let allowed = is_update_allowed(u, &self.allowed_users);
                    if !allowed {
                        filtered_count += 1;
                    }
                    allowed
                })
                .collect()
        };

        Ok(UpdatesResult {
            updates,
            next_offset,
            filtered_count,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_message(
        &self,
        chat_id: Option<&ChatId>,
        text: &str,
        file_path: Option<&[String]>,
        parse_mode: Option<&str>,
        reply_to_message_id: Option<i64>,
        message_thread_id: Option<i64>,
        disable_notification: bool,
        inline_keyboard: Option<&[Vec<InlineButton>]>,
    ) -> Result<Value> {
        let target = self.resolve_chat_id(chat_id)?;
        let files = file_path.unwrap_or(&[]);

        if files.is_empty() && text.trim().is_empty() {
            bail!("Either text or file_path must be non-empty");
        }
        if !files.is_empty() && text.chars().count() > 1024 {
            bail!("Media caption cannot exceed 1,024 characters (got {})", text.chars().count());
        }

        if files.is_empty() {
            let mut body = Map::new();
            body.insert("chat_id".into(), target.as_json_value());
            body.insert("text".into(), json!(text));
            if let Some(pm) = parse_mode.filter(|s| !s.is_empty()) {
                body.insert("parse_mode".into(), json!(pm));
            }
            if let Some(reply_id) = reply_to_message_id {
                body.insert(
                    "reply_parameters".into(),
                    json!({ "message_id": reply_id, "allow_sending_without_reply": true }),
                );
            }
            if let Some(thread_id) = message_thread_id {
                body.insert("message_thread_id".into(), json!(thread_id));
            }
            if disable_notification {
                body.insert("disable_notification".into(), json!(true));
            }
            if let Some(kb) = inline_keyboard {
                body.insert("reply_markup".into(), json!({ "inline_keyboard": kb }));
            }
            return self.call_json("sendMessage", Value::Object(body), None).await;
        }

        // Validate all local files before reading/uploading.
        let all_photos = files.iter().all(|p| is_photo_path(Path::new(p)));
        let max_bytes = if all_photos { MAX_PHOTO_BYTES } else { MAX_DOC_BYTES };
        let mut loaded: Vec<(String, Vec<u8>)> = Vec::with_capacity(files.len());
        for path_str in files {
            let path = Path::new(path_str);
            let meta = tokio::fs::metadata(path_str)
                .await
                .with_context(|| format!("File {path_str} does not exist or is not accessible"))?;
            if !meta.is_file() {
                bail!("File {path_str} does not exist or is not a file.");
            }
            if meta.len() > max_bytes {
                bail!(
                    "File {path_str} ({} bytes) exceeds Telegram Bot API upload limit ({} bytes)",
                    meta.len(),
                    max_bytes
                );
            }
            let filename = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| !n.is_empty())
                .unwrap_or("file")
                .to_string();
            let bytes = tokio::fs::read(path)
                .await
                .with_context(|| format!("Failed to read {path_str}"))?;
            loaded.push((filename, bytes));
        }

        // Send in chunks of 10 (sendMediaGroup requires 2-10 items; a 1-item tail uses sendPhoto/sendDocument).
        let mut results = Vec::new();
        let mut is_first_chunk = true;
        for chunk in loaded.chunks(10) {
            if chunk.len() == 1 {
                let (filename, bytes) = &chunk[0];
                let (method, field) = if is_photo_path(Path::new(filename)) {
                    ("sendPhoto", "photo")
                } else {
                    ("sendDocument", "document")
                };
                let mut form = Form::new()
                    .text("chat_id", target.as_str().to_string())
                    .part(field, Part::bytes(bytes.clone()).file_name(filename.clone()));
                if is_first_chunk {
                    if !text.is_empty() {
                        form = form.text("caption", text.to_string());
                        if let Some(pm) = parse_mode.filter(|s| !s.is_empty()) {
                            form = form.text("parse_mode", pm.to_string());
                        }
                    }
                    if let Some(reply_id) = reply_to_message_id {
                        form = form.text(
                            "reply_parameters",
                            json!({ "message_id": reply_id, "allow_sending_without_reply": true }).to_string(),
                        );
                    }
                    if let Some(kb) = inline_keyboard {
                        form = form.text(
                            "reply_markup",
                            json!({ "inline_keyboard": kb }).to_string(),
                        );
                    }
                }
                if let Some(thread_id) = message_thread_id {
                    form = form.text("message_thread_id", thread_id.to_string());
                }
                if disable_notification {
                    form = form.text("disable_notification", "true");
                }
                results.push(self.call_multipart(method, form).await?);
            } else {
                let media_type = if all_photos { "photo" } else { "document" };
                let mut form = Form::new().text("chat_id", target.as_str().to_string());
                let mut media_items = Vec::with_capacity(chunk.len());
                for (idx, (filename, bytes)) in chunk.iter().enumerate() {
                    let attach_key = format!("file_{idx}");
                    form = form.part(
                        attach_key.clone(),
                        Part::bytes(bytes.clone()).file_name(filename.clone()),
                    );
                    let mut item = Map::new();
                    item.insert("type".into(), json!(media_type));
                    item.insert("media".into(), json!(format!("attach://{attach_key}")));
                    if is_first_chunk && idx == 0 && !text.is_empty() {
                        item.insert("caption".into(), json!(text));
                        if let Some(pm) = parse_mode.filter(|s| !s.is_empty()) {
                            item.insert("parse_mode".into(), json!(pm));
                        }
                    }
                    media_items.push(Value::Object(item));
                }
                form = form.text("media", Value::Array(media_items).to_string());
                if is_first_chunk && let Some(reply_id) = reply_to_message_id {
                    form = form.text(
                        "reply_parameters",
                        json!({ "message_id": reply_id, "allow_sending_without_reply": true }).to_string(),
                    );
                }
                if let Some(thread_id) = message_thread_id {
                    form = form.text("message_thread_id", thread_id.to_string());
                }
                if disable_notification {
                    form = form.text("disable_notification", "true");
                }
                results.push(self.call_multipart("sendMediaGroup", form).await?);
            }
            is_first_chunk = false;
        }

        if results.len() == 1 {
            Ok(results.pop().unwrap_or(Value::Null))
        } else {
            Ok(Value::Array(results))
        }
    }

    pub async fn send_message_draft(
        &self,
        chat_id: Option<&ChatId>,
        draft_id: i64,
        text: &str,
        parse_mode: Option<&str>,
        message_thread_id: Option<i64>,
    ) -> Result<Value> {
        if draft_id == 0 {
            bail!("draft_id must be non-zero");
        }
        let target = self.resolve_chat_id(chat_id)?;
        let numeric_id = target
            .as_str()
            .parse::<i64>()
            .context("sendMessageDraft requires an integer private-chat user ID")?;

        let mut body = Map::new();
        body.insert("chat_id".into(), json!(numeric_id));
        body.insert("draft_id".into(), json!(draft_id));
        body.insert("text".into(), json!(text));
        if let Some(pm) = parse_mode.filter(|s| !s.is_empty()) {
            body.insert("parse_mode".into(), json!(pm));
        }
        if let Some(thread_id) = message_thread_id {
            body.insert("message_thread_id".into(), json!(thread_id));
        }
        self.call_json("sendMessageDraft", Value::Object(body), None).await
    }

    pub async fn edit_message(
        &self,
        chat_id: Option<&ChatId>,
        message_id: i64,
        text: &str,
        parse_mode: Option<&str>,
        inline_keyboard: Option<&[Vec<InlineButton>]>,
    ) -> Result<Value> {
        if text.trim().is_empty() {
            bail!("Message text cannot be empty");
        }
        let target = self.resolve_chat_id(chat_id)?;
        let mut body = Map::new();
        body.insert("chat_id".into(), target.as_json_value());
        body.insert("message_id".into(), json!(message_id));
        body.insert("text".into(), json!(text));
        if let Some(pm) = parse_mode.filter(|s| !s.is_empty()) {
            body.insert("parse_mode".into(), json!(pm));
        }
        if let Some(kb) = inline_keyboard {
            body.insert("reply_markup".into(), json!({ "inline_keyboard": kb }));
        }
        self.call_json("editMessageText", Value::Object(body), None).await
    }

    pub async fn delete_message(
        &self,
        chat_id: Option<&ChatId>,
        message_ids: &[i64],
    ) -> Result<()> {
        if message_ids.is_empty() {
            bail!("message_ids must contain at least 1 message ID");
        }
        let target = self.resolve_chat_id(chat_id)?;
        for chunk in message_ids.chunks(100) {
            self.call_json(
                "deleteMessages",
                json!({
                    "chat_id": target.as_json_value(),
                    "message_ids": chunk,
                }),
                None,
            )
            .await?;
        }
        Ok(())
    }

    pub async fn get_chat(&self, chat_id: Option<&ChatId>) -> Result<Value> {
        let target = self.resolve_chat_id(chat_id)?;
        self.call_json("getChat", json!({ "chat_id": target.as_json_value() }), None)
            .await
    }

    pub async fn send_chat_action(
        &self,
        chat_id: Option<&ChatId>,
        action: &str,
        message_thread_id: Option<i64>,
    ) -> Result<Value> {
        let target = self.resolve_chat_id(chat_id)?;
        let mut body = Map::new();
        body.insert("chat_id".into(), target.as_json_value());
        body.insert("action".into(), json!(action));
        if let Some(thread_id) = message_thread_id {
            body.insert("message_thread_id".into(), json!(thread_id));
        }
        self.call_json("sendChatAction", Value::Object(body), None).await
    }

    pub async fn download_file(&self, file_id: &str, path: Option<&str>) -> Result<DownloadedFile> {
        let file_info = self
            .call_json("getFile", json!({ "file_id": file_id }), None)
            .await?;

        let remote_path = file_info
            .get("file_path")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("Telegram getFile did not return a downloadable file_path"))?
            .to_string();
        let file_unique_id = file_info
            .get("file_unique_id")
            .and_then(Value::as_str)
            .map(str::to_string);
        let file_size = file_info.get("file_size").and_then(Value::as_u64);

        let resp = self
            .http
            .get(self.file_url(&remote_path))
            .send()
            .await
            .map_err(|e| anyhow!("Failed to download file from Telegram: {}", e.without_url()))?;
        if !resp.status().is_success() {
            bail!("Failed to download file from Telegram (HTTP {})", resp.status());
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| anyhow!("Failed to read file bytes: {}", e.without_url()))?;

        let dest_dir = match path {
            Some(p) if !p.trim().is_empty() => PathBuf::from(p),
            _ => self.downloads_dir.clone(),
        };
        tokio::fs::create_dir_all(&dest_dir)
            .await
            .with_context(|| format!("failed to create directory {}", dest_dir.display()))?;

        let filename = unique_download_name(&remote_path, file_id);
        let filepath = dest_dir.join(filename);
        tokio::fs::write(&filepath, &bytes)
            .await
            .with_context(|| format!("failed to write {}", filepath.display()))?;

        let abs_path = tokio::fs::canonicalize(&filepath)
            .await
            .unwrap_or(filepath)
            .to_string_lossy()
            .into_owned();

        Ok(DownloadedFile {
            path: abs_path,
            file_id: file_id.to_string(),
            file_unique_id,
            file_size: file_size.or(Some(bytes.len() as u64)),
            remote_path,
        })
    }

    pub async fn answer_callback_query(
        &self,
        callback_query_id: &str,
        text: Option<&str>,
        show_alert: bool,
    ) -> Result<Value> {
        let mut body = Map::new();
        body.insert("callback_query_id".into(), json!(callback_query_id));
        if let Some(t) = text {
            body.insert("text".into(), json!(t));
        }
        if show_alert {
            body.insert("show_alert".into(), json!(true));
        }
        self.call_json("answerCallbackQuery", Value::Object(body), None)
            .await
    }
}

pub fn parse_allowed_users(raw: &str) -> Result<Vec<i64>> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            s.parse::<i64>()
                .with_context(|| format!("Invalid numeric user ID in TELEGRAM_ALLOWED_USERS: '{s}'"))
        })
        .collect()
}

/// Filter incoming Bot API `Update` objects against `TELEGRAM_ALLOWED_USERS`.
pub fn is_update_allowed(update: &Value, allowed_users: &[i64]) -> bool {
    if allowed_users.is_empty() {
        return true;
    }

    let payload = [
        "message",
        "edited_message",
        "callback_query",
        "my_chat_member",
        "business_message",
        "edited_business_message",
        "inline_query",
        "channel_post",
        "edited_channel_post",
    ]
    .iter()
    .find_map(|key| update.get(*key));

    let Some(obj) = payload else {
        return false;
    };

    if let Some(user_id) = obj.get("from").and_then(|f| f.get("id")).and_then(Value::as_i64) {
        return allowed_users.contains(&user_id);
    }

    // Channel posts do not carry `from`; allow only if the channel ID itself is listed.
    if let Some(chat_id) = obj.get("chat").and_then(|c| c.get("id")).and_then(Value::as_i64) {
        return allowed_users.contains(&chat_id);
    }

    false
}

fn is_photo_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "jpg" | "jpeg" | "png"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_allowed_users_handles_empty_and_list() {
        assert_eq!(parse_allowed_users("").unwrap(), Vec::<i64>::new());
        assert_eq!(
            parse_allowed_users(" 12345678901 , -100123 ").unwrap(),
            vec![12345678901, -100123]
        );
        assert!(parse_allowed_users("@username").is_err());
    }

    #[test]
    fn update_allowlist_filters_senders() {
        let allowed = vec![12345678901_i64];
        let ok_msg = json!({
            "update_id": 1,
            "message": { "from": { "id": 12345678901_i64 }, "chat": { "id": 12345678901_i64 }, "text": "hi" }
        });
        let bad_msg = json!({
            "update_id": 2,
            "message": { "from": { "id": 999999 }, "chat": { "id": 999999 }, "text": "spam" }
        });
        let ok_cb = json!({
            "update_id": 3,
            "callback_query": { "id": "abc", "from": { "id": 12345678901_i64 } }
        });
        assert!(is_update_allowed(&ok_msg, &allowed));
        assert!(!is_update_allowed(&bad_msg, &allowed));
        assert!(is_update_allowed(&ok_cb, &allowed));
        assert!(is_update_allowed(&bad_msg, &[]));
    }

    #[test]
    fn chat_id_json_representation() {
        assert_eq!(ChatId("12345678901".into()).as_json_value(), json!(12345678901_i64));
        assert_eq!(
            ChatId("-1001234567890".into()).as_json_value(),
            json!(-1001234567890_i64)
        );
        assert_eq!(ChatId("@mychannel".into()).as_json_value(), json!("@mychannel"));
    }
}
