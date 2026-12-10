mod alerts;
mod app_icons;
mod cache;
mod config;
mod dpapi;
mod model;
mod providers;
mod tray;
mod updater;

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
const POPOVER_W: f64 = 388.0;
const POPOVER_H: f64 = 540.0;
const CAPSULE_W: f64 = 340.0;
const CAPSULE_H: f64 = 66.0;

struct AppState {
    ctx: providers::Ctx,
    snaps: Mutex<Vec<ProviderSnapshot>>,
    cache: Mutex<cache::StabilityCache>,
    alerts: Mutex<alerts::AlertTracker>,
    wake: Notify,
    local_wake: Notify,
    refreshing: Mutex<()>,
    pinned: AtomicBool,
    capsule_pos: std::sync::Mutex<Option<(i32, i32)>>,
    capsule_move_seq: AtomicI64,
    last_refresh_ms: AtomicI64,
    last_hide_ms: AtomicI64,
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
fn get_config() -> Result<config::Config, String> {
    config::load()
}

#[tauri::command]
fn save_config(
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
    config::save(&cfg)?;
    state.pinned.store(cfg.pinned, Ordering::Relaxed);
    sync_capsule_window(&app, cfg.show_capsule, cfg.capsule_x, cfg.capsule_y);
    register_hotkey(&app, &cfg.hotkey);
    update_tray_menu(&app, cfg.is_en());
    let _ = app.emit("config-updated", &cfg);
    state.wake.notify_one();
    Ok(())
}

#[tauri::command]
fn set_pinned(app: AppHandle, state: State<'_, Arc<AppState>>, pinned: bool) -> Result<(), String> {
    state.pinned.store(pinned, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_always_on_top(true);
    }
    if let Ok(mut cfg) = config::load() {
        cfg.pinned = pinned;
        let _ = config::save(&cfg);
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

#[tauri::command]
fn get_autostart(app: AppHandle) -> bool {
    use tauri_plugin_autostart::ManagerExt;
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<bool, String> {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable().map_err(|e| format!("开启开机自启失败: {e}"))?;
    } else {
        mgr.disable().map_err(|e| format!("关闭开机自启失败: {e}"))?;
    }
    Ok(mgr.is_enabled().unwrap_or(enabled))
}

#[tauri::command]
fn start_capsule_drag(app: AppHandle) {
    if let Some(w) = app.get_webview_window("capsule") {
        let _ = w.start_dragging();
    }
}

#[tauri::command]
fn resize_capsule(app: AppHandle, state: State<'_, Arc<AppState>>, width: f64, height: f64) {
    if let Some(w) = app.get_webview_window("capsule") {
        let cw = width.clamp(36.0, 980.0);
        let ch = height.clamp(36.0, 900.0);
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
        }
    }
}

#[tauri::command]
fn get_local_app_icons() -> std::collections::HashMap<String, String> {
    app_icons::get_cached_icons()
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

#[tauri::command]
fn open_web_login(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    provider_id: String,
) -> Result<(), String> {
    let Some((title, target_url)) = providers::web_agents::login_url_for(&provider_id) else {
        return Err(format!("不支持的网页平台: {provider_id}"));
    };
    let label = format!("web-login-{provider_id}");
    if let Some(existing) = app.get_webview_window(&label) {
        let _ = existing.show();
        let _ = existing.set_focus();
        return Ok(());
    }

    let url: tauri::Url = target_url.parse().map_err(|e| format!("URL 解析失败: {e}"))?;
    let script = providers::web_agents::probe_script_for(&provider_id);
    let app_for_title = app.clone();
    let st_for_title = state.inner().clone();

    WebviewWindowBuilder::new(&app, &label, WebviewUrl::External(url))
        .title(title)
        .inner_size(980.0, 720.0)
        .resizable(true)
        .decorations(true)
        .initialization_script(&script)
        .on_document_title_changed(move |win, new_title| {
            if let Some(rest) = new_title.strip_prefix(providers::web_agents::TITLE_PREFIX)
                && let Some((pid, raw_json)) = rest.split_once(':')
                && let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json)
                && let Some(entry) =
                    providers::web_agents::parse_incoming_web_payload(pid, &val, model::now_ms())
            {
                let _ = providers::web_agents::save_stored_entry(pid, entry);
                let _ = win.eval(
                    r#"if(!document.getElementById('__qt_toast')){const d=document.createElement('div');d.id='__qt_toast';d.textContent='✓ QuotaTray 已同步最新额度，可随时关闭此窗口';d.style.cssText='position:fixed;top:14px;right:14px;z-index:2147483647;background:#10b981;color:#fff;padding:8px 14px;border-radius:999px;font:600 13px system-ui;box-shadow:0 8px 24px rgba(0,0,0,0.28);pointer-events:none;';document.body.appendChild(d);setTimeout(()=>d.remove(),5000);}"#,
                );
                st_for_title.local_wake.notify_one();
                let _ = &app_for_title;
            }
        })
        .build()
        .map_err(|e| format!("打开网页登录窗口失败: {e}"))?;
    Ok(())
}

/// Periodically refreshes already-authenticated web providers (`chatgpt-web`, `grok-web`, `muse-web`)
/// silently in a hidden ephemeral WebView using persisted cookies, then closes the window immediately.
fn trigger_silent_web_probes(app: &AppHandle, state: &Arc<AppState>, cfg: &config::Config) {
    let stored = providers::web_agents::load_all_stored();
    let max_age_ms = (cfg.poll_minutes.max(2) as i64) * 60_000;
    let now = model::now_ms();

    for pid in ["chatgpt-web", "grok-web", "muse-web"] {
        if !cfg.enabled_apps.iter().any(|e| e == pid) {
            continue;
        }
        let Some(prev) = stored.get(pid) else {
            // Not logged in yet -> wait for user to click "Sign in" button
            continue;
        };
        if now - prev.saved_at_ms < max_age_ms {
            continue;
        }
        let bg_label = format!("web-bg-{pid}");
        if app.get_webview_window(&bg_label).is_some()
            || app.get_webview_window(&format!("web-login-{pid}")).is_some()
        {
            continue;
        }
        let Some((_, target_url)) = providers::web_agents::login_url_for(pid) else {
            continue;
        };
        let Ok(url) = target_url.parse::<tauri::Url>() else {
            continue;
        };
        let script = providers::web_agents::probe_script_for(pid);
        let st = state.clone();
        let bg_label_close = bg_label.clone();
        let app_close = app.clone();

        if WebviewWindowBuilder::new(app, &bg_label, WebviewUrl::External(url))
            .title("QuotaTray Sync")
            .inner_size(800.0, 600.0)
            .visible(false)
            .skip_taskbar(true)
            .initialization_script(&script)
            .on_document_title_changed(move |win, new_title| {
                if let Some(rest) = new_title.strip_prefix(providers::web_agents::TITLE_PREFIX)
                    && let Some((got_pid, raw_json)) = rest.split_once(':')
                    && let Ok(val) = serde_json::from_str::<serde_json::Value>(raw_json)
                    && let Some(entry) = providers::web_agents::parse_incoming_web_payload(
                        got_pid,
                        &val,
                        model::now_ms(),
                    )
                {
                    let _ = providers::web_agents::save_stored_entry(got_pid, entry);
                    st.local_wake.notify_one();
                    let _ = win.close();
                }
            })
            .build()
            .is_ok()
        {
            // Hard 8s self-destruct timer so hidden background webview never lingers in RAM!
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_secs(8)).await;
                if let Some(w) = app_close.get_webview_window(&bg_label_close) {
                    let _ = w.close();
                }
            });
        }
    }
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
    trigger_silent_web_probes(app, state, &cfg);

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
    let fired = state.alerts.lock().await.evaluate_localized(
        &snaps,
        cfg.warn_percent,
        cfg.critical_percent,
        is_en,
    );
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
    }

    update_tray(app, &snaps, cfg.warn_percent, cfg.critical_percent, is_en);
    state
        .last_refresh_ms
        .store(model::now_ms(), Ordering::Relaxed);
    *state.snaps.lock().await = snaps.clone();
    let _ = app.emit("quota-updated", &snaps);
}

/// Fast-tier local-only refresh (`< 2 ms`, zero network I/O) triggered when watched local files change.
async fn refresh_local(app: &AppHandle, state: &Arc<AppState>) {
    let _guard = state.refreshing.lock().await;
    let cfg = config::load().unwrap_or_default();
    let snaps = {
        let mut cache_guard = state.cache.lock().await;
        providers::fetch_local_fast(&state.ctx, &cfg, &mut cache_guard).await
    };
    let is_en = cfg.is_en();
    let fired = state.alerts.lock().await.evaluate_localized(
        &snaps,
        cfg.warn_percent,
        cfg.critical_percent,
        is_en,
    );
    for a in fired {
        let _ = app
            .notification()
            .builder()
            .title(&a.title)
            .body(&a.body)
            .show();
    }
    update_tray(app, &snaps, cfg.warn_percent, cfg.critical_percent, is_en);
    *state.snaps.lock().await = snaps.clone();
    let _ = app.emit("quota-updated", &snaps);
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
        return Some(w);
    }
    WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("QuotaTray")
        .inner_size(POPOVER_W, POPOVER_H)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()
        .ok()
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
) {
    if show {
        if let Some(existing) = app.get_webview_window("capsule") {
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
        .min_inner_size(36.0, 36.0)
        .decorations(false)
        .transparent(true)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .visible(false)
        .build()
        {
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
    let (open_lbl, cap_lbl, ref_lbl, quit_lbl) = if is_en {
        (
            "Show Quota Panel (Alt+Q)",
            "Toggle Desktop Dock Strip",
            "Refresh Quotas Now",
            "Quit QuotaTray",
        )
    } else {
        (
            "显示额度面板 (Alt+Q)",
            "切换桌面多图标胶囊条",
            "立即同步额度",
            "退出 QuotaTray",
        )
    };
    let open = MenuItem::with_id(app, "open", open_lbl, true, None::<&str>)?;
    let capsule = MenuItem::with_id(app, "capsule", cap_lbl, true, None::<&str>)?;
    let refresh_item = MenuItem::with_id(app, "refresh", ref_lbl, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", quit_lbl, true, None::<&str>)?;
    Menu::with_items(app, &[&open, &capsule, &refresh_item, &sep, &quit])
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
                    sync_capsule_window(app, cfg.show_capsule, cfg.capsule_x, cfg.capsule_y);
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

fn cli_status(json: bool, fast_local: bool) -> i32 {
    let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
    let cfg = match config::load() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            return 2;
        }
    };
    let mut cache = cache::StabilityCache::load_from_disk();
    let snaps = if fast_local {
        rt.block_on(providers::fetch_local_fast(&providers::Ctx::new(), &cfg, &mut cache))
    } else {
        rt.block_on(providers::fetch_all(
            &providers::Ctx::new(),
            &cfg,
            &mut cache,
            true,
        ))
    };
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
        )),
        Some("statusline") => std::process::exit(providers::claude::ingest_statusline_stdin()),
        Some("--help" | "-h") => {
            println!("QuotaTray v{}\n用法:\n  quotatray                        启动托盘监控器\n  quotatray status [--fast] [--json] 终端输出额度 (--fast 零网络毫秒直出)\n  quotatray statusline             接收 Claude Code statusLine stdin JSON", env!("CARGO_PKG_VERSION"));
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

    let state = Arc::new(AppState {
        ctx: providers::Ctx::new(),
        snaps: Mutex::new(initial_snaps),
        cache: Mutex::new(disk_cache),
        alerts: Mutex::new(alerts::AlertTracker::default()),
        wake: Notify::new(),
        local_wake: Notify::new(),
        refreshing: Mutex::new(()),
        pinned: AtomicBool::new(initial_cfg.pinned),
        capsule_pos: std::sync::Mutex::new(initial_cap_pos),
        capsule_move_seq: AtomicI64::new(0),
        last_refresh_ms: AtomicI64::new(0),
        last_hide_ms: AtomicI64::new(0),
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
            None,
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
            open_web_login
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

            build_tray(app.handle(), initial_cfg.is_en())?;
            register_hotkey(app.handle(), &initial_cfg.hotkey);
            sync_capsule_window(
                app.handle(),
                initial_cfg.show_capsule,
                initial_cfg.capsule_x,
                initial_cfg.capsule_y,
            );

            show_popover(app.handle(), &state, None);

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

            // Background network poll loop
            let handle = app.handle().clone();
            let st = state.clone();
            tauri::async_runtime::spawn(async move {
                loop {
                    refresh(&handle, &st, false).await;
                    let minutes = config::load().map(|c| c.poll_minutes).unwrap_or(3);
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(minutes * 60)) => {}
                        _ = st.wake.notified() => {}
                    }
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
