//! stdio JSON-RPC server loop (LSP-style framing).
//!
//! One process = one job folder = one session. The desktop watches the same
//! folder, so AI edits appear live and undo with one click.

use std::io::{BufRead, BufReader, Write};

use crate::protocol::{encode_message, read_message, JsonRpcRequest, JsonRpcResponse, McpError, MCP_VERSION};
use crate::session::McpSession;

/// Serve one session on stdin/stdout until EOF.
pub fn run_stdio(dir: std::path::PathBuf, require_confirm: bool) {
    let mut session = match McpSession::open(&dir, require_confirm) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: cannot open job at {}: {e}", dir.display());
            eprintln!("fix: run `cutcut new` in the folder first, or pass --dir");
            std::process::exit(4);
        }
    };
    let stdin = std::io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut stdout = std::io::stdout().lock();
    loop {
        let msg = match read_message(&mut reader) {
            Ok(Some(m)) => m,
            Ok(None) => break, // clean EOF
            Err(e) => {
                // Parse errors have no id; emit a notification-style error and continue.
                let err = e.to_rpc();
                let _ = stdout.write_all(&encode_message(&serde_json::json!({
                    "jsonrpc": "2.0",
                    "error": err,
                })));
                let _ = stdout.flush();
                continue;
            }
        };
        let Ok(req) = serde_json::from_value::<JsonRpcRequest>(msg.clone()) else {
            continue; // not a request shape; ignore
        };
        let is_notification = req.id.is_none();
        let response = handle(&mut session, &req);
        if !is_notification {
            if let Some(resp) = response {
                let _ = stdout.write_all(&encode_message(&serde_json::to_value(&resp).unwrap_or_default()));
                let _ = stdout.flush();
            }
        }
    }
}

fn ok(id: &serde_json::Value, result: serde_json::Value) -> Option<JsonRpcResponse> {
    Some(JsonRpcResponse { jsonrpc: "2.0".into(), id: id.clone(), result: Some(result), error: None })
}

fn err(id: &serde_json::Value, e: McpError) -> Option<JsonRpcResponse> {
    Some(JsonRpcResponse { jsonrpc: "2.0".into(), id: id.clone(), result: None, error: Some(e.to_rpc()) })
}

fn handle(session: &mut McpSession, req: &JsonRpcRequest) -> Option<JsonRpcResponse> {
    let id = req.id.clone().unwrap_or(serde_json::Value::Null);
    match req.method.as_str() {
        "initialize" => ok(
            &id,
            serde_json::json!({
                "protocolVersion": MCP_VERSION,
                "capabilities": {"tools": {}, "resources": {}, "prompts": {}},
                "serverInfo": {"name": "cutora-mcp", "version": "0.1.0"},
            }),
        ),
        "notifications/initialized" | "notifications/cancelled" => None,
        "ping" => ok(&id, serde_json::json!({})),
        "tools/list" => ok(
            &id,
            serde_json::json!({"tools": crate::tools::all_tools()}),
        ),
        "tools/call" => {
            let name = req.params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = req.params.get("arguments").cloned().unwrap_or_default();
            match session.call_tool(name, args) {
                Ok(value) => ok(&id, serde_json::json!({"content": [{"type": "text", "text": value.to_string()}]})),
                Err(e) => err(&id, e),
            }
        }
        "resources/list" => ok(
            &id,
            serde_json::json!({"resources": crate::tools::all_resources()}),
        ),
        "resources/read" => match read_resource(session, &req.params) {
            Ok(value) => ok(&id, serde_json::json!({"contents": [{"uri": value["uri"], "text": value["text"]}]})),
            Err(e) => err(&id, e),
        },
        "prompts/list" => ok(
            &id,
            serde_json::json!({"prompts": crate::tools::all_prompts()}),
        ),
        "prompts/get" => match get_prompt(session, &req.params) {
            Ok(value) => ok(&id, value),
            Err(e) => err(&id, e),
        },
        other => err(&id, McpError::MethodNotFound(other.to_owned())),
    }
}

fn read_resource(
    session: &McpSession,
    params: &serde_json::Value,
) -> Result<serde_json::Value, McpError> {
    let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
    let bundle = session.bundle();
    if uri == "opencut://project" {
        return Ok(serde_json::json!({
            "uri": uri,
            "text": serde_json::to_string(&bundle.project).unwrap_or_default(),
        }));
    }
    if let Some(id) = uri.strip_prefix("opencut://project/scenes/") {
        let scene = bundle.scenes.iter().find(|s| s.id == id).ok_or_else(|| {
            McpError::InvalidParams {
                method: "resources/read".into(),
                message: format!("no scene {id:?}"),
                fix: "call resources/list, then timeline_get for scene ids".into(),
            }
        })?;
        return Ok(serde_json::json!({
            "uri": uri,
            "text": serde_json::to_string(scene).unwrap_or_default(),
        }));
    }
    if let Some(id) = uri.strip_prefix("opencut://media/") {
        let media = bundle.materials.iter().find(|m| m.id == id).ok_or_else(|| {
            McpError::InvalidParams {
                method: "resources/read".into(),
                message: format!("no media {id:?}"),
                fix: "call media_list for valid ids".into(),
            }
        })?;
        return Ok(serde_json::json!({
            "uri": uri,
            "text": serde_json::to_string(media).unwrap_or_default(),
        }));
    }
    Err(McpError::InvalidParams {
        method: "resources/read".into(),
        message: format!("unknown resource {uri:?}"),
        fix: "call resources/list first".into(),
    })
}

fn get_prompt(
    session: &McpSession,
    params: &serde_json::Value,
) -> Result<serde_json::Value, McpError> {
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let bundle = session.bundle();
    let clips: usize =
        bundle.scenes.iter().flat_map(|s| &s.tracks).map(|t| t.segments.len()).sum();
    let text = match name {
        "summarize_project" => format!(
            "Project {}: {} scenes, {} clips, duration {}us, fps {}. Canvas {}x{}.",
            bundle.project.name,
            bundle.scenes.len(),
            clips,
            bundle.project.duration_us,
            bundle.project.fps,
            bundle.project.canvas.width,
            bundle.project.canvas.height
        ),
        "suggest_cuts" => format!(
            "Review {} clips for pauses/silence. Propose splits+deletes, one tool call each, and stop for approval before exporting.",
            clips
        ),
        "caption_fix" => "List caption segments with words and timings; propose spelling/timing fixes for approval.".to_owned(),
        other => {
            return Err(McpError::InvalidParams {
                method: "prompts/get".into(),
                message: format!("unknown prompt {other:?}"),
                fix: "call prompts/list first".into(),
            })
        }
    };
    Ok(serde_json::json!({
        "description": name,
        "messages": [{"role": "user", "content": {"type": "text", "text": text}}],
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_session() -> McpSession {
        let bundle = cutora_model::ProjectBundle {
            project: cutora_model::Project {
                id: "p1".to_owned(),
                version: cutora_model::CURRENT_VERSION.to_owned(),
                name: "demo".to_owned(),
                canvas: cutora_model::Canvas { width: 1080, height: 1920, ratio: "9:16".to_owned() },
                fps: 30.0,
                duration_us: 10_000_000,
            },
            scenes: vec![],
            materials: vec![],
        };
        let editor =
            cutora_editor::Editor::from_bundle(std::path::PathBuf::from("."), bundle);
        McpSession::with_editor(std::path::PathBuf::from("."), editor, false)
    }

    fn req(id: i64, method: &str, params: serde_json::Value) -> JsonRpcRequest {
        JsonRpcRequest {
            jsonrpc: "2.0".into(),
            method: method.into(),
            id: Some(serde_json::json!(id)),
            params,
        }
    }

    #[test]
    fn initialize_handshake() {
        let mut s = test_session();
        let resp = handle(&mut s, &req(1, "initialize", serde_json::json!({}))).unwrap();
        assert_eq!(resp.result.unwrap()["serverInfo"]["name"], serde_json::json!("cutora-mcp"));
    }

    #[test]
    fn tools_list_matches_catalogue() {
        let mut s = test_session();
        let resp = handle(&mut s, &req(1, "tools/list", serde_json::json!({}))).unwrap();
        let tools = resp.result.unwrap()["tools"].as_array().unwrap().len();
        assert_eq!(tools, crate::tools::all_tools().len());
    }

    #[test]
    fn unknown_method_is_32601() {
        let mut s = test_session();
        let resp = handle(&mut s, &req(1, "frobnicate", serde_json::json!({}))).unwrap();
        assert_eq!(resp.error.unwrap().code, -32601);
    }

    #[test]
    fn notifications_get_no_response() {
        let mut s = test_session();
        let notif = JsonRpcRequest {
            jsonrpc: "2.0".into(),
            method: "notifications/initialized".into(),
            id: None,
            params: serde_json::Value::Null,
        };
        assert!(handle(&mut s, &notif).is_none());
    }

    #[test]
    fn resources_and_prompts_round_trip() {
        let mut s = test_session();
        let resp = handle(&mut s, &req(1, "resources/list", serde_json::json!({}))).unwrap();
        assert_eq!(resp.result.unwrap()["resources"].as_array().unwrap().len(), 3);
        let resp = handle(&mut s, &req(2, "prompts/list", serde_json::json!({}))).unwrap();
        assert_eq!(resp.result.unwrap()["prompts"].as_array().unwrap().len(), 3);
        let resp = handle(
            &mut s,
            &req(3, "prompts/get", serde_json::json!({"name": "summarize_project"})),
        )
        .unwrap();
        assert!(resp.error.is_none());
        let resp = handle(
            &mut s,
            &req(4, "resources/read", serde_json::json!({"uri": "opencut://project"})),
        )
        .unwrap();
        assert!(resp.error.is_none());
    }
}
