# telegram-mcp-rs

Connect AI agents and LLMs to a **Telegram Bot** (`@BotFather`) via the [Model Context Protocol (MCP)](https://modelcontextprotocol.io/introduction).

Built in Rust using [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) and the official [Telegram Bot API](https://core.telegram.org/bots/api) over HTTPS (with OpenClaw / Hermes-style `TELEGRAM_BOT_TOKEN` + `TELEGRAM_ALLOWED_USERS` allowlisting).

License: [Apache-2.0](LICENSE)

## Setup

### 1. Create a Bot with @BotFather

1. Open [@BotFather](https://t.me/BotFather) in Telegram and run `/newbot`.
2. Copy the bot token (`<bot_id>:<secret>`).
3. Send `/start` to your new bot from your Telegram account (bots cannot initiate private chats until a user messages them first).
4. Optional for groups: disable Group Privacy in `@BotFather` (`/mybots` → Bot Settings → Group Privacy → Turn off) or promote the bot to group admin so it sees group messages.

### 2. Build

```bash
cargo build --release
```

The binary is at `target/release/telegram-mcp-rs`.

### 3. Verify Token

```bash
TELEGRAM_BOT_TOKEN="123456:ABC..." \
TELEGRAM_ALLOWED_USERS="123456789" \
./target/release/telegram-mcp-rs whoami
```

## MCP Client Configuration

```json
{
  "mcpServers": {
    "telegram": {
      "command": "/path/to/telegram-mcp-rs",
      "args": ["start"],
      "env": {
        "TELEGRAM_BOT_TOKEN": "<your_botfather_token>",
        "TELEGRAM_ALLOWED_USERS": "<your_numeric_telegram_user_id>"
      }
    }
  }
}
```

### Environment Variables

| Variable | Required | Description |
| --- | --- | --- |
| `TELEGRAM_BOT_TOKEN` | Yes | Bot token from `@BotFather` (also checks `BOT_TOKEN`). |
| `TELEGRAM_ALLOWED_USERS` | Recommended | Comma-separated numeric Telegram user IDs allowed in `get_updates`. If a single ID is set, it also acts as the default `chat_id`. |
| `TELEGRAM_DEFAULT_CHAT_ID` | No | Default `chat_id` (or `@username`) when `chat_id` is omitted in tool calls. |
| `TELEGRAM_API_BASE` | No | Custom Bot API server base URL (defaults to `https://api.telegram.org`). |

## Available Tools

Run `telegram-mcp-rs tools` to inspect all tools and schemas:

- `get_me` — Bot identity and capabilities (`getMe`)
- `get_updates` — Poll incoming messages and callback queries (`getUpdates`, filtered by `TELEGRAM_ALLOWED_USERS`)
- `send_message` — Send text, replies, inline keyboards, photos, documents, or media albums (`sendMessage`, `sendPhoto`, `sendDocument`, `sendMediaGroup`)
- `send_message_draft` — Stream partial ephemeral message previews in private chats (`sendMessageDraft`)
- `edit_message` — Edit a message sent by the bot (`editMessageText`)
- `delete_message` — Delete messages in batches of 100 (`deleteMessages`)
- `get_chat` — Fetch user, group, or channel metadata (`getChat`)
- `send_chat_action` — Show typing/upload status indicators (`sendChatAction`)
- `download_file` — Download media/documents by `file_id` (`getFile`) to `$XDG_STATE_HOME/telegram-mcp-rs/downloads`
- `answer_callback_query` — Acknowledge inline keyboard button presses (`answerCallbackQuery`)
