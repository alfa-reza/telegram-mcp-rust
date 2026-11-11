use std::sync::Arc;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};

use crate::bot::TelegramBot;
use crate::types::{
    AnswerCallbackQueryParams, DeleteMessageParams, DownloadFileParams, DownloadedFile,
    EditMessageParams, GetChatParams, GetUpdatesParams, SendChatActionParams,
    SendMessageDraftParams, SendMessageParams, UpdatesResult,
};

#[derive(Clone)]
pub struct TelegramMcpServer {
    bot: Arc<TelegramBot>,
    #[allow(dead_code)]
    tool_router: ToolRouter<Self>,
}

#[tool_router]
impl TelegramMcpServer {
    pub fn new(bot: Arc<TelegramBot>) -> Self {
        Self {
            bot,
            tool_router: Self::tool_router(),
        }
    }

    pub fn list_tools() -> Vec<rmcp::model::Tool> {
        Self::tool_router().list_all()
    }

    #[tool(
        name = "get_me",
        description = "Get basic information about the connected Telegram bot (id, username, name, capabilities) via Bot API getMe."
    )]
    async fn get_me(&self) -> Result<String, String> {
        let me = self.bot.get_me().await.map_err(|e| format!("{e:#}"))?;
        serde_json::to_string_pretty(&me).map_err(|e| e.to_string())
    }

    #[tool(
        name = "get_updates",
        description = "Receive incoming messages, callback queries, and other updates for the bot via Bot API getUpdates. Pass next_offset from the previous response as `offset` to confirm handled updates. Filtered by TELEGRAM_ALLOWED_USERS when configured."
    )]
    async fn get_updates(
        &self,
        Parameters(p): Parameters<GetUpdatesParams>,
    ) -> Result<Json<UpdatesResult>, String> {
        let res = self
            .bot
            .get_updates(p.offset, p.limit, p.timeout, p.allowed_updates)
            .await
            .map_err(|e| format!("{e:#}"))?;
        Ok(Json(res))
    }

    #[tool(
        name = "send_message",
        description = "Send a text message or files (photos/documents/albums) from the bot to a Telegram chat_id or @username. Defaults to TELEGRAM_DEFAULT_CHAT_ID (or single TELEGRAM_ALLOWED_USERS ID) when chat_id is omitted. Supports optional MarkdownV2/HTML parse_mode, reply_to_message_id, and inline_keyboard."
    )]
    async fn send_message(
        &self,
        Parameters(p): Parameters<SendMessageParams>,
    ) -> Result<String, String> {
        let res = self
            .bot
            .send_message(
                p.chat_id.as_ref(),
                &p.text,
                p.file_path.as_deref(),
                p.parse_mode.as_deref(),
                p.reply_to_message_id,
                p.message_thread_id,
                p.disable_notification,
                p.inline_keyboard.as_deref(),
            )
            .await
            .map_err(|e| format!("{e:#}"))?;
        serde_json::to_string_pretty(&res).map_err(|e| e.to_string())
    }

    #[tool(
        name = "send_message_draft",
        description = "Stream an ephemeral partial message preview to a private chat while generating a response (Bot API sendMessageDraft). Reuse the same non-zero draft_id to animate updates; call send_message when finished to persist the final message."
    )]
    async fn send_message_draft(
        &self,
        Parameters(p): Parameters<SendMessageDraftParams>,
    ) -> Result<String, String> {
        self.bot
            .send_message_draft(
                p.chat_id.as_ref(),
                p.draft_id,
                &p.text,
                p.parse_mode.as_deref(),
                p.message_thread_id,
            )
            .await
            .map_err(|e| format!("{e:#}"))?;
        Ok("Draft updated".to_string())
    }

    #[tool(
        name = "edit_message",
        description = "Edit the text (and optional inline keyboard) of an existing message sent by the bot via Bot API editMessageText."
    )]
    async fn edit_message(
        &self,
        Parameters(p): Parameters<EditMessageParams>,
    ) -> Result<String, String> {
        let res = self
            .bot
            .edit_message(
                p.chat_id.as_ref(),
                p.message_id,
                &p.text,
                p.parse_mode.as_deref(),
                p.inline_keyboard.as_deref(),
            )
            .await
            .map_err(|e| format!("{e:#}"))?;
        serde_json::to_string_pretty(&res).map_err(|e| e.to_string())
    }

    #[tool(
        name = "delete_message",
        description = "Delete one or more messages in a chat via Bot API deleteMessages (subject to Telegram's 48h and permission rules)."
    )]
    async fn delete_message(
        &self,
        Parameters(p): Parameters<DeleteMessageParams>,
    ) -> Result<String, String> {
        self.bot
            .delete_message(p.chat_id.as_ref(), &p.message_ids)
            .await
            .map_err(|e| format!("{e:#}"))?;
        Ok(format!("Deleted {} message(s)", p.message_ids.len()))
    }

    #[tool(
        name = "get_chat",
        description = "Get up-to-date information about a user, group, supergroup, or channel via Bot API getChat."
    )]
    async fn get_chat(
        &self,
        Parameters(p): Parameters<GetChatParams>,
    ) -> Result<String, String> {
        let chat = self
            .bot
            .get_chat(p.chat_id.as_ref())
            .await
            .map_err(|e| format!("{e:#}"))?;
        serde_json::to_string_pretty(&chat).map_err(|e| e.to_string())
    }

    #[tool(
        name = "send_chat_action",
        description = "Tell the user that the bot is doing something (e.g. \"typing\", \"upload_photo\", \"upload_document\") via Bot API sendChatAction. Status lasts up to 5 seconds."
    )]
    async fn send_chat_action(
        &self,
        Parameters(p): Parameters<SendChatActionParams>,
    ) -> Result<String, String> {
        self.bot
            .send_chat_action(p.chat_id.as_ref(), &p.action, p.message_thread_id)
            .await
            .map_err(|e| format!("{e:#}"))?;
        Ok(format!("Sent chat action '{}'", p.action))
    }

    #[tool(
        name = "download_file",
        description = "Download a file (photo, document, voice, etc.) from Telegram by its `file_id` via Bot API getFile (up to 20 MB on standard Bot API)."
    )]
    async fn download_file(
        &self,
        Parameters(p): Parameters<DownloadFileParams>,
    ) -> Result<Json<DownloadedFile>, String> {
        let downloaded = self
            .bot
            .download_file(&p.file_id, p.path.as_deref())
            .await
            .map_err(|e| format!("{e:#}"))?;
        Ok(Json(downloaded))
    }

    #[tool(
        name = "answer_callback_query",
        description = "Send an answer to a callback query triggered by an inline keyboard button press via Bot API answerCallbackQuery."
    )]
    async fn answer_callback_query(
        &self,
        Parameters(p): Parameters<AnswerCallbackQueryParams>,
    ) -> Result<String, String> {
        self.bot
            .answer_callback_query(&p.callback_query_id, p.text.as_deref(), p.show_alert)
            .await
            .map_err(|e| format!("{e:#}"))?;
        Ok("Callback query answered".to_string())
    }
}

#[tool_handler]
impl ServerHandler for TelegramMcpServer {}
