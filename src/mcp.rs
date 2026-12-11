use std::io::{self, BufRead, BufWriter, Write};
use std::path::Path;

use anyhow::Result;
use serde_json::{json, Map, Value};

use crate::renderer::{render_gif_file, render_preview_file, render_video_file};
use crate::scene::SceneConfig;

const PROTOCOL_VERSION: &str = "2024-11-05";

fn write_json_line(out: &mut impl Write, payload: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *out, payload)
        .map_err(|err| io::Error::new(io::ErrorKind::Other, err))?;
    out.write_all(b"\n")?;
    out.flush()
}

fn jsonrpc_result(id: Value, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result,
    })
}

fn jsonrpc_error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message.into(),
        }
    })
}

fn tool_text_result(text: String, is_error: bool) -> Value {
    json!({
        "content": [
            {
                "type": "text",
                "text": text,
            }
        ],
        "isError": is_error,
    })
}

fn tools_list_payload() -> Value {
    json!({
        "tools": [
            {
                "name": "validate_scene",
                "description": "Parse a scene.json file and check that all referenced model and audio paths exist.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scene_path": {
                            "type": "string",
                            "description": "Path to the scene.json file"
                        }
                    },
                    "required": ["scene_path"],
                    "additionalProperties": false
                }
            },
            {
                "name": "render_preview",
                "description": "Render a single preview PNG frame from a scene.json file.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scene_path": {
                            "type": "string",
                            "description": "Path to the scene.json file"
                        },
                        "out_path": {
                            "type": "string",
                            "description": "Output PNG file path"
                        },
                        "frame": {
                            "type": "integer",
                            "minimum": 0,
                            "description": "Frame index to render (defaults to 0)"
                        }
                    },
                    "required": ["scene_path", "out_path"],
                    "additionalProperties": false
                }
            },
            {
                "name": "render_video",
                "description": "Render a full MP4 video from a scene.json file via headless wgpu and ffmpeg.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scene_path": {
                            "type": "string",
                            "description": "Path to the scene.json file"
                        },
                        "out_path": {
                            "type": "string",
                            "description": "Output MP4 file path"
                        }
                    },
                    "required": ["scene_path", "out_path"],
                    "additionalProperties": false
                }
            },
            {
                "name": "render_gif",
                "description": "Render an animated GIF from a scene.json file via headless wgpu and ffmpeg palettegen/paletteuse.",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "scene_path": {
                            "type": "string",
                            "description": "Path to the scene.json file"
                        },
                        "out_path": {
                            "type": "string",
                            "description": "Output GIF file path"
                        },
                        "fps": {
                            "type": "integer",
                            "minimum": 1,
                            "description": "Frames per second (optional; defaults to min(scene fps, 15))"
                        },
                        "width": {
                            "type": "integer",
                            "minimum": 2,
                            "description": "Output width in pixels (optional; height scales proportionally)"
                        }
                    },
                    "required": ["scene_path", "out_path"],
                    "additionalProperties": false
                }
            }
        ]
    })
}

fn required_string_arg<'a>(
    args: &'a Map<String, Value>,
    key: &str,
) -> std::result::Result<&'a str, String> {
    match args.get(key) {
        Some(Value::String(s)) if !s.is_empty() => Ok(s.as_str()),
        Some(Value::String(_)) => Err(format!("Argument '{key}' must be a non-empty string")),
        Some(_) => Err(format!("Argument '{key}' must be a string")),
        None => Err(format!("Missing required argument '{key}'")),
    }
}

fn optional_u32_arg(args: &Map<String, Value>, key: &str) -> std::result::Result<Option<u32>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Number(n)) => {
            let val = n
                .as_u64()
                .ok_or_else(|| format!("Argument '{key}' must be a non-negative integer"))?;
            u32::try_from(val)
                .map(Some)
                .map_err(|_| format!("Argument '{key}' exceeds u32 range"))
        }
        Some(_) => Err(format!("Argument '{key}' must be an integer")),
    }
}

fn call_validate_scene(args: &Map<String, Value>) -> std::result::Result<Value, String> {
    let scene_path_str = required_string_arg(args, "scene_path")?;
    let scene_path = Path::new(scene_path_str);
    let outcome = (|| -> Result<String> {
        let scene = SceneConfig::load(scene_path)?;
        let summary = scene.validate(scene_path)?;
        Ok(serde_json::to_string_pretty(&summary)?)
    })();

    Ok(match outcome {
        Ok(json_text) => tool_text_result(json_text, false),
        Err(err) => tool_text_result(format!("{err:#}"), true),
    })
}

fn call_render_preview(args: &Map<String, Value>) -> std::result::Result<Value, String> {
    let scene_path_str = required_string_arg(args, "scene_path")?;
    let out_path_str = required_string_arg(args, "out_path")?;
    let frame = optional_u32_arg(args, "frame")?.unwrap_or(0);

    let scene_path = Path::new(scene_path_str);
    let out_path = Path::new(out_path_str);

    let outcome = (|| -> Result<String> {
        let scene = SceneConfig::load(scene_path)?;
        let settings = scene.resolve_settings(None, None, None, None)?;
        render_preview_file(scene, &settings, frame, out_path)?;
        let payload = json!({
            "out_path": out_path.display().to_string(),
            "frame": frame,
            "width": settings.width,
            "height": settings.height,
            "fps": settings.fps,
        });
        Ok(serde_json::to_string_pretty(&payload)?)
    })();

    Ok(match outcome {
        Ok(json_text) => tool_text_result(json_text, false),
        Err(err) => tool_text_result(format!("{err:#}"), true),
    })
}

fn call_render_video(args: &Map<String, Value>) -> std::result::Result<Value, String> {
    let scene_path_str = required_string_arg(args, "scene_path")?;
    let out_path_str = required_string_arg(args, "out_path")?;

    let scene_path = Path::new(scene_path_str);
    let out_path = Path::new(out_path_str);

    let outcome = (|| -> Result<String> {
        let scene = SceneConfig::load(scene_path)?;
        let settings = scene.resolve_settings(None, None, None, None)?;
        render_video_file(scene, &settings, out_path)?;
        let payload = json!({
            "out_path": out_path.display().to_string(),
            "total_frames": settings.total_frames,
            "width": settings.width,
            "height": settings.height,
            "fps": settings.fps,
            "duration": settings.duration,
        });
        Ok(serde_json::to_string_pretty(&payload)?)
    })();

    Ok(match outcome {
        Ok(json_text) => tool_text_result(json_text, false),
        Err(err) => tool_text_result(format!("{err:#}"), true),
    })
}

fn call_render_gif(args: &Map<String, Value>) -> std::result::Result<Value, String> {
    let scene_path_str = required_string_arg(args, "scene_path")?;
    let out_path_str = required_string_arg(args, "out_path")?;
    let fps_arg = optional_u32_arg(args, "fps")?;
    let width_arg = optional_u32_arg(args, "width")?;

    if fps_arg == Some(0) {
        return Err("Argument 'fps' must be greater than 0".to_string());
    }
    if width_arg == Some(0) {
        return Err("Argument 'width' must be greater than 0".to_string());
    }

    let scene_path = Path::new(scene_path_str);
    let out_path = Path::new(out_path_str);

    let outcome = (|| -> Result<String> {
        let scene = SceneConfig::load(scene_path)?;
        let settings = scene.resolve_gif_settings(width_arg, None, fps_arg, None)?;
        render_gif_file(scene, &settings, out_path)?;
        let payload = json!({
            "out_path": out_path.display().to_string(),
            "total_frames": settings.total_frames,
            "width": settings.width,
            "height": settings.height,
            "fps": settings.fps,
            "duration": settings.duration,
        });
        Ok(serde_json::to_string_pretty(&payload)?)
    })();

    Ok(match outcome {
        Ok(json_text) => tool_text_result(json_text, false),
        Err(err) => tool_text_result(format!("{err:#}"), true),
    })
}

fn handle_tools_call(id: Value, params: Option<&Value>) -> Value {
    let Some(params_obj) = params.and_then(|v| v.as_object()) else {
        return jsonrpc_error(id, -32602, "Invalid params: expected object");
    };
    let Some(tool_name) = params_obj.get("name").and_then(|v| v.as_str()) else {
        return jsonrpc_error(id, -32602, "Invalid params: missing tool 'name'");
    };

    let empty_map = Map::new();
    let args = match params_obj.get("arguments") {
        None | Some(Value::Null) => &empty_map,
        Some(Value::Object(map)) => map,
        Some(_) => {
            return jsonrpc_error(id, -32602, "Invalid params: 'arguments' must be an object");
        }
    };

    let result = match tool_name {
        "validate_scene" => call_validate_scene(args),
        "render_preview" => call_render_preview(args),
        "render_video" => call_render_video(args),
        "render_gif" => call_render_gif(args),
        other => return jsonrpc_error(id, -32602, format!("Unknown tool: {other}")),
    };

    match result {
        Ok(val) => jsonrpc_result(id, val),
        Err(msg) => jsonrpc_error(id, -32602, format!("Invalid params: {msg}")),
    }
}

fn handle_request(req: Value) -> Option<Value> {
    let obj = match req.as_object() {
        Some(obj) => obj,
        None => return Some(jsonrpc_error(Value::Null, -32600, "Invalid Request")),
    };

    let id = obj.get("id").cloned();

    if obj.get("jsonrpc").and_then(|v| v.as_str()) != Some("2.0") {
        return id.map(|req_id| jsonrpc_error(req_id, -32600, "Invalid Request: expected jsonrpc 2.0"));
    }

    let Some(method) = obj.get("method").and_then(|v| v.as_str()) else {
        return id.map(|req_id| jsonrpc_error(req_id, -32600, "Invalid Request: missing method"));
    };

    // Notifications carry no `id` and must not receive a response.
    let Some(req_id) = id else {
        if method == "notifications/initialized" {
            eprintln!("mcp: client initialized");
        }
        return None;
    };

    let response = match method {
        "initialize" => jsonrpc_result(
            req_id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {
                    "tools": {}
                },
                "serverInfo": {
                    "name": "rust-3d-video",
                    "version": env!("CARGO_PKG_VERSION"),
                }
            }),
        ),
        "notifications/initialized" => return None,
        "ping" => jsonrpc_result(req_id, json!({})),
        "tools/list" => jsonrpc_result(req_id, tools_list_payload()),
        "tools/call" => handle_tools_call(req_id, obj.get("params")),
        other => jsonrpc_error(req_id, -32601, format!("Method not found: {other}")),
    };

    Some(response)
}

/// Runs the newline-delimited JSON-RPC 2.0 MCP server over stdin/stdout.
pub fn run_stdio_server() -> Result<()> {
    eprintln!(
        "rust-3d-video v{} MCP stdio server listening",
        env!("CARGO_PKG_VERSION")
    );

    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = io::BufReader::new(stdin.lock());
    let mut writer = BufWriter::new(stdout.lock());
    let mut line = String::new();

    loop {
        line.clear();
        let bytes = reader.read_line(&mut line)?;
        if bytes == 0 {
            break;
        }

        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => handle_request(req),
            Err(err) => Some(jsonrpc_error(
                Value::Null,
                -32700,
                format!("Parse error: {err}"),
            )),
        };

        if let Some(resp) = response {
            write_json_line(&mut writer, &resp)?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_initialize_and_tools_list() {
        let init_req = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "cargo-test", "version": "1.0" }
            }
        });
        let init_resp = handle_request(init_req).expect("initialize returns response");
        assert_eq!(init_resp["id"], 1);
        assert_eq!(init_resp["result"]["protocolVersion"], PROTOCOL_VERSION);
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "rust-3d-video");
        assert_eq!(
            init_resp["result"]["serverInfo"]["version"],
            env!("CARGO_PKG_VERSION")
        );

        let notif = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        assert!(handle_request(notif).is_none());

        let tools_req = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
            "params": {}
        });
        let tools_resp = handle_request(tools_req).expect("tools/list returns response");
        let tools = tools_resp["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
        assert_eq!(
            names,
            vec!["validate_scene", "render_preview", "render_video", "render_gif"]
        );
    }
}
