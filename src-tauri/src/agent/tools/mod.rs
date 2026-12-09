//! Tools the Agent can call: campus queries backed by the school adapters and
//! tools exposed by enabled MCP servers.

mod args;
mod execute;
mod schema;
#[cfg(test)]
mod tests;

use crate::mcp;
use serde_json::{json, Value};
use tauri::AppHandle;

/// Tool output above this size is truncated before it reaches the model.
pub(super) const OUTPUT_LIMIT: usize = 24_000;

#[derive(Clone)]
pub enum Kind {
    Campus(&'static str),
    /// 资料库 index; read-only and never touches the network.
    Library,
    /// 资料库 one-file link or download; `download` writes to the download folder.
    LibraryFile {
        download: bool,
    },
    Mcp {
        server: mcp::Server,
        tool: String,
    },
}

#[derive(Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub kind: Kind,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    pub source: String,
}

pub use schema::builtin;

/// Translate a saved MCP call before dispatch. The stored arguments are kept
/// and the merged action is added, so old clients do not need to change.
pub fn legacy(name: &str, args: &Value) -> Option<(&'static str, Value)> {
    let (tool, action) = crate::tool_names::merged(name)?;
    let mut args = args.clone();
    if let Some(action) = action {
        if let Some(map) = args.as_object_mut() {
            map.insert("action".into(), json!(action));
        }
    }
    Some((tool, args))
}

/// Built-in tools plus the tools of every enabled MCP server.
pub async fn build(app: &AppHandle) -> Vec<ToolDef> {
    let mut defs = builtin();
    let path = match crate::mcp_path(app) {
        Ok(path) => path,
        Err(_) => return defs,
    };
    let book = match mcp::load(&path) {
        Ok(book) => book,
        Err(_) => return defs,
    };
    for server in book.servers.iter().filter(|server| server.enabled) {
        let Ok(tools) = mcp::probe(server).await else {
            // A broken server must not stop the conversation.
            continue;
        };
        for tool in tools {
            let name = mcp_tool_name(&server.id, &tool.name);
            defs.push(ToolDef {
                name,
                description: if tool.description.is_empty() {
                    format!("{} 提供的工具", server.name)
                } else {
                    tool.description
                },
                parameters: tool.input_schema,
                kind: Kind::Mcp {
                    server: server.clone(),
                    tool: tool.name,
                },
            });
        }
    }
    defs
}

fn mcp_tool_name(server: &str, tool: &str) -> String {
    let sanitize = |value: &str| -> String {
        value
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    format!("mcp__{}__{}", sanitize(server), sanitize(tool))
}

pub fn info(defs: &[ToolDef]) -> Vec<ToolInfo> {
    defs.iter()
        .map(|def| ToolInfo {
            name: def.name.clone(),
            description: def.description.clone(),
            source: match def.kind {
                Kind::Campus(_) => "campus".into(),
                Kind::Library | Kind::LibraryFile { .. } => "library".into(),
                Kind::Mcp { .. } => "mcp".into(),
            },
        })
        .collect()
}
