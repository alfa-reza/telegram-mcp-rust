mod bot;
mod server;
mod types;

use std::io;
use std::sync::Arc;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use rmcp::ServiceExt;
use serde_json::{Map, Value};
use tracing_subscriber::EnvFilter;

use crate::bot::TelegramBot;
use crate::server::TelegramMcpServer;

#[derive(Parser)]
#[command(
    name = "telegram-mcp-rs",
    version,
    about = "MCP Server for Telegram Bot API",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Show the telegram-mcp-rs version.
    Version,
    /// Start the MCP stdio server (requires TELEGRAM_BOT_TOKEN).
    Start,
    /// Verify TELEGRAM_BOT_TOKEN against Telegram getMe and show bot configuration.
    Whoami,
    /// List all available MCP tools and their parameter schemas.
    Tools,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Log strictly to stderr so MCP stdio JSON-RPC on stdout is never corrupted.
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(io::stderr)
        .init();

    match cli.command {
        Commands::Version => println!("telegram-mcp-rs version {}", env!("CARGO_PKG_VERSION")),
        Commands::Start => cmd_start().await?,
        Commands::Whoami => cmd_whoami().await?,
        Commands::Tools => cmd_tools(),
    }

    Ok(())
}

async fn cmd_whoami() -> Result<()> {
    let bot = TelegramBot::from_env()?;
    let me = bot.get_me().await?;
    println!("Bot info:\n{}", serde_json::to_string_pretty(&me)?);
    println!("Allowed users: {:?}", bot.allowed_users());
    println!(
        "Default chat_id: {}",
        bot.default_chat_id()
            .map(|c| c.as_str())
            .unwrap_or("(none)")
    );
    Ok(())
}

async fn cmd_start() -> Result<()> {
    let bot = TelegramBot::from_env()?;
    let me = bot
        .get_me()
        .await
        .context("failed to verify TELEGRAM_BOT_TOKEN via getMe")?;
    let username = me
        .get("username")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    tracing::info!("Connected to Telegram Bot @{username}");

    let server = TelegramMcpServer::new(Arc::new(bot));
    let service = server
        .serve(rmcp::transport::stdio_pipes())
        .await
        .context("failed to start MCP stdio server")?;
    service.waiting().await?;
    Ok(())
}

fn format_schema_type(details: &Map<String, Value>) -> String {
    if let Some(t) = details.get("type") {
        match t {
            Value::String(s) => return s.clone(),
            Value::Array(arr) => {
                let parts: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
                if !parts.is_empty() {
                    return parts.join(" | ");
                }
            }
            _ => {}
        }
    }
    if let Some(Value::Array(any_of)) = details.get("anyOf") {
        let parts: Vec<String> = any_of
            .iter()
            .filter_map(|v| v.as_object().map(format_schema_type))
            .collect();
        if !parts.is_empty() {
            return parts.join(" | ");
        }
    }
    "any".to_string()
}

fn format_parameters(schema: &Map<String, Value>) -> String {
    let Some(properties) = schema.get("properties").and_then(Value::as_object) else {
        return "  (no parameters)".to_string();
    };
    if properties.is_empty() {
        return "  (no parameters)".to_string();
    }

    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();

    properties
        .iter()
        .map(|(name, raw_details)| {
            let details = raw_details.as_object();
            let param_type = details
                .map(format_schema_type)
                .unwrap_or_else(|| "any".to_string());
            let description = details
                .and_then(|d| d.get("description"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let req_tag = if required.contains(&name.as_str()) {
                " (required)"
            } else {
                ""
            };
            if description.is_empty() {
                format!("  - {name}: {param_type}{req_tag}")
            } else {
                format!("  - {name}: {param_type}{req_tag} — {description}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn cmd_tools() {
    for tool in TelegramMcpServer::list_tools() {
        let desc = tool.description.as_deref().unwrap_or("No description");
        let params = format_parameters(tool.input_schema.as_ref());
        println!("{}\n  {}\n{}\n", tool.name, desc, params);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_tools_has_expected_bot_tools() {
        let tools = TelegramMcpServer::list_tools();
        let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();
        for expected in [
            "get_me",
            "get_updates",
            "send_message",
            "send_message_draft",
            "edit_message",
            "delete_message",
            "get_chat",
            "send_chat_action",
            "download_file",
            "answer_callback_query",
        ] {
            assert!(names.contains(&expected), "missing tool {expected}");
        }
        assert_eq!(names.len(), 10);
    }

    #[test]
    fn chat_id_schema_is_inline_not_ref() {
        let tools = TelegramMcpServer::list_tools();
        let send = tools
            .iter()
            .find(|t| t.name == "send_message")
            .expect("send_message tool");
        let formatted = format_parameters(send.input_schema.as_ref());
        assert!(formatted.contains("chat_id: string | integer | null"));
    }
}
