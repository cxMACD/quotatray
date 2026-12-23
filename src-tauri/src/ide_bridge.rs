//! IDE Bottom Status Bar Companion Installer & Terminal Prompt Bridge (`15A`).
//!
//! 1. **1-Click VS Code / Cursor / Windsurf / Trae / Qoder Status Bar Companion**:
//!    Installs a zero-dependency pure-JS extension (`quotatray.quotatray-statusbar-1.4.0`) directly
//!    into the user's local IDE `extensions/` folder. Inside the editor, it polls QuotaTray's
//!    `<0.2ms` in-memory loopback endpoint (`http://127.0.0.1:19321/api/statusbar`) every 15s and
//!    renders live remaining quotas + burn velocity right in the bottom-right editor status bar!
//! 2. **PowerShell / Terminal Prompt Bridge**:
//!    Provides `quotatray status --prompt` (`<10ms`) and a ready-to-paste PowerShell `$PROFILE` snippet.

use crate::config::atomic_write;
use crate::model::{ProviderSnapshot, ProviderStatus};
use crate::tray::provider_representative;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::{Path, PathBuf};

const EXT_FOLDER_NAME: &str = "quotatray.quotatray-statusbar-1.4.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IdeStatusbarTarget {
    pub id: String,
    pub name: String,
    pub ext_dir: String,
    pub detected: bool,
    pub installed: bool,
}

fn candidate_ide_dirs(home: &Path) -> Vec<(&'static str, &'static str, PathBuf)> {
    vec![
        ("vscode", "VS Code", home.join(".vscode").join("extensions")),
        ("cursor", "Cursor", home.join(".cursor").join("extensions")),
        (
            "windsurf",
            "Windsurf",
            home.join(".codeium").join("windsurf").join("extensions"),
        ),
        (
            "trae-cn",
            "Trae CN",
            home.join(".trae-cn").join("extensions"),
        ),
        ("trae", "Trae", home.join(".trae").join("extensions")),
        (
            "qoder-cn",
            "Qoder CN",
            home.join(".qoder-cn").join("extensions"),
        ),
        ("qoder", "Qoder", home.join(".qoder").join("extensions")),
        (
            "antigravity",
            "Antigravity",
            home.join(".antigravity").join("extensions"),
        ),
    ]
}

pub fn list_ide_targets() -> Vec<IdeStatusbarTarget> {
    let Some(home) = dirs::home_dir() else {
        return Vec::new();
    };
    candidate_ide_dirs(&home)
        .into_iter()
        .filter_map(|(id, name, ext_root)| {
            let parent_exists = ext_root.parent().is_some_and(|p| p.exists());
            if !parent_exists && id != "vscode" && id != "cursor" {
                return None;
            }
            let installed = ext_root
                .join(EXT_FOLDER_NAME)
                .join("extension.js")
                .is_file();
            Some(IdeStatusbarTarget {
                id: id.into(),
                name: name.into(),
                ext_dir: ext_root.display().to_string(),
                detected: parent_exists,
                installed,
            })
        })
        .collect()
}

pub fn install_ide_statusbar(target_id: &str) -> Result<Vec<IdeStatusbarTarget>, String> {
    let home = dirs::home_dir().ok_or_else(|| "无法定位用户主目录".to_string())?;
    let exe_str = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "quotatray".into());

    let mut installed_any = false;
    for (id, _name, ext_root) in candidate_ide_dirs(&home) {
        let should_install = if target_id == "all" {
            ext_root.parent().is_some_and(|p| p.exists())
        } else {
            id == target_id
        };
        if !should_install {
            continue;
        }
        write_extension_bundle(&ext_root, &exe_str)?;
        installed_any = true;
    }

    if !installed_any {
        return Err(format!("未找到目标编辑器扩展目录: {target_id}"));
    }
    Ok(list_ide_targets())
}

fn write_extension_bundle(ext_root: &Path, exe_path: &str) -> Result<(), String> {
    // Remove older versions if any
    if let Ok(rd) = std::fs::read_dir(ext_root) {
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            if fname.starts_with("quotatray.quotatray-statusbar-") && fname != EXT_FOLDER_NAME {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }

    let dir = ext_root.join(EXT_FOLDER_NAME);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("创建扩展目录 {} 失败: {e}", dir.display()))?;

    let pkg_json = json!({
        "name": "quotatray-statusbar",
        "displayName": "QuotaTray Live AI Quota Status Bar",
        "description": "Displays real-time remaining AI quotas & burn velocity from local QuotaTray in the editor status bar.",
        "version": "1.4.0",
        "publisher": "quotatray",
        "engines": { "vscode": "^1.75.0" },
        "activationEvents": ["onStartupFinished", "*"],
        "main": "./extension.js",
        "contributes": {
            "commands": [
                {
                    "command": "quotatray.openPanel",
                    "title": "QuotaTray: Show AI Quota Control Tower"
                }
            ]
        }
    });

    let escaped_exe = exe_path.replace('\\', "\\\\").replace('"', "\\\"");
    let ext_js = format!(
        r#""use strict";
const vscode = require("vscode");
const net = require("net");
const cp = require("child_process");

const EXE_PATH = "{escaped_exe}";
let item = null;
let timer = null;

// Raw loopback TCP bypasses VS Code @vscode/proxy-agent / http.proxySupport="override" completely.
function fetchLoopbackStatus() {{
  return new Promise((resolve) => {{
    let settled = false;
    const finish = (val) => {{
      if (!settled) {{ settled = true; resolve(val); }}
    }};
    const sock = net.createConnection({{ host: "127.0.0.1", port: 19321 }}, () => {{
      sock.write("GET /api/statusbar HTTP/1.1\r\nHost: 127.0.0.1:19321\r\nConnection: close\r\n\r\n");
    }});
    sock.setTimeout(1200);
    const chunks = [];
    sock.on("data", (buf) => chunks.push(buf));
    sock.on("end", () => {{
      try {{
        const raw = Buffer.concat(chunks).toString("utf8");
        const idx = raw.indexOf("\r\n\r\n");
        if (idx < 0 || !raw.startsWith("HTTP/1.1 200")) {{ finish(null); return; }}
        finish(JSON.parse(raw.slice(idx + 4)));
      }} catch (_) {{
        finish(null);
      }}
    }});
    sock.on("error", () => finish(null));
    sock.on("timeout", () => {{ sock.destroy(); finish(null); }});
  }});
}}

async function refreshBar() {{
  if (!item) return;
  const data = await fetchLoopbackStatus();
  if (!data || !data.text) {{
    item.text = "$(pulse) QuotaTray";
    item.tooltip = "QuotaTray 未在后台运行 — 点击立即拉起本地额度控制塔";
    item.backgroundColor = undefined;
    item.show();
    return;
  }}
  item.text = "$(pulse) " + data.text;
  const md = new vscode.MarkdownString(data.markdown || "QuotaTray Live AI Quotas");
  md.isTrusted = false;
  item.tooltip = md;
  if (data.level === "critical") {{
    item.backgroundColor = new vscode.ThemeColor("statusBarItem.errorBackground");
  }} else if (data.level === "warn") {{
    item.backgroundColor = new vscode.ThemeColor("statusBarItem.warningBackground");
  }} else {{
    item.backgroundColor = undefined;
  }}
  item.show();
}}

function activate(context) {{
  item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 98);
  item.command = "quotatray.openPanel";
  context.subscriptions.push(item);

  const cmd = vscode.commands.registerCommand("quotatray.openPanel", () => {{
    try {{
      cp.spawn(EXE_PATH, [], {{ detached: true, stdio: "ignore" }}).unref();
    }} catch (_) {{}}
    setTimeout(refreshBar, 1200);
  }});
  context.subscriptions.push(cmd);

  refreshBar();
  timer = setInterval(refreshBar, 15000);
  context.subscriptions.push({{ dispose: () => clearInterval(timer) }});
  context.subscriptions.push(vscode.window.onDidChangeWindowState((s) => {{ if (s.focused) refreshBar(); }}));
}}

function deactivate() {{
  if (timer) clearInterval(timer);
}}

module.exports = {{ activate, deactivate }};
"#
    );

    atomic_write(
        &dir.join("package.json"),
        &(serde_json::to_string_pretty(&pkg_json).unwrap_or_default() + "\n"),
    )?;
    atomic_write(&dir.join("extension.js"), &ext_js)?;
    Ok(())
}

fn short_tag_for(id: &str, name: &str) -> String {
    match id {
        "antigravity" => "AG".into(),
        "chatgpt-web" => "GPT".into(),
        "claude" | "claude-web" => "Claude".into(),
        "codex" => "Codex".into(),
        "grok-web" => "Grok".into(),
        "muse-web" => "Muse".into(),
        "aliyun-coding" => "百炼".into(),
        "volcengine-coding" => "方舟".into(),
        "glm-coding" => "GLM".into(),
        "minimax-coding" => "MM".into(),
        "kimi-code" => "Kimi".into(),
        "cursor" => "Cursor".into(),
        "windsurf" => "WS".into(),
        "copilot" => "Copilot".into(),
        "gemini" => "Gemini".into(),
        "qoder" => "Qoder".into(),
        "trae" => "Trae".into(),
        "deepseek" => "DS".into(),
        "siliconflow" => "SF".into(),
        "openrouter" => "OR".into(),
        _ => name.chars().take(6).collect(),
    }
}

/// Builds the `<0.1ms` pre-serialized JSON payload served at `GET http://127.0.0.1:19321/api/statusbar`
/// and printed in compact form by `quotatray status --prompt`.
pub fn build_statusbar_payload(
    snaps: &[ProviderSnapshot],
    remaining_mode: bool,
    warn_pct: f64,
    crit_pct: f64,
) -> (String, String) {
    let mut segments: Vec<String> = Vec::new();
    let mut md_lines: Vec<String> = vec![
        "### QuotaTray · 实时 AI 额度控制塔".into(),
        "".into(),
    ];
    let mut worst_lv = "ok";

    for s in snaps {
        let tag = short_tag_for(&s.id, &s.name);
        match &s.status {
            ProviderStatus::Ok => {
                if let Some((used, _)) = provider_representative(&s.windows) {
                    if used >= crit_pct {
                        worst_lv = "critical";
                    } else if used >= warn_pct && worst_lv != "critical" {
                        worst_lv = "warn";
                    }
                    let shown = if remaining_mode {
                        (100.0 - used).clamp(0.0, 100.0).round() as i64
                    } else {
                        used.clamp(0.0, 100.0).round() as i64
                    };
                    if segments.len() < 4 {
                        if used >= 99.5 && remaining_mode {
                            segments.push(format!("{tag} 限流"));
                        } else {
                            segments.push(format!("{tag} {shown}%"));
                        }
                    }
                } else if let Some(det) = s.windows.first().and_then(|w| w.detail.as_deref())
                    && segments.len() < 4
                {
                    let compact: String = det.chars().take(10).collect();
                    segments.push(format!("{tag} {compact}"));
                }

                md_lines.push(format!("**{}** ({})", s.name, s.plan.as_deref().unwrap_or("在线")));
                for w in &s.windows {
                    if let Some(u) = w.used_percent {
                        let rem = (100.0 - u).clamp(0.0, 100.0);
                        let burn = w
                            .burn_rate_per_hour
                            .filter(|&b| b >= 0.4)
                            .map(|b| format!(" · `-{b:.1}%/h`"))
                            .unwrap_or_default();
                        md_lines.push(format!("- {}: 剩余 **{rem:.0}%** (已用 {u:.0}%){burn}", w.label));
                    } else if let Some(ref d) = w.detail {
                        md_lines.push(format!("- {}: **{d}**", w.label));
                    }
                }
                md_lines.push(String::new());
            }
            ProviderStatus::Error { message } => {
                if message.contains("过期") && segments.len() < 4 {
                    segments.push(format!("{tag} 过期"));
                }
                md_lines.push(format!("**{}**: ⚠ {}", s.name, message));
                md_lines.push(String::new());
            }
            ProviderStatus::NotConfigured { .. } => {}
        }
    }

    let bar_text = if segments.is_empty() {
        "QuotaTray 在线".to_string()
    } else {
        segments.join(" · ")
    };
    let payload = json!({
        "text": bar_text,
        "level": worst_lv,
        "markdown": md_lines.join("\n"),
    });
    (bar_text, payload.to_string())
}

pub fn powershell_prompt_snippet() -> String {
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "quotatray.exe".into());
    format!(
        r#"# 粘贴至 PowerShell $PROFILE 即可在终端提示符显示实时 AI 额度 (<10ms 零网络缓存直出)
function prompt {{
  $qt = & "{exe}" status --prompt 2>$null
  "[$qt] PS $($executionContext.SessionState.Path.CurrentLocation)> "
}}"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;

    #[test]
    fn builds_compact_statusbar_text_and_severity() {
        let snaps = vec![ProviderSnapshot {
            id: "antigravity".into(),
            name: "Antigravity".into(),
            category: "ide".into(),
            plan: Some("Google AI Ultra".into()),
            source: "rpc".into(),
            status: ProviderStatus::Ok,
            windows: vec![QuotaWindow::percent("Gemini:weekly", "周限 (Gemini)", 72.0)],
            fetched_at: 0,
            stale: false,
            stale_reason: None,
        }];
        let (txt, raw_json) = build_statusbar_payload(&snaps, true, 80.0, 95.0);
        assert_eq!(txt, "AG 28%");
        assert!(raw_json.contains("\"level\":\"ok\""));
    }
}
