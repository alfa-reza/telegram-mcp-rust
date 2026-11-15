# telegram-mcp-rs

[![Built in Rust](https://img.shields.io/badge/Built%20in-Rust-orange?logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-Apache--2.0-blue)](LICENSE)

MCP server for the [Telegram Bot API](https://core.telegram.org/bots/api) built with [`rmcp`](https://github.com/modelcontextprotocol/rust-sdk) over HTTPS.

## Install

**Linux / macOS:**

```bash
curl -fsSL https://raw.githubusercontent.com/alfa-reza/telegram-mcp-rust/main/install.sh | sh
```

**Windows (PowerShell):**

```powershell
irm https://raw.githubusercontent.com/alfa-reza/telegram-mcp-rust/main/install.ps1 | iex
```

## Quick Start

1. Create a bot via [@BotFather](https://t.me/BotFather) (`/newbot`) and send `/start` to your bot in Telegram.
   *(Optional for groups: disable Group Privacy in `/mybots` or make the bot a group admin.)*
2. Get your numeric Telegram user ID for `TELEGRAM_ALLOWED_USERS` by sending `/start` to [@userinfobot](https://t.me/userinfobot) (or [@getmyidbot](https://t.me/getmyidbot) / [@RawDataBot](https://t.me/RawDataBot)).
3. Verify your token:

```bash
TELEGRAM_BOT_TOKEN="123456:ABC..." TELEGRAM_ALLOWED_USERS="123456789" telegram-mcp-rs whoami
```

4. Add to your MCP client config:

```json
{
  "mcpServers": {
    "telegram": {
      "command": "telegram-mcp-rs",
      "args": ["start"],
      "env": {
        "TELEGRAM_BOT_TOKEN": "<your_botfather_token>",
        "TELEGRAM_ALLOWED_USERS": "<your_numeric_telegram_user_id>"
      }
    }
  }
}
```

## Environment Variables

| Variable | Required | Description |
| --- | --- | --- |
| `TELEGRAM_BOT_TOKEN` | Yes | Bot token from `@BotFather` (also checks `BOT_TOKEN`). |
| `TELEGRAM_ALLOWED_USERS` | Recommended | Comma-separated numeric user IDs allowed in `get_updates`. A single ID also acts as the default `chat_id`. |
| `TELEGRAM_DEFAULT_CHAT_ID` | No | Default `chat_id` (or `@username`) when `chat_id` is omitted. |
| `TELEGRAM_API_BASE` | No | Custom Bot API base URL (defaults to `https://api.telegram.org`). |

## Available Tools

Run `telegram-mcp-rs tools` to inspect full schemas:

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

## Build from Source

```bash
cargo build --release
```

The binary is at `target/release/telegram-mcp-rs`.
