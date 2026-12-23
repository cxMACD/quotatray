//! Windsurf (Codeium) IDE local workspace & credits extractor (`7A`).
//!
//! Scans `~/.codeium/windsurf` (and `%APPDATA%\Windsurf`) for local Windsurf installation state
//! and optional cached plan/credits telemetry without storing plaintext passwords.

use super::{as_f64, read_json, Ctx};
use crate::model::{FetchError, Fetched, QuotaWindow};
use serde_json::Value;

pub async fn fetch(ctx: &Ctx) -> Result<Fetched, FetchError> {
    let ws_home = ctx.home.join(".codeium").join("windsurf");
    let appdata_ws = dirs::config_dir().map(|d| d.join("Windsurf"));

    let exists = ws_home.exists() || appdata_ws.as_ref().is_some_and(|p| p.exists());
    if !exists {
        return Err(FetchError::NotConfigured(
            "未检测到本机安装的 Windsurf 客户端 (~/.codeium/windsurf)".into(),
        ));
    }

    // Check optional local quota cache or Windsurf globalStorage JSON if available
    let mut candidate_files = vec![ws_home.join("quota.json"), ws_home.join("plan_status.json")];
    if let Some(ad) = &appdata_ws {
        candidate_files.push(
            ad.join("User")
                .join("globalStorage")
                .join("storage.json"),
        );
    }

    for f in candidate_files {
        if f.is_file()
            && let Ok(v) = read_json(&f)
            && let Some(parsed) = parse_windsurf_storage(&v)
        {
            return Ok(parsed);
        }
    }

    // Installed & ready local workspace card
    let mcp_ok = ws_home.join("mcp_config.json").is_file();
    let detail = if mcp_ok {
        "已安装并就绪 · MCP 已启用"
    } else {
        "已安装并就绪"
    };
    Ok(Fetched {
        plan: Some("Windsurf".into()),
        source: "~/.codeium/windsurf".into(),
        windows: vec![QuotaWindow::credits("workspace", "本地工作台", detail)],
    })
}

pub fn parse_windsurf_storage(v: &Value) -> Option<Fetched> {
    let rem = v
        .pointer("/planStatus/availablePromptCredits")
        .or_else(|| v.get("availablePromptCredits"))
        .or_else(|| v.get("remainingCredits"))
        .and_then(as_f64)?;
    let plan = v
        .pointer("/planStatus/planName")
        .or_else(|| v.get("planName"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| Some("Windsurf Pro".into()));
    Some(Fetched {
        plan,
        source: "Windsurf 本地状态".into(),
        windows: vec![QuotaWindow::credits(
            "credits",
            "剩余 Prompt 积分",
            format!("{rem:.0} 积分"),
        )],
    })
}
