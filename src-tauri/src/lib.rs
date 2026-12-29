mod advisor;
mod alerts;
mod app_icons;
mod cache;
mod config;
mod dpapi;
mod ide_bridge;
mod incidents;
mod mcp;
mod model;
mod project_analytics;
mod providers;
mod telemetry;
mod tray;
mod turbo_browser;
mod updater;
mod webhook;
mod win_desktop;
mod wsl;

use model::{ProviderSnapshot, ProviderStatus};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Position, Size, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_notification::NotificationExt;
use tokio::sync::{Mutex, Notify};

const TRAY_ID: &str = "main-tray";
const POPOVER_W: f64 = 412.0;
const POPOVER_H: f64 = 540.0;
const CAPSULE_W: f64 = 340.0;
const CAPSULE_H: f64 = 66.0;

struct AppState {
    ctx: providers::Ctx,
    snaps: Mutex<Vec<ProviderSnapshot>>,
    cache: Mutex<cache::StabilityCache>,
    alerts: Mutex<alerts::AlertTracker>,
    telemetry: Mutex<telemetry::TelemetryStore>,
    incidents: incidents::IncidentRadar,
    statusbar_json: Arc<std::sync::RwLock<String>>,
    wake: Notify,
    local_wake: Arc<Notify>,
    refreshing: Mutex<()>,
    pinned: AtomicBool,
    capsule_pos: std::sync::Mutex<Option<(i32, i32)>>,
    capsule_move_seq: AtomicI64,
    last_refresh_ms: AtomicI64,
    last_hide_ms: AtomicI64,
    last_headless_probe_ms: AtomicI64,
    fullscreen_hidden: AtomicBool,
}

#[tauri::command]
async fn get_snapshots(state: State<'_, Arc<AppState>>) -> Result<Vec<ProviderSnapshot>, String> {
    Ok(state.snaps.lock().await.clone())
}

#[tauri::command]
async fn refresh_now(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ProviderSnapshot>, String> {
    refresh(&app, state.inner(), true).await;
    Ok(state.snaps.lock().await.clone())
}

#[tauri::command]
async fn get_config() -> Result<config::Config, String> {
    tauri::async_runtime::spawn_blocking(config::load)
        .await
        .map_err(|e| format!("读取配置任务异常: {e}"))?
}

#[tauri::command]
async fn save_config(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    mut cfg: config::Config,
) -> Result<(), String> {
    if let Ok(guard) = state.capsule_pos.lock()
        && let Some((cx, cy)) = *guard
    {
        cfg.capsule_x = Some(cx);
        cfg.capsule_y = Some(cy);
    }
    let to_save = cfg.clone();
    tauri::async_runtime::spawn_blocking(move || config::save(&to_save))
        .await
        .map_err(|e| format!("保存配置任务异常: {e}"))??;
    state.pinned.store(cfg.pinned, Ordering::Relaxed);
    sync_autostart(&app, cfg.launch_at_login);
    sync_capsule_window(
        &app,
        cfg.show_capsule && !state.fullscreen_hidden.load(Ordering::Relaxed),
        cfg.capsule_x,
        cfg.capsule_y,
        cfg.capsule_click_through,
    );
    register_hotkey(&app, &cfg.hotkey);
    update_tray_menu(&app, cfg.is_en());
    let _ = app.emit("config-updated", &cfg);
    state.wake.notify_one();
    Ok(())
}

#[tauri::command]
async fn set_pinned(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    pinned: bool,
) -> Result<(), String> {
    state.pinned.store(pinned, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(true);
    }
    let updated = tauri::async_runtime::spawn_blocking(move || -> Option<config::Config> {
        let mut cfg = config::load().ok()?;
        cfg.pinned = pinned;
        let _ = config::save(&cfg);
        Some(cfg)
    })
    .await
    .ok()
    .flatten();
    if let Some(cfg) = updated {
        let _ = app.emit("config-updated", &cfg);
    }
    Ok(())
}

#[tauri::command]
fn toggle_popover_cmd(app: AppHandle, state: State<'_, Arc<AppState>>) {
    toggle_popover(&app, state.inner(), None);
}

#[tauri::command]
fn hide_popover(app: AppHandle, state: State<'_, Arc<AppState>>) {
    if let Some(w) = app.get_webview_window("main") {
        state.last_hide_ms.store(model::now_ms(), Ordering::Relaxed);
        let _ = w.hide();
    }
}

fn sync_autostart(app: &AppHandle, enabled: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    if enabled {
        let _ = mgr.enable();
    } else if mgr.is_enabled().unwrap_or(false) {
        let _ = mgr.disable();
    }
}

#[tauri::command]
async fn get_autostart(app: AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch()
        .is_enabled()
        .unwrap_or_else(|_| config::load().map(|c| c.launch_at_login).unwrap_or(true))
}

#[tauri::command]
async fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable().map_err(|e| format!("开启开机自启失败: {e}"))?;
    } else {
        mgr.disable().map_err(|e| format!("关闭开机自启失败: {e}"))?;
    }
    let actual = mgr.is_enabled().unwrap_or(enabled);
    if let Ok(mut cfg) = config::load() {
        cfg.launch_at_login = actual;
        let _ = config::save(&cfg);
        update_tray_menu(&app, cfg.is_en());
        let _ = app.emit("config-updated", &cfg);
    }
    Ok(actual)
}

#[tauri::command]
fn start_capsule_drag(app: AppHandle) {
    if let Some(w) = app.get_webview_window("capsule") {
        let _ = w.start_dragging();
    }
}

#[tauri::command]
fn resize_capsule(app: AppHandle, state: State<'_, Arc<AppState>>, width: f64, height: f64) -> String {
    if let Some(w) = app.get_webview_window("capsule") {
        let cw = width.clamp(10.0, 1400.0);
        let ch = height.clamp(10.0, 900.0);
        let _ = w.set_size(Size::Logical(LogicalSize::new(cw, ch)));

        // Keep the capsule fully inside the monitor work area when flipping horizontal <-> vertical near edges.
        if let Ok(pos) = w.outer_position()
            && let Some(mon) = w
                .current_monitor()
                .ok()
                .flatten()
                .or_else(|| w.primary_monitor().ok().flatten())
        {
            let area = mon.work_area();
            let scale = w.scale_factor().unwrap_or(mon.scale_factor());
            let pw = (cw * scale).round() as i32;
            let ph = (ch * scale).round() as i32;
            let max_x = (area.position.x + area.size.width as i32 - pw).max(area.position.x);
            let max_y = (area.position.y + area.size.height as i32 - ph).max(area.position.y);
            let nx = pos.x.clamp(area.position.x, max_x);
            let ny = pos.y.clamp(area.position.y, max_y);
            if (nx, ny) != (pos.x, pos.y) {
                let _ = w.set_position(Position::Physical(PhysicalPosition::new(nx, ny)));
                if let Ok(mut g) = state.capsule_pos.lock() {
                    *g = Some((nx, ny));
                }
            }
            return compute_capsule_edge_zone(nx, ny, pw, area.position.x, area.position.y, area.size.width as i32);
        }
    }
    "none".into()
}

fn compute_capsule_edge_zone(x: i32, y: i32, _pw: i32, ax: i32, ay: i32, _aw: i32) -> String {
    // Only snap on left/top anchors: right-edge shrinking detaches `x + new_width` from the right border
    // and causes an infinite expand/collapse loop ("mid-air empty sliver").
    if (x - ax).abs() <= 8 {
        "left".into()
    } else if (y - ay).abs() <= 8 {
        "top".into()
    } else {
        "none".into()
    }
}

#[tauri::command]
async fn get_ledger_report(
    state: State<'_, Arc<AppState>>,
) -> Result<telemetry::LedgerReport, String> {
    let snaps = state.snaps.lock().await.clone();
    let subs = config::load().map(|c| c.subscriptions).unwrap_or_default();
    let report = state
        .telemetry
        .lock()
        .await
        .build_ledger_report(&snaps, &subs, model::now_ms());
    Ok(report)
}

#[tauri::command]
async fn export_ledger_report(
    state: State<'_, Arc<AppState>>,
    format: String,
) -> Result<String, String> {
    let snaps = state.snaps.lock().await.clone();
    let subs = config::load().map(|c| c.subscriptions).unwrap_or_default();
    let report = state
        .telemetry
        .lock()
        .await
        .build_ledger_report(&snaps, &subs, model::now_ms());
    let fmt = format.trim().to_ascii_lowercase();
    let date = chrono::Local::now().format("%Y-%m-%d");
    let out_dir = dirs::download_dir().unwrap_or_else(config::app_home_dir);
    let _ = std::fs::create_dir_all(&out_dir);
    let (ext, content) = if fmt == "json" {
        (
            "json",
            serde_json::to_string_pretty(&report)
                .map_err(|e| format!("序列化账单 JSON 失败: {e}"))?,
        )
    } else {
        ("csv", telemetry::ledger_to_csv(&report))
    };
    let path = out_dir.join(format!("QuotaTray-Ledger-{date}.{ext}"));
    config::atomic_write(&path, &content)?;
    Ok(path.display().to_string())
}

#[tauri::command]
async fn test_webhook(state: State<'_, Arc<AppState>>, url: String) -> Result<(), String> {
    let is_en = config::load().map(|c| c.is_en()).unwrap_or(false);
    let (title, body) = if is_en {
        (
            "Webhook Connected",
            "QuotaTray remote rate-limit & recovery push is active.",
        )
    } else {
        (
            "远程告警通道已连通",
            "QuotaTray 挂机限流与回血解封推送测试成功！",
        )
    };
    webhook::push_webhook(&state.ctx.http, &url, title, body).await
}

#[tauri::command]
async fn set_capsule_click_through(
    app: AppHandle,
    enabled: bool,
) -> Result<bool, String> {
    if let Some(w) = app.get_webview_window("capsule") {
        win_desktop::set_window_click_through(&w, enabled);
    }
    if let Ok(mut cfg) = config::load() {
        cfg.capsule_click_through = enabled;
        let _ = config::save(&cfg);
        update_tray_menu(&app, cfg.is_en());
        let _ = app.emit("config-updated", &cfg);
    }
    Ok(enabled)
}

#[tauri::command]
async fn get_project_analytics(
    state: State<'_, Arc<AppState>>,
) -> Result<project_analytics::ProjectAnalyticsReport, String> {
    let home = state.ctx.home.clone();
    tauri::async_runtime::spawn_blocking(move || project_analytics::analyze_local_projects(&home))
        .await
        .map_err(|e| format!("分析本地项目消耗任务异常: {e}"))
}

#[tauri::command]
async fn get_upstream_incidents(
    state: State<'_, Arc<AppState>>,
) -> Result<std::collections::HashMap<String, incidents::UpstreamIncident>, String> {
    let enabled = config::load().map(|c| c.enabled_apps).unwrap_or_default();
    Ok(state
        .incidents
        .check_active_incidents(&state.ctx.http, &enabled)
        .await)
}

#[tauri::command]
async fn get_wsl_environments() -> Result<Vec<wsl::WslHome>, String> {
    tauri::async_runtime::spawn_blocking(wsl::discover_wsl_homes)
        .await
        .map_err(|e| format!("扫描 WSL2 子系统异常: {e}"))
}

#[tauri::command]
async fn get_ide_statusbar_targets() -> Result<Vec<ide_bridge::IdeStatusbarTarget>, String> {
    tauri::async_runtime::spawn_blocking(ide_bridge::list_ide_targets)
        .await
        .map_err(|e| format!("读取编辑器扩展目录异常: {e}"))
}

#[tauri::command]
async fn install_ide_statusbar(
    target_id: String,
) -> Result<Vec<ide_bridge::IdeStatusbarTarget>, String> {
    tauri::async_runtime::spawn_blocking(move || ide_bridge::install_ide_statusbar(&target_id))
        .await
        .map_err(|e| format!("安装编辑器状态栏伴侣异常: {e}"))?
}

#[tauri::command]
fn get_powershell_prompt_snippet() -> String {
    ide_bridge::powershell_prompt_snippet()
}

#[tauri::command]
async fn get_local_app_icons() -> std::collections::HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(app_icons::get_cached_icons)
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn config_path() -> String {
    config::config_path().display().to_string()
}

#[tauri::command]
async fn check_update(state: State<'_, Arc<AppState>>) -> Result<updater::UpdateInfo, String> {
    updater::check_for_update(&state.ctx.http).await
}

#[tauri::command]
async fn install_update(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
) -> Result<String, String> {
    updater::download_and_apply_update(&app, &state.ctx.http).await
}

/// Lists local browsers available for interactive web login (ego / Turbo / Chrome / Edge / system default).
#[tauri::command]
async fn list_login_browsers() -> Result<Vec<turbo_browser::LoginBrowserOption>, String> {
    tauri::async_runtime::spawn_blocking(turbo_browser::list_available_login_browsers)
        .await
        .map_err(|e| format!("检测本机浏览器异常: {e}"))
}

/// Opens the target platform's login/usage page directly in the **user-chosen** browser's
/// default profile (never auto-launches Turbo or creates an automated WebviewWindow!).
#[tauri::command]
async fn open_web_login(provider_id: String, browser_id: String) -> Result<String, String> {
    let Some((_title, target_url)) = providers::web_agents::login_url_for(&provider_id) else {
        return Err(format!("不支持的网页平台: {provider_id}"));
    };
    let url = target_url.to_string();
    tauri::async_runtime::spawn_blocking(move || {
        turbo_browser::open_url_in_browser(&url, &browser_id)
    })
    .await
    .map_err(|e| format!("启动浏览器异常: {e}"))?
}

/// Zero-window silent sync: reads existing logged-in cookies directly from the user's main
/// Turbo Browser profile in the background without opening any browser tab or window!
#[tauri::command]
async fn sync_turbo_silent(
    state: State<'_, Arc<AppState>>,
    provider_id: Option<String>,
) -> Result<usize, String> {
    let targets = match provider_id {
        Some(pid) => vec![pid],
        None => config::load()
            .map(|c| c.enabled_apps)
            .unwrap_or_default(),
    };
    turbo_browser::sync_headless_from_existing_turbo(
        &state.ctx.http,
        &targets,
        &state.local_wake,
    )
    .await
}

#[tauri::command]
async fn open_turbo_extension_dir() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(turbo_browser::open_turbo_extension_setup)
        .await
        .map_err(|e| format!("打开 Turbo 扩展目录异常: {e}"))?
}

#[tauri::command]
async fn get_advisor_tips(state: State<'_, Arc<AppState>>) -> Result<Vec<advisor::AdvisorTip>, String> {
    let snaps = state.snaps.lock().await.clone();
    let warn = config::load().map(|c| c.warn_percent).unwrap_or(80.0);
    Ok(advisor::evaluate_tips(&snaps, warn, model::now_ms()))
}

#[tauri::command]
async fn scan_local_ai_environment() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(turbo_browser::scan_local_ai_environment)
        .await
        .map_err(|e| format!("智能扫描本机 AI 环境异常: {e}"))
}

#[tauri::command]
async fn get_mcp_hosts_status() -> Result<Vec<mcp::McpHostStatus>, String> {
    tauri::async_runtime::spawn_blocking(mcp::list_mcp_hosts)
        .await
        .map_err(|e| format!("读取 MCP 宿主状态异常: {e}"))
}

#[tauri::command]
async fn register_mcp_host(host_id: String) -> Result<Vec<mcp::McpHostStatus>, String> {
    tauri::async_runtime::spawn_blocking(move || mcp::register_mcp_host(&host_id))
        .await
        .map_err(|e| format!("注册 MCP 宿主任务异常: {e}"))?
}

async fn refresh(app: &AppHandle, state: &Arc<AppState>, force_manual: bool) {
    let _guard = state.refreshing.lock().await;
    let (cfg, cfg_err) = match config::load() {
        Ok(c) => (c, None),
        Err(e) => (config::Config::default(), Some(e)),
    };

    let mut snaps = {
        let mut cache_guard = state.cache.lock().await;
        providers::fetch_all(&state.ctx, &cfg, &mut cache_guard, force_manual).await
    };
    state
        .telemetry
        .lock()
        .await
        .record_and_enrich(&mut snaps, model::now_ms());

    if let Some(message) = cfg_err {
        snaps.insert(
            0,
            ProviderSnapshot {
                id: "config".into(),
                name: "配置文件".into(),
                category: "cli".into(),
                plan: None,
                source: config::config_path().display().to_string(),
                status: ProviderStatus::Error { message },
                windows: vec![],
                fetched_at: model::now_ms(),
                stale: false,
                stale_reason: None,
            },
        );
    }

    let is_en = cfg.is_en();
    let top_repo = if cfg.burn_spike_alert
        && snaps.iter().any(|s| {
            s.status == ProviderStatus::Ok
                && s.windows.iter().any(|w| {
                    w.burn_rate_per_hour
                        .is_some_and(|r| r >= if w.window_seconds.unwrap_or(0) >= 86_400 { 6.0 } else { 18.0 })
                })
        }) {
        project_analytics::analyze_local_projects(&state.ctx.home)
            .top_projects
            .first()
            .map(|p| p.project_name.clone())
    } else {
        None
    };
    let alert_opts = alerts::AlertOptions {
        warn: cfg.warn_percent,
        critical: cfg.critical_percent,
        is_en,
        notify_recovery: cfg.notify_on_recovery,
        burn_spike_alert: cfg.burn_spike_alert,
        harvest_alarm_hours: cfg.harvest_alarm_hours,
        harvest_alarm_min_remaining: cfg.harvest_alarm_min_remaining,
        top_project_hint: top_repo,
    };
    let fired = state
        .alerts
        .lock()
        .await
        .evaluate_localized(&snaps, &alert_opts);
    let hook_url = cfg
        .webhook_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_string);
    for a in fired {
        if let Err(e) = app
            .notification()
            .builder()
            .title(&a.title)
            .body(&a.body)
            .show()
        {
            eprintln!("notification failed: {e}");
        }
        if a.push_remote
            && let Some(ref url) = hook_url
        {
            let http = state.ctx.http.clone();
            let u = url.clone();
            let t = a.title.clone();
            let b = a.body.clone();
            tauri::async_runtime::spawn(async move {
                let _ = webhook::push_webhook(&http, &u, &t, &b).await;
            });
        }
    }

    update_tray(app, &snaps, cfg.warn_percent, cfg.critical_percent, is_en);
    if let Ok(mut g) = state.statusbar_json.write() {
        let (_, sb_json) = ide_bridge::build_statusbar_payload(
            &snaps,
            cfg.display_mode != "used",
            cfg.warn_percent,
            cfg.critical_percent,
        );
        *g = sb_json;
    }
    let tips = advisor::evaluate_tips(&snaps, cfg.warn_percent, model::now_ms());
    state
        .last_refresh_ms
        .store(model::now_ms(), Ordering::Relaxed);
    *state.snaps.lock().await = snaps.clone();
    let _ = app.emit("quota-updated", &snaps);
    let _ = app.emit("advisor-updated", &tips);

    // Non-blocking 5m-cached Upstream Official Service Status Radar (`14A`)
    {
        let inc_app = app.clone();
        let inc_st = state.clone();
        let inc_enabled = cfg.enabled_apps.clone();
        tauri::async_runtime::spawn(async move {
            let active_inc = inc_st
                .incidents
                .check_active_incidents(&inc_st.ctx.http, &inc_enabled)
                .await;
            let _ = inc_app.emit("incidents-updated", &active_inc);
        });
    }

    // Automatically & silently pull any stale/missing web provider quotas from existing Turbo Browser
    // cookies in the background (`0` windows opened on user's screen!).
    let now = model::now_ms();
    let last_probe = state.last_headless_probe_ms.load(Ordering::Relaxed);
    let min_gap_ms = if force_manual {
        5_000
    } else {
        (cfg.poll_minutes.max(10) as i64) * 60_000
    };
    if now - last_probe >= min_gap_ms {
        let stored = providers::web_agents::load_all_stored();
        let max_cache_age_ms = (cfg.poll_minutes.max(5) as i64) * 60_000;
        let targets: Vec<String> = cfg
            .enabled_apps
            .iter()
            .filter(|id| {
                matches!(
                    id.as_str(),
                    "chatgpt-web" | "claude-web" | "grok-web" | "muse-web" | "aliyun-coding" | "volcengine-coding"
                ) && !cfg.disabled.contains(id)
            })
            .filter(|id| {
                force_manual
                    || stored
                        .get(*id)
                        .is_none_or(|entry| now - entry.saved_at_ms >= max_cache_age_ms)
            })
            .cloned()
            .collect();

        if !targets.is_empty() {
            state.last_headless_probe_ms.store(now, Ordering::Relaxed);
            let http = state.ctx.http.clone();
            let lw = state.local_wake.clone();
            tauri::async_runtime::spawn(async move {
                let _ = turbo_browser::sync_headless_from_existing_turbo(&http, &targets, &lw).await;
            });
        }
    }
}

/// Fast-tier local-only refresh (`< 2 ms`, zero network I/O) triggered when watched local files change.
async fn refresh_local(app: &AppHandle, state: &Arc<AppState>) {
    let _guard = state.refreshing.lock().await;
    let cfg = config::load().unwrap_or_default();
    let prev = state.snaps.lock().await.clone();
    let mut snaps = {
        let mut cache_guard = state.cache.lock().await;
        providers::fetch_local_fast(&state.ctx, &cfg, &mut cache_guard, &prev).await
    };
    state
        .telemetry
        .lock()
        .await
        .record_and_enrich(&mut snaps, model::now_ms());
    let is_en = cfg.is_en();
    let top_repo = if cfg.burn_spike_alert
        && snaps.iter().any(|s| {
            s.status == ProviderStatus::Ok
                && s.windows.iter().any(|w| {
                    w.burn_rate_per_hour
                        .is_some_and(|r| r >= if w.window_seconds.unwrap_or(0) >= 86_400 { 6.0 } else { 18.0 })
                })
        }) {
        project_analytics::analyze_local_projects(&state.ctx.home)
            .top_projects
            .first()
            .map(|p| p.project_name.clone())
    } else {
        None
    };
    let alert_opts = alerts::AlertOptions {
        warn: cfg.warn_percent,
        critical: cfg.critical_percent,
        is_en,
        notify_recovery: cfg.notify_on_recovery,
        burn_spike_alert: cfg.burn_spike_alert,
        harvest_alarm_hours: cfg.harvest_alarm_hours,
        harvest_alarm_min_remaining: cfg.harvest_alarm_min_remaining,
        top_project_hint: top_repo,
    };
    let fired = state
        .alerts
        .lock()
        .await
        .evaluate_localized(&snaps, &alert_opts);
    let hook_url = cfg
        .webhook_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_string);
    for a in fired {
        let _ = app
            .notification()
            .builder()
            .title(&a.title)
            .body(&a.body)
            .show();
        if a.push_remote
            && let Some(ref url) = hook_url
        {
            let http = state.ctx.http.clone();
            let u = url.clone();
            let t = a.title.clone();
            let b = a.body.clone();
            tauri::async_runtime::spawn(async move {
                let _ = webhook::push_webhook(&http, &u, &t, &b).await;
            });
        }
    }
    update_tray(app, &snaps, cfg.warn_percent, cfg.critical_percent, is_en);
    if let Ok(mut g) = state.statusbar_json.write() {
        let (_, sb_json) = ide_bridge::build_statusbar_payload(
            &snaps,
            cfg.display_mode != "used",
            cfg.warn_percent,
            cfg.critical_percent,
        );
        *g = sb_json;
    }
    let tips = advisor::evaluate_tips(&snaps, cfg.warn_percent, model::now_ms());
    *state.snaps.lock().await = snaps.clone();
    let _ = app.emit("quota-updated", &snaps);
    let _ = app.emit("advisor-updated", &tips);
}

fn update_tray(
    app: &AppHandle,
    snaps: &[ProviderSnapshot],
    warn: f64,
    critical: f64,
    is_en: bool,
) {
    let Some(t) = app.tray_by_id(TRAY_ID) else { return };
    let top = tray::tightest(snaps).map(|(p, _)| p);
    let icon = Image::new_owned(
        tray::render_icon(top, warn, critical),
        tray::ICON_SIZE,
        tray::ICON_SIZE,
    );
    let _ = t.set_icon(Some(icon));
    let _ = t.set_tooltip(Some(tray::tooltip_localized(snaps, is_en)));
}

/// Self-healing window getter: if WebView2 was ever reclaimed after days of uptime, rebuilds it on demand.
fn ensure_main_window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window("main") {
        win_desktop::apply_frameless_transparent_style(&w);
        return Some(w);
    }
    let built = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("QuotaTray")
        .inner_size(POPOVER_W, POPOVER_H)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()
        .ok();
    if let Some(ref w) = built {
        win_desktop::apply_frameless_transparent_style(w);
    }
    built
}

fn is_point_on_any_monitor(w: &WebviewWindow, x: i32, y: i32) -> bool {
    let Ok(mons) = w.available_monitors() else {
        return true;
    };
    if mons.is_empty() {
        return true;
    }
    let probe_x = x + 28;
    let probe_y = y + 24;
    mons.into_iter().any(|m| {
        let a = m.work_area();
        let right = a.position.x + a.size.width as i32;
        let bottom = a.position.y + a.size.height as i32;
        probe_x >= a.position.x && probe_x <= right && probe_y >= a.position.y && probe_y <= bottom
    })
}

fn sync_capsule_window(
    app: &AppHandle,
    show: bool,
    saved_x: Option<i32>,
    saved_y: Option<i32>,
    click_through: bool,
) {
    if show {
        if let Some(existing) = app.get_webview_window("capsule") {
            win_desktop::apply_frameless_transparent_style(&existing);
            win_desktop::set_window_click_through(&existing, click_through);
            // Never teleport an already-existing dragged capsule unless its monitor was unplugged!
            if let Ok(pos) = existing.outer_position()
                && !is_point_on_any_monitor(&existing, pos.x, pos.y)
            {
                position_capsule_top_right(&existing);
            }
            let _ = existing.show();
            return;
        }

        if let Ok(w) = WebviewWindowBuilder::new(
            app,
            "capsule",
            WebviewUrl::App("index.html?view=capsule".into()),
        )
        .title("QuotaTray Capsule")
        .inner_size(CAPSULE_W, CAPSULE_H)
        .min_inner_size(10.0, 10.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .background_color(tauri::window::Color(0, 0, 0, 0))
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()
        {
            win_desktop::apply_frameless_transparent_style(&w);
            win_desktop::set_window_click_through(&w, click_through);
            if let (Some(sx), Some(sy)) = (saved_x, saved_y)
                && is_point_on_any_monitor(&w, sx, sy)
            {
                let _ = w.set_position(Position::Physical(PhysicalPosition::new(sx, sy)));
            } else {
                position_capsule_top_right(&w);
            }
            let _ = w.show();
        }
    } else if let Some(w) = app.get_webview_window("capsule") {
        let _ = w.hide();
    }
}

fn position_capsule_top_right(w: &WebviewWindow) {
    if let Ok(Some(mon)) = w.primary_monitor() {
        let area = mon.work_area();
        let scale = w.scale_factor().unwrap_or(mon.scale_factor());
        let pw = (CAPSULE_W * scale).round() as i32;
        let x = area.position.x + area.size.width as i32 - pw - 20;
        let y = area.position.y + 16;
        let _ = w.set_position(Position::Physical(PhysicalPosition::new(x, y)));
    }
}

fn position_popover(w: &WebviewWindow, anchor: Option<PhysicalPosition<f64>>) {
    let monitor = anchor
        .and_then(|pos| w.monitor_from_point(pos.x, pos.y).ok().flatten())
        .or_else(|| w.current_monitor().ok().flatten())
        .or_else(|| w.primary_monitor().ok().flatten());

    let Some(mon) = monitor else { return };
    let area = mon.work_area();
    let scale = mon.scale_factor();
    let win_w = (POPOVER_W * scale).round() as i32;
    let win_h = (POPOVER_H * scale).round() as i32;
    let margin = (10.0 * scale).round() as i32;

    let min_x = area.position.x + margin;
    let max_x = (area.position.x + area.size.width as i32 - win_w - margin).max(min_x);
    let min_y = area.position.y + margin;
    let max_y = (area.position.y + area.size.height as i32 - win_h - margin).max(min_y);

    let (x, y) = match anchor {
        Some(pt) => {
            let cx = (pt.x.round() as i32 - win_w / 2).clamp(min_x, max_x);
            let mid_y = area.position.y + (area.size.height as i32) / 2;
            // Top menu bar (macOS or top-docked Windows taskbar) -> drop down below anchor;
            // Bottom taskbar (standard Windows tray) -> pop up above anchor.
            let raw_y = if (pt.y.round() as i32) < mid_y {
                pt.y.round() as i32 + margin
            } else {
                pt.y.round() as i32 - win_h - margin
            };
            let cy = raw_y.clamp(min_y, max_y);
            (cx, cy)
        }
        None => (max_x, max_y),
    };
    let _ = w.set_position(Position::Physical(PhysicalPosition::new(x, y)));
}

fn show_popover(app: &AppHandle, state: &Arc<AppState>, anchor: Option<PhysicalPosition<f64>>) {
    let Some(w) = ensure_main_window(app) else { return };
    position_popover(&w, anchor);
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_always_on_top(true);
    let _ = w.set_focus();
    // If snapshot is older than 30s, trigger a silent background refresh immediately.
    if model::now_ms() - state.last_refresh_ms.load(Ordering::Relaxed) > 30_000 {
        state.wake.notify_one();
    }
}

fn toggle_popover(app: &AppHandle, state: &Arc<AppState>, anchor: Option<PhysicalPosition<f64>>) {
    let Some(w) = ensure_main_window(app) else { return };
    if w.is_visible().unwrap_or(false) {
        state.last_hide_ms.store(model::now_ms(), Ordering::Relaxed);
        let _ = w.hide();
    } else {
        // Ignore re-open if blur just hid the window <180ms ago when clicking the tray icon itself.
        if anchor.is_some() && model::now_ms() - state.last_hide_ms.load(Ordering::Relaxed) < 180 {
            return;
        }
        show_popover(app, state, anchor);
    }
}

fn register_hotkey(app: &AppHandle, shortcut_str: &str) {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();
    let clean = shortcut_str.trim();
    if clean.is_empty() {
        return;
    }
    let _ = gs.on_shortcut(clean, |app, _scut, ev| {
        if ev.state == ShortcutState::Pressed {
            let st = app.state::<Arc<AppState>>();
            toggle_popover(app, st.inner(), None);
        }
    });
}

fn build_tray_menu(app: &AppHandle, is_en: bool) -> tauri::Result<Menu<tauri::Wry>> {
    use tauri_plugin_autostart::ManagerExt;
    let cur_cfg = config::load().unwrap_or_default();
    let auto_on = app
        .autolaunch()
        .is_enabled()
        .unwrap_or(cur_cfg.launch_at_login);
    let ct_on = cur_cfg.capsule_click_through;
    let silent_upd_on = cur_cfg.auto_update_mode == "silent";
    let (open_lbl, cap_lbl, min_lbl, ct_lbl, upd_lbl, auto_lbl, ref_lbl, quit_lbl) = if is_en {
        (
            "Show Quota Panel (Alt+Q)",
            "Toggle Desktop Dock Strip",
            "Minimize / Restore Dock Strip",
            if ct_on {
                "✓ Click-Through HUD Lock (Enabled)"
            } else {
                "Enable Click-Through HUD Lock"
            },
            if silent_upd_on {
                "✓ Auto Silent Update (Enabled)"
            } else {
                "Enable Auto Silent Update"
            },
            if auto_on {
                "✓ Launch at Login (Enabled)"
            } else {
                "Enable Launch at Login"
            },
            "Refresh Quotas Now",
            "Quit QuotaTray",
        )
    } else {
        (
            "显示额度面板 (Alt+Q)",
            "显示 / 隐藏桌面胶囊条",
            "最小化 / 展开桌面胶囊条",
            if ct_on {
                "✓ 鼠标穿透锁定 HUD（已开启）"
            } else {
                "开启鼠标穿透锁定 HUD"
            },
            if silent_upd_on {
                "✓ 自动静默热更新（已开启）"
            } else {
                "开启自动静默热更新"
            },
            if auto_on {
                "✓ 开机自动启动（已开启）"
            } else {
                "开启开机自动启动"
            },
            "立即同步额度",
            "退出 QuotaTray",
        )
    };
    let open = MenuItem::with_id(app, "open", open_lbl, true, None::<&str>)?;
    let capsule = MenuItem::with_id(app, "capsule", cap_lbl, true, None::<&str>)?;
    let cap_min = MenuItem::with_id(app, "capsule_min", min_lbl, true, None::<&str>)?;
    let ct_item = MenuItem::with_id(app, "click_through", ct_lbl, true, None::<&str>)?;
    let upd_item = MenuItem::with_id(app, "auto_update", upd_lbl, true, None::<&str>)?;
    let autostart_item = MenuItem::with_id(app, "autostart", auto_lbl, true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", ref_lbl, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", quit_lbl, true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &open,
            &capsule,
            &cap_min,
            &ct_item,
            &upd_item,
            &autostart_item,
            &refresh_item,
            &sep,
            &quit,
        ],
    )
}

fn update_tray_menu(app: &AppHandle, is_en: bool) {
    if let Some(t) = app.tray_by_id(TRAY_ID)
        && let Ok(menu) = build_tray_menu(app, is_en)
    {
        let _ = t.set_menu(Some(menu));
    }
}

fn build_tray(app: &AppHandle, is_en: bool) -> tauri::Result<()> {
    let menu = build_tray_menu(app, is_en)?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(Image::new_owned(
            tray::render_icon(None, 80.0, 95.0),
            tray::ICON_SIZE,
            tray::ICON_SIZE,
        ))
        .tooltip(if is_en {
            "QuotaTray · Local AI Quota Monitor"
        } else {
            "QuotaTray · 本地额度监控"
        })
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" => {
                let st = app.state::<Arc<AppState>>();
                show_popover(app, st.inner(), None);
            }
            "capsule" => {
                if let Ok(mut cfg) = config::load() {
                    cfg.show_capsule = !cfg.show_capsule;
                    let _ = config::save(&cfg);
                    sync_capsule_window(
                        app,
                        cfg.show_capsule,
                        cfg.capsule_x,
                        cfg.capsule_y,
                        cfg.capsule_click_through,
                    );
                    let _ = app.emit("config-updated", &cfg);
                }
            }
            "capsule_min" => {
                if let Ok(mut cfg) = config::load() {
                    cfg.show_capsule = true;
                    cfg.capsule_minimized = !cfg.capsule_minimized;
                    let _ = config::save(&cfg);
                    sync_capsule_window(
                        app,
                        true,
                        cfg.capsule_x,
                        cfg.capsule_y,
                        cfg.capsule_click_through,
                    );
                    let _ = app.emit("config-updated", &cfg);
                }
            }
            "click_through" => {
                if let Ok(mut cfg) = config::load() {
                    cfg.capsule_click_through = !cfg.capsule_click_through;
                    if let Some(w) = app.get_webview_window("capsule") {
                        win_desktop::set_window_click_through(&w, cfg.capsule_click_through);
                    }
                    let _ = config::save(&cfg);
                    update_tray_menu(app, cfg.is_en());
                    let _ = app.emit("config-updated", &cfg);
                }
            }
            "auto_update" => {
                if let Ok(mut cfg) = config::load() {
                    cfg.auto_update_mode = if cfg.auto_update_mode == "silent" {
                        "notify".into()
                    } else {
                        "silent".into()
                    };
                    let _ = config::save(&cfg);
                    update_tray_menu(app, cfg.is_en());
                    let _ = app.emit("config-updated", &cfg);
                }
            }
            "autostart" => {
                if let Ok(mut cfg) = config::load() {
                    cfg.launch_at_login = !cfg.launch_at_login;
                    sync_autostart(app, cfg.launch_at_login);
                    let _ = config::save(&cfg);
                    update_tray_menu(app, cfg.is_en());
                    let _ = app.emit("config-updated", &cfg);
                }
            }
            "refresh" => app.state::<Arc<AppState>>().wake.notify_one(),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = ev
            {
                let app = tray.app_handle();
                let st = app.state::<Arc<AppState>>();
                toggle_popover(app, st.inner(), Some(position));
            }
        })
        .build(app)?;
    Ok(())
}

/// Zero-handle local file mtime watcher: checks Antigravity, Claude statusLine, and Codex tail files
/// every 1.5s without holding persistent directory handles on Windows.
async fn watch_local_quota_files(home: std::path::PathBuf, wake: Arc<AppState>) {
    let mut last_stamp: Option<SystemTime> = None;
    loop {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        let newest = tokio::task::spawn_blocking({
            let h = home.clone();
            move || {
                let mut candidates = providers::antigravity::candidate_snapshot_paths(&h);
                candidates.push(config::claude_statusline_cache_path());
                candidates.push(providers::web_agents::web_quotas_path());
                if let Some(codex_f) =
                    providers::codex::newest_session_file(&h.join(".codex").join("sessions"))
                {
                    candidates.push(codex_f);
                }
                candidates.push(h.join(".qoder-cn").join(".qoder-app-status.json"));
                candidates.push(h.join(".qoder").join(".qoder-app-status.json"));
                candidates.push(h.join(".zcode").join("v2").join("coding-plan-cache.json"));
                if let Some(roaming) = dirs::config_dir() {
                    candidates.push(roaming.join("Trae CN").join("User").join("globalStorage").join("storage.json"));
                    candidates.push(roaming.join("Trae").join("User").join("globalStorage").join("storage.json"));
                }
                candidates
                    .into_iter()
                    .filter_map(|p| std::fs::metadata(p).ok()?.modified().ok())
                    .max()
            }
        })
        .await
        .ok()
        .flatten();

        if let Some(ts) = newest {
            if last_stamp.is_some_and(|prev| ts > prev) {
                wake.local_wake.notify_one();
            }
            last_stamp = Some(ts);
        }
    }
}

fn cli_status(json: bool, fast_local: bool, prompt_mode: bool) -> i32 {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let cfg = match config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut cache = cache::StabilityCache::load_from_disk();
    let ctx = providers::Ctx::new();
    let snaps = if fast_local || prompt_mode {
        rt.block_on(providers::fetch_local_fast(&ctx, &cfg, &mut cache, &[]))
    } else {
        rt.block_on(async {
            let stored = providers::web_agents::load_all_stored();
            let now = model::now_ms();
            let stale_or_missing_web: Vec<String> = cfg
                .enabled_apps
                .iter()
                .filter(|id| {
                    matches!(
                        id.as_str(),
                        "chatgpt-web" | "claude-web" | "grok-web" | "muse-web" | "aliyun-coding" | "volcengine-coding"
                    ) && stored
                        .get(*id)
                        .is_none_or(|entry| now - entry.saved_at_ms >= 300_000)
                })
                .cloned()
                .collect();
            if !stale_or_missing_web.is_empty() {
                let dummy_wake = Arc::new(Notify::new());
                let _ = turbo_browser::sync_headless_from_existing_turbo(
                    &ctx.http,
                    &stale_or_missing_web,
                    &dummy_wake,
                )
                .await;
            }
            providers::fetch_all(&ctx, &cfg, &mut cache, true).await
        })
    };
    if prompt_mode {
        let (bar_text, _) = ide_bridge::build_statusbar_payload(
            &snaps,
            cfg.display_mode != "used",
            cfg.warn_percent,
            cfg.critical_percent,
        );
        println!("{bar_text}");
        return 0;
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&snaps).unwrap_or_default()
        );
        return 0;
    }
    for s in &snaps {
        match &s.status {
            ProviderStatus::Ok => {
                let plan = s
                    .plan
                    .as_ref()
                    .map(|p| format!(" · {p}"))
                    .unwrap_or_default();
                let stale = if s.stale { " [缓存]" } else { "" };
                println!("[OK]{stale}   {}{plan}  ({})", s.name, s.source);
                for w in &s.windows {
                    let pct = w
                        .used_percent
                        .map(|p| format!("{p:5.1}%"))
                        .unwrap_or_else(|| "     -".into());
                    println!(
                        "       {pct}  {}  {}",
                        w.label,
                        w.detail.clone().unwrap_or_default()
                    );
                }
            }
            ProviderStatus::NotConfigured { hint } => println!("[--]   {}: {hint}", s.name),
            ProviderStatus::Error { message } => println!("[ERR]  {}: {message}", s.name),
        }
    }
    0
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("status") => std::process::exit(cli_status(
            args.iter().any(|a| a == "--json"),
            args.iter().any(|a| a == "--fast"),
            args.iter().any(|a| a == "--prompt"),
        )),
        Some("mcp") => std::process::exit(mcp::run_stdio_server()),
        Some("statusline") => std::process::exit(providers::claude::ingest_statusline_stdin()),
        Some("--version" | "-V") => {
            println!("QuotaTray v{}", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        Some("--help" | "-h") => {
            println!("QuotaTray v{}\n用法:\n  quotatray                                 启动托盘监控器\n  quotatray status [--fast] [--json|--prompt] 终端输出额度 (--prompt 输出紧凑状态栏文本)\n  quotatray mcp                             启动本地只读 MCP Server (stdio JSON-RPC 2.0)\n  quotatray statusline                      接收 Claude Code statusLine stdin JSON", env!("CARGO_PKG_VERSION"));
            std::process::exit(0);
        }
        _ => {}
    }

    let initial_cfg = config::load().unwrap_or_default();
    let initial_cap_pos = initial_cfg.capsule_x.zip(initial_cfg.capsule_y);
    let disk_cache = cache::StabilityCache::load_from_disk();
    let initial_snaps: Vec<ProviderSnapshot> = disk_cache
        .initial_snapshots()
        .into_iter()
        .filter(|s| {
            (s.id.starts_with("account:")
                || (initial_cfg.auto_discover && s.id.starts_with("ccswitch:"))
                || initial_cfg.enabled_apps.iter().any(|e| e == &s.id))
                && !initial_cfg.disabled.iter().any(|d| d == &s.id)
        })
        .collect();

    let (_, initial_sb_json) = ide_bridge::build_statusbar_payload(
        &initial_snaps,
        initial_cfg.display_mode != "used",
        initial_cfg.warn_percent,
        initial_cfg.critical_percent,
    );

    let state = Arc::new(AppState {
        ctx: providers::Ctx::new(),
        snaps: Mutex::new(initial_snaps),
        cache: Mutex::new(disk_cache),
        alerts: Mutex::new(alerts::AlertTracker::load_from_disk()),
        telemetry: Mutex::new(telemetry::TelemetryStore::load_from_disk()),
        incidents: incidents::IncidentRadar::default(),
        statusbar_json: Arc::new(std::sync::RwLock::new(initial_sb_json)),
        wake: Notify::new(),
        local_wake: Arc::new(Notify::new()),
        refreshing: Mutex::new(()),
        pinned: AtomicBool::new(initial_cfg.pinned),
        capsule_pos: std::sync::Mutex::new(initial_cap_pos),
        capsule_move_seq: AtomicI64::new(0),
        last_refresh_ms: AtomicI64::new(0),
        last_hide_ms: AtomicI64::new(0),
        last_headless_probe_ms: AtomicI64::new(0),
        fullscreen_hidden: AtomicBool::new(false),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.iter().any(|a| a == "--quit" || a == "--replace") {
                app.exit(0);
                return;
            }
            let st = app.state::<Arc<AppState>>();
            show_popover(app, st.inner(), None);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .manage(state.clone())
        .invoke_handler(tauri::generate_handler![
            get_snapshots,
            refresh_now,
            get_config,
            save_config,
            set_pinned,
            toggle_popover_cmd,
            hide_popover,
            get_autostart,
            set_autostart,
            start_capsule_drag,
            resize_capsule,
            get_local_app_icons,
            config_path,
            check_update,
            install_update,
            list_login_browsers,
            open_web_login,
            sync_turbo_silent,
            open_turbo_extension_dir,
            get_advisor_tips,
            scan_local_ai_environment,
            get_mcp_hosts_status,
            register_mcp_host,
            get_ledger_report,
            export_ledger_report,
            test_webhook,
            set_capsule_click_through,
            get_project_analytics,
            get_upstream_incidents,
            get_wsl_environments,
            get_ide_statusbar_targets,
            install_ide_statusbar,
            get_powershell_prompt_snippet
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::Focused(false) if window.label() == "main" => {
                let st = window.app_handle().state::<Arc<AppState>>();
                if !st.pinned.load(Ordering::Relaxed) {
                    st.last_hide_ms.store(model::now_ms(), Ordering::Relaxed);
                    let _ = window.hide();
                }
            }
            WindowEvent::Moved(pos) if window.label() == "capsule" => {
                let (nx, ny) = (pos.x, pos.y);
                if nx > -20_000 && ny > -20_000 {
                    if let Some(w) = window.app_handle().get_webview_window("capsule")
                        && let Ok(sz) = w.outer_size()
                        && let Some(mon) = w
                            .current_monitor()
                            .ok()
                            .flatten()
                            .or_else(|| w.primary_monitor().ok().flatten())
                    {
                        let area = mon.work_area();
                        let zone = compute_capsule_edge_zone(
                            nx,
                            ny,
                            sz.width as i32,
                            area.position.x,
                            area.position.y,
                            area.size.width as i32,
                        );
                        let _ = window.app_handle().emit("capsule-edge-changed", &zone);
                    }
                    let st = window.app_handle().state::<Arc<AppState>>().inner().clone();
                    if let Ok(mut g) = st.capsule_pos.lock() {
                        *g = Some((nx, ny));
                    }
                    let seq = st.capsule_move_seq.fetch_add(1, Ordering::Relaxed) + 1;
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(Duration::from_millis(1200)).await;
                        if st.capsule_move_seq.load(Ordering::Relaxed) == seq
                            && let Ok(mut cfg) = config::load()
                        {
                            cfg.capsule_x = Some(nx);
                            cfg.capsule_y = Some(ny);
                            let _ = config::save(&cfg);
                        }
                    });
                }
            }
            _ => {}
        })
        .setup(move |app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            updater::cleanup_old_binary_on_boot();
            if let Some(main_w) = app.get_webview_window("main") {
                win_desktop::apply_frameless_transparent_style(&main_w);
            }

            let started_minimized = args
                .iter()
                .any(|a| a == "--minimized" || a == "--autostart" || a == "--silent");
            let upgraded_from = args
                .windows(2)
                .find(|pair| pair[0] == "--upgraded-from")
                .map(|pair| pair[1].clone());

            sync_autostart(app.handle(), initial_cfg.launch_at_login);
            build_tray(app.handle(), initial_cfg.is_en())?;
            register_hotkey(app.handle(), &initial_cfg.hotkey);
            sync_capsule_window(
                app.handle(),
                initial_cfg.show_capsule,
                initial_cfg.capsule_x,
                initial_cfg.capsule_y,
                initial_cfg.capsule_click_through,
            );

            if let Some(prev_ver) = upgraded_from {
                let cur_ver = env!("CARGO_PKG_VERSION");
                let (t, b) = if initial_cfg.is_en() {
                    (
                        format!("QuotaTray Updated to v{cur_ver}"),
                        format!("Silently upgraded from v{prev_ver} (SHA-256 verified)"),
                    )
                } else {
                    (
                        format!("QuotaTray 已自动升级至 v{cur_ver}"),
                        format!("已从 v{prev_ver} 静默热更新完成（SHA-256 校验通过）"),
                    )
                };
                let _ = app.notification().builder().title(&t).body(&b).show();
            }

            if !started_minimized {
                show_popover(app.handle(), &state, None);
            }

            // Pre-warm local OS app icons off the UI thread & start the Turbo Browser loopback bridge
            std::thread::spawn(|| {
                let _ = app_icons::get_cached_icons();
            });
            turbo_browser::start_loopback_bridge(
                state.local_wake.clone(),
                state.statusbar_json.clone(),
            );

            let home = state.ctx.home.clone();
            tauri::async_runtime::spawn(watch_local_quota_files(home, state.clone()));

            // Fast-tier local watcher loop (< 2ms zero-network updates)
            let local_handle = app.handle().clone();
            let local_st = state.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    local_st.local_wake.notified().await;
                    refresh_local(&local_handle, &local_st).await;
                }
            });

            // `9A` Fullscreen Game / Presentation Smart Auto-Hide Watcher (2.5s zero-alloc check)
            let fs_handle = app.handle().clone();
            let fs_st = state.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    tokio::time::sleep(Duration::from_millis(2500)).await;
                    let cfg = config::load().unwrap_or_default();
                    if !cfg.show_capsule {
                        fs_st.fullscreen_hidden.store(false, Ordering::Relaxed);
                        continue;
                    }
                    let should_hide = cfg.capsule_auto_hide_fullscreen && win_desktop::is_fullscreen_busy();
                    let was_hidden = fs_st.fullscreen_hidden.swap(should_hide, Ordering::Relaxed);
                    if should_hide != was_hidden {
                        sync_capsule_window(
                            &fs_handle,
                            !should_hide,
                            cfg.capsule_x,
                            cfg.capsule_y,
                            cfg.capsule_click_through,
                        );
                    }
                }
            });

            // `1A + 2A + 3A` Background Auto-Updater (45s initial check + every 6 hours)
            let upd_handle = app.handle().clone();
            let upd_http = state.ctx.http.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(45)).await;
                loop {
                    let cfg = config::load().unwrap_or_default();
                    if cfg.auto_update_mode != "off"
                        && let Ok(info) = updater::check_for_update(&upd_http).await
                        && info.has_update
                    {
                        let _ = upd_handle.emit("update-available", &info.latest_version);
                        if cfg.auto_update_mode == "silent" {
                            let _ = updater::download_and_apply_update_with_mode(
                                &upd_handle,
                                &upd_http,
                                true,
                            )
                            .await;
                        } else {
                            let (t, b) = if cfg.is_en() {
                                (
                                    format!("QuotaTray v{} Available", info.latest_version),
                                    "Open Settings -> Security & Update to upgrade.".to_string(),
                                )
                            } else {
                                (
                                    format!("发现新版本 QuotaTray v{}", info.latest_version),
                                    "可在「设置 → 安全加密与在线更新」中一键校验升级。".to_string(),
                                )
                            };
                            let _ = upd_handle.notification().builder().title(&t).body(&b).show();
                        }
                    }
                    tokio::time::sleep(Duration::from_secs(6 * 3600)).await;
                }
            });

            // Background network poll loop with Adaptive Variable-Frequency Governor
            let handle = app.handle().clone();
            let st = state.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    refresh(&handle, &st, false).await;
                    let (minutes, adaptive) = config::load()
                        .map(|c| (c.poll_minutes, c.adaptive_poll))
                        .unwrap_or((3, true));
                    let last_burn = st.telemetry.lock().await.last_burn_ms;
                    let sleep_secs = advisor::recommended_poll_secs(
                        minutes,
                        adaptive,
                        last_burn,
                        model::now_ms(),
                    );
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(sleep_secs)) => {}
                        _ = st.wake.notified() => {}
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
