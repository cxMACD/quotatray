//! Built-in zero-config local read-only MCP Server (`quotatray mcp`, JSON-RPC 2.0 over `stdio`)
//! + 1-click host registration for **Antigravity**, **Claude Code**, and **Cursor**.
//!
//! Enables AI coding agents themselves to inspect remaining quotas, real-time burn rates (`%/h`),
//! and receive budget self-regulation recommendations (`abundant` / `normal` / `frugal` / `critical`)
//! before spawning heavy multi-agent jobs that would otherwise fail mid-run with `Quota Exhausted`.

use crate::config::{self, atomic_write};
use crate::model::{now_ms, ProviderSnapshot, ProviderStatus};
use crate::tray::provider_representative;
use crate::{advisor, cache, providers, telemetry};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct McpHostStatus {
    pub id: String,
    pub name: String,
    pub config_path: String,
    pub detected: bool,
    pub registered: bool,
}

fn resolve_host_targets(home: &Path) -> Vec<(&'static str, &'static str, PathBuf, bool)> {
    // 1. Antigravity: prefer `~/.gemini/config/mcp_config.json` when `~/.gemini/config` exists, else `~/.gemini/antigravity/mcp_config.json`
    let ag_cfg_dir = home.join(".gemini").join("config");
    let ag_alt_dir = home.join(".gemini").join("antigravity");
    let ag_path = if ag_cfg_dir.join("mcp_config.json").exists() || ag_cfg_dir.is_dir() {
        ag_cfg_dir.join("mcp_config.json")
    } else {
        ag_alt_dir.join("mcp_config.json")
    };
    let ag_detected = ag_cfg_dir.exists() || ag_alt_dir.exists();

    // 2. Claude Code: `~/.claude.json`
    let claude_path = home.join(".claude.json");
    let claude_detected = claude_path.exists() || home.join(".claude").exists();

    // 3. Cursor: `~/.cursor/mcp.json`
    let cursor_dir = home.join(".cursor");
    let cursor_path = cursor_dir.join("mcp.json");
    let cursor_detected = cursor_dir.exists()
        || dirs::config_dir()
            .map(|c| c.join("Cursor").exists())
            .unwrap_or(false);

    // 4. Windsurf: `~/.codeium/windsurf/mcp_config.json`
    let ws_dir = home.join(".codeium").join("windsurf");
    let ws_path = ws_dir.join("mcp_config.json");
    let ws_detected = ws_dir.exists();

    vec![
        ("antigravity", "Antigravity", ag_path, ag_detected),
        ("claude", "Claude Code", claude_path, claude_detected),
        ("cursor", "Cursor", cursor_path, cursor_detected),
        ("windsurf", "Windsurf", ws_path, ws_detected),
    ]
}

fn is_quotatray_registered_in_file(path: &Path) -> bool {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(val) = serde_json::from_str::<Value>(raw.trim_start_matches('\u{feff}')) else {
        return false;
    };
    val.pointer("/mcpServers/quotatray/command")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.trim().is_empty())
}

pub fn list_mcp_hosts() -> Vec<McpHostStatus> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    resolve_host_targets(&home)
        .into_iter()
        .map(|(id, name, path, detected)| McpHostStatus {
            id: id.into(),
            name: name.into(),
            config_path: path.display().to_string(),
            detected,
            registered: is_quotatray_registered_in_file(&path),
        })
        .collect()
}

pub fn merge_quotatray_mcp_json(existing_raw: Option<&str>, host_id: &str, exe_path: &str) -> Result<String, String> {
    let mut root: Value = match existing_raw {
        Some(txt) if !txt.trim().is_empty() => serde_json::from_str(txt.trim_start_matches('\u{feff}'))
            .map_err(|e| format!("解析现有 MCP 配置文件 JSON 失败: {e}"))?,
        _ => json!({}),
    };
    let Some(root_obj) = root.as_object_mut() else {
        return Err("MCP 配置文件根节点不是 JSON Object".into());
    };
    let servers_entry = root_obj
        .entry("mcpServers".to_string())
        .or_insert_with(|| json!({}));
    if !servers_entry.is_object() {
        *servers_entry = json!({});
    }
    let entry_val = if host_id == "claude" {
        json!({
            "type": "stdio",
            "command": exe_path,
            "args": ["mcp"]
        })
    } else {
        json!({
            "command": exe_path,
            "args": ["mcp"]
        })
    };
    if let Some(srv_obj) = servers_entry.as_object_mut() {
        srv_obj.insert("quotatray".to_string(), entry_val);
    }
    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    Ok(pretty + "\n")
}

/// Non-destructively registers `quotatray mcp` into the requested host (`"antigravity"`, `"claude"`, `"cursor"`, or `"all"`).
pub fn register_mcp_host(host_id: &str) -> Result<Vec<McpHostStatus>, String> {
    let home = dirs::home_dir().ok_or_else(|| "无法定位用户主目录".to_string())?;
    let exe = std::env::current_exe()
        .map_err(|e| format!("获取当前可执行文件路径失败: {e}"))?
        .display()
        .to_string();

    let targets = resolve_host_targets(&home);
    let mut matched = 0usize;
    for (id, _name, path, detected) in &targets {
        let should_apply = if host_id == "all" {
            *detected || path.exists()
        } else {
            *id == host_id
        };
        if !should_apply {
            continue;
        }
        matched += 1;
        let existing = std::fs::read_to_string(path).ok();
        let merged = merge_quotatray_mcp_json(existing.as_deref(), id, &exe)?;
        atomic_write(path, &merged)?;
    }

    if matched == 0 {
        return Err(format!("未找到目标宿主环境: {host_id}"));
    }
    Ok(list_mcp_hosts())
}

pub fn build_budget_recommendation(snaps: &[ProviderSnapshot], warn_percent: f64, now: i64) -> Value {
    let tips = advisor::evaluate_tips(snaps, warn_percent, now);
    let mut abundant: Vec<(String, String, f64)> = Vec::new();
    let mut constrained: Vec<(String, String, f64)> = Vec::new();
    let mut tightest_used = 0.0f64;

    for s in snaps {
        if s.status != ProviderStatus::Ok {
            continue;
        }
        if let Some((used, lbl)) = provider_representative(&s.windows) {
            tightest_used = tightest_used.max(used);
            let rem = (100.0 - used).max(0.0);
            if used >= warn_percent {
                constrained.push((s.id.clone(), format!("{} ({lbl})", s.name), rem));
            } else {
                abundant.push((s.id.clone(), format!("{} ({lbl})", s.name), rem));
            }
        }
    }

    abundant.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));

    let budget_mode = if abundant.is_empty() && tightest_used >= 95.0 {
        "critical"
    } else if abundant.is_empty() && tightest_used >= warn_percent {
        "frugal"
    } else if abundant.first().is_some_and(|x| x.2 >= 60.0) {
        "abundant"
    } else {
        "normal"
    };

    let guidance = match budget_mode {
        "critical" => "All monitored quota pools are critically low (<5% remaining). Avoid spawning parallel subagents or large context reloads; execute minimal surgical edits only.",
        "frugal" => "Primary quota pools are above warning threshold (<20% remaining). Prefer concise single-turn batched tool calls and avoid speculative exploration.",
        "abundant" => "Healthy quota headroom (>=60% remaining on recommended pool). Safe to run multi-step verification, subagents, or batch refactoring.",
        _ => "Moderate quota headroom. Proceed normally with standard batched tool efficiency.",
    };

    json!({
        "budgetMode": budget_mode,
        "recommendedProvider": abundant.first().map(|(id, label, rem)| json!({
            "id": id,
            "label": label,
            "remainingPercent": (rem * 10.0).round() / 10.0
        })),
        "constrainedPools": constrained.into_iter().map(|(id, label, rem)| json!({
            "id": id,
            "label": label,
            "remainingPercent": (rem * 10.0).round() / 10.0
        })).collect::<Vec<_>>(),
        "advisorTips": tips,
        "agentGuidance": guidance
    })
}

fn load_enriched_snapshots(rt: &tokio::runtime::Runtime, refresh_network: bool) -> (config::Config, Vec<ProviderSnapshot>) {
    let cfg = config::load().unwrap_or_default();
    let mut cache_store = cache::StabilityCache::load_from_disk();
    let ctx = providers::Ctx::new();
    let prev = cache_store.initial_snapshots();
    let mut snaps = if refresh_network {
        rt.block_on(providers::fetch_all(&ctx, &cfg, &mut cache_store, true))
    } else {
        rt.block_on(providers::fetch_local_fast(&ctx, &cfg, &mut cache_store, &prev))
    };
    let now = now_ms();
    let mut telem = telemetry::TelemetryStore::load_from_disk();
    telem.record_and_enrich(&mut snaps, now);
    (cfg, snaps)
}

pub fn handle_rpc_request(req: &Value, rt: &tokio::runtime::Runtime) -> Option<Value> {
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");
    let id = req.get("id").cloned();

    // JSON-RPC 2.0 notifications have no `id` and expect no reply.
    let req_id = id?;

    match method {
        "initialize" => {
            let client_ver = req
                .pointer("/params/protocolVersion")
                .and_then(Value::as_str)
                .unwrap_or("2024-11-05");
            Some(json!({
                "jsonrpc": "2.0",
                "id": req_id,
                "result": {
                    "protocolVersion": client_ver,
                    "capabilities": {
                        "tools": {}
                    },
                    "serverInfo": {
                        "name": "quotatray",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }
            }))
        }
        "ping" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {}
        })),
        "tools/list" => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": {
                "tools": [
                    {
                        "name": "quotatray_get_quotas",
                        "description": "Read real-time local AI IDE & Coding Plan remaining quotas, credits, instantaneous burn rates (%/h), exhaustion ETAs, and Smart Advisor tips.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {},
                            "additionalProperties": false
                        }
                    },
                    {
                        "name": "quotatray_recommend_budget",
                        "description": "Get an AI agent token-budget & concurrency recommendation (abundant / normal / frugal / critical) and the healthiest alternative model pool based on live quota pressure.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {},
                            "additionalProperties": false
                        }
                    },
                    {
                        "name": "quotatray_refresh_quotas",
                        "description": "Trigger an on-demand live refresh across enabled quota providers and return updated snapshots.",
                        "inputSchema": {
                            "type": "object",
                            "properties": {},
                            "additionalProperties": false
                        }
                    }
                ]
            }
        })),
        "tools/call" => {
            let tool_name = req
                .pointer("/params/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let now = now_ms();
            let payload_res: Result<Value, String> = match tool_name {
                "quotatray_get_quotas" => {
                    let (cfg, snaps) = load_enriched_snapshots(rt, false);
                    let tips = advisor::evaluate_tips(&snaps, cfg.warn_percent, now);
                    Ok(json!({
                        "timestampMs": now,
                        "providers": snaps,
                        "advisorTips": tips
                    }))
                }
                "quotatray_recommend_budget" => {
                    let (cfg, snaps) = load_enriched_snapshots(rt, false);
                    Ok(build_budget_recommendation(&snaps, cfg.warn_percent, now))
                }
                "quotatray_refresh_quotas" => {
                    let (cfg, snaps) = load_enriched_snapshots(rt, true);
                    let tips = advisor::evaluate_tips(&snaps, cfg.warn_percent, now);
                    Ok(json!({
                        "timestampMs": now_ms(),
                        "providers": snaps,
                        "advisorTips": tips
                    }))
                }
                other => Err(format!("Unknown MCP tool: {other}")),
            };

            match payload_res {
                Ok(val) => {
                    let text = serde_json::to_string_pretty(&val).unwrap_or_else(|_| "{}".into());
                    Some(json!({
                        "jsonrpc": "2.0",
                        "id": req_id,
                        "result": {
                            "content": [{ "type": "text", "text": text }],
                            "isError": false
                        }
                    }))
                }
                Err(err_msg) => Some(json!({
                    "jsonrpc": "2.0",
                    "id": req_id,
                    "result": {
                        "content": [{ "type": "text", "text": err_msg }],
                        "isError": true
                    }
                })),
            }
        }
        _ => Some(json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "error": {
                "code": -32601,
                "message": format!("Method not found: {method}")
            }
        })),
    }
}

/// Runs the blocking `stdio` MCP JSON-RPC 2.0 loop, auto-detecting both newline-delimited JSON-RPC
/// (MCP 2024-11-05+) and `Content-Length:` header framing.
pub fn run_stdio_server() -> i32 {
    let Ok(rt) = tokio::runtime::Runtime::new() else {
        return 2;
    };
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();

    loop {
        let mut first_line = String::new();
        match reader.read_line(&mut first_line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = first_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let (use_header_framing, raw_json) =
            if let Some(len_str) = trimmed.strip_prefix("Content-Length:").or_else(|| trimmed.strip_prefix("content-length:")) {
                let Ok(content_len) = len_str.trim().parse::<usize>() else {
                    continue;
                };
                // Consume remaining headers until blank line
                loop {
                    let mut hdr = String::new();
                    if reader.read_line(&mut hdr).unwrap_or(0) == 0 || hdr.trim().is_empty() {
                        break;
                    }
                }
                let mut body = vec![0u8; content_len];
                if reader.read_exact(&mut body).is_err() {
                    break;
                }
                let Ok(s) = String::from_utf8(body) else {
                    continue;
                };
                (true, s)
            } else {
                (false, trimmed.to_string())
            };

        let Ok(req_val) = serde_json::from_str::<Value>(&raw_json) else {
            continue;
        };

        if let Some(resp_val) = handle_rpc_request(&req_val, &rt)
            && let Ok(out_str) = serde_json::to_string(&resp_val)
        {
            let write_res = if use_header_framing {
                write!(writer, "Content-Length: {}\r\n\r\n{}", out_str.len(), out_str)
            } else {
                writeln!(writer, "{out_str}")
            };
            if write_res.is_err() || writer.flush().is_err() {
                break;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;

    #[test]
    fn merges_quotatray_mcp_entry_without_clobbering_existing_servers() {
        let existing = r#"{
  "hasCompletedOnboarding": true,
  "mcpServers": {
    "windows-mcp": {
      "command": "windows-mcp.exe",
      "args": ["serve"]
    }
  }
}"#;
        let merged = merge_quotatray_mcp_json(Some(existing), "claude", r"C:\App\quotatray.exe").unwrap();
        let v: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(v["hasCompletedOnboarding"], true);
        assert_eq!(v["mcpServers"]["windows-mcp"]["command"], "windows-mcp.exe");
        assert_eq!(v["mcpServers"]["quotatray"]["type"], "stdio");
        assert_eq!(v["mcpServers"]["quotatray"]["command"], r"C:\App\quotatray.exe");
        assert_eq!(v["mcpServers"]["quotatray"]["args"][0], "mcp");
    }

    #[test]
    fn mcp_rpc_initialize_tools_list_and_budget_recommendation_work() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let init_resp = handle_rpc_request(
            &json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}),
            &rt,
        )
        .unwrap();
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "quotatray");

        // Notifications return None
        assert!(handle_rpc_request(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}), &rt).is_none());

        let tools_resp = handle_rpc_request(&json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}), &rt).unwrap();
        assert_eq!(tools_resp["result"]["tools"].as_array().unwrap().len(), 3);

        let snaps = vec![ProviderSnapshot {
            id: "volcengine-coding".into(),
            name: "火山方舟 Coding Plan".into(),
            category: "codingPlan".into(),
            plan: Some("Pro".into()),
            source: "live".into(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("weekly", "每周限额", 10.0)],
            fetched_at: 1_800_000_000_000,
            stale: false,
            stale_reason: None,
        }];
        let budget = build_budget_recommendation(&snaps, 80.0, 1_800_000_000_000);
        assert_eq!(budget["budgetMode"], "abundant");
        assert_eq!(budget["recommendedProvider"]["id"], "volcengine-coding");
    }
}
