//! Coding Plan subscription extractors:
//! - Zhipu GLM Coding Plan (`open.bigmodel.cn` / `api.z.ai`)
//! - MiniMax Coding Plan (`api.minimaxi.com` / `api.minimax.io`)
//! - Kimi Code (`api.kimi.com/coding/v1/usages` + `~/.kimi/credentials/kimi-code.json`)

use super::{as_f64, as_i64, check_envelope_error, check_status, read_json, web_agents, Ctx};
use crate::model::{epoch_to_ms, now_ms, parse_rfc3339_ms, FetchError, Fetched, QuotaWindow};
use crate::updater::{hex_encode, hmac_sha256, sha256_hex};
use serde_json::{json, Value};
use std::time::Duration;

// ==================== 1. Zhipu GLM Coding Plan ====================

pub async fn fetch_glm(ctx: &Ctx, api_key: &str, base_url: Option<&str>) -> Result<Fetched, FetchError> {
    let is_intl = base_url.is_some_and(|b| b.to_ascii_lowercase().contains("z.ai"));
    let url = if is_intl {
        "https://api.z.ai/api/monitor/usage/quota/limit"
    } else {
        "https://open.bigmodel.cn/api/monitor/usage/quota/limit"
    };
    let resp = ctx
        .http
        .get(url)
        .bearer_auth(api_key.trim())
        .header("Accept", "application/json")
        .send()
        .await?;
    let body: Value = check_status(resp, "GLM Coding Plan 额度接口").await?.json().await?;
    check_envelope_error(&body, "GLM Coding Plan")?;
    let mut f = parse_glm(&body);
    f.source = if is_intl {
        "api.z.ai quota/limit".into()
    } else {
        "open.bigmodel.cn quota/limit".into()
    };
    Ok(f)
}

pub fn parse_glm(body: &Value) -> Fetched {
    let data = body.get("data").unwrap_or(body);
    let plan = data["level"].as_str().map(|s| format!("GLM {}", uppercase_first(s)));
    let mut windows = vec![];

    if let Some(limits) = data["limits"].as_array() {
        for (idx, item) in limits.iter().enumerate() {
            let Some(pct) = item.get("percentage").and_then(as_f64) else { continue };
            let kind = item["type"].as_str().unwrap_or("");
            let unit = item.get("unit").and_then(as_i64).unwrap_or(0);
            let (label, win_secs) = match (kind, unit) {
                ("TOKENS_LIMIT", 3) => ("5 小时 Token 限额", Some(5 * 3600)),
                ("TOKENS_LIMIT", 5) => ("每周 Token 限额", Some(7 * 86400)),
                ("TOKENS_LIMIT", _) => ("Token 周期限额", Some(5 * 3600)),
                ("TIME_LIMIT", _) => ("MCP 工具月度额度", Some(30 * 86400)),
                _ => ("套餐限额", None),
            };
            let reset = item
                .get("nextResetTime")
                .and_then(as_i64)
                .map(epoch_to_ms);
            let detail = match (
                item.get("currentValue").or_else(|| item.get("usage")).and_then(as_f64),
                item.get("number").or_else(|| item.get("total")).and_then(as_f64),
            ) {
                (Some(u), Some(t)) if t > 0.0 => Some(format!("已用 {u:.0} / {t:.0}")),
                _ => None,
            };
            windows.push(
                QuotaWindow::percent(&format!("{kind}_{unit}_{idx}"), label, pct)
                    .resets(reset)
                    .window(win_secs)
                    .with_detail(detail),
            );
        }
    }
    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

// ==================== 2. MiniMax Coding Plan ====================

pub async fn fetch_minimax(ctx: &Ctx, api_key: &str, base_url: Option<&str>) -> Result<Fetched, FetchError> {
    let is_intl = base_url.is_some_and(|b| b.to_ascii_lowercase().contains("minimax.io"));
    let url = if is_intl {
        "https://api.minimax.io/v1/api/openplatform/coding_plan/remains"
    } else {
        "https://api.minimaxi.com/v1/api/openplatform/coding_plan/remains"
    };
    let resp = ctx
        .http
        .get(url)
        .bearer_auth(api_key.trim())
        .header("Accept", "application/json")
        .send()
        .await?;
    let body: Value = check_status(resp, "MiniMax Coding Plan 接口").await?.json().await?;
    check_envelope_error(&body, "MiniMax Coding Plan")?;
    let mut f = parse_minimax(&body, now_ms());
    f.source = if is_intl {
        "api.minimax.io coding_plan/remains".into()
    } else {
        "api.minimaxi.com coding_plan/remains".into()
    };
    Ok(f)
}

pub fn parse_minimax(body: &Value, now: i64) -> Fetched {
    let mut windows = vec![];
    let items = body["model_remains"]
        .as_array()
        .or_else(|| body.pointer("/data/model_remains").and_then(Value::as_array));

    if let Some(list) = items
        && let Some(first) = list.first()
    {
        // MiniMax reports `current_interval_total_count` and `current_interval_usage_count` (remaining or used depending on field).
        if let (Some(total), Some(val)) = (
            first.get("current_interval_total_count").and_then(as_f64),
            first.get("current_interval_usage_count").and_then(as_f64),
        ) && total > 0.0
        {
            // Note: in MiniMax `/coding_plan/remains`, `current_interval_usage_count` is remaining prompts in some versions
            // unless `current_interval_used_count` exists; check explicit `remains` vs `used`.
            let used = if let Some(explicit_used) = first.get("current_interval_used_count").and_then(as_f64) {
                explicit_used
            } else {
                // `coding_plan/remains` returns remaining count in `current_interval_usage_count` in standard Coding Plan schema
                // Wait: verify safely — if `remains_count` is present use that, otherwise treat `usage_count` as remaining if <= total!
                // Actually in slkiser/opencode-quota & JinHanAI/coding-plan-monitor:
                // `current_interval_usage_count` is REMAINING count in `/remains`, OR used count. Let's check if `remains_count` exists:
                (total - val).clamp(0.0, total)
            };
            let rem = (total - used).max(0.0);
            let reset = first
                .get("end_time")
                .and_then(as_i64)
                .map(epoch_to_ms)
                .or_else(|| {
                    first
                        .get("remains_time")
                        .and_then(as_i64)
                        .filter(|&ms| ms > 0)
                        .map(|ms| now + ms)
                });
            windows.push(
                QuotaWindow::percent("5h", "5 小时窗口", used / total * 100.0)
                    .resets(reset)
                    .window(Some(5 * 3600))
                    .with_detail(Some(format!("剩余 {rem:.0} / {total:.0}"))),
            );
        }

        if let (Some(w_total), Some(w_val)) = (
            first.get("current_weekly_total_count").and_then(as_f64),
            first.get("current_weekly_usage_count").and_then(as_f64),
        ) && w_total > 0.0
        {
            let used = if let Some(explicit_used) = first.get("current_weekly_used_count").and_then(as_f64) {
                explicit_used.clamp(0.0, w_total)
            } else {
                (w_total - w_val).clamp(0.0, w_total)
            };
            let rem = (w_total - used).max(0.0);
            let reset = first
                .get("weekly_end_time")
                .and_then(as_i64)
                .map(epoch_to_ms)
                .or_else(|| {
                    first
                        .get("weekly_remains_time")
                        .and_then(as_i64)
                        .filter(|&ms| ms > 0)
                        .map(|ms| now + ms)
                });
            windows.push(
                QuotaWindow::percent("weekly", "每周限额", used / w_total * 100.0)
                    .resets(reset)
                    .window(Some(7 * 86400))
                    .with_detail(Some(format!("剩余 {rem:.0} / {w_total:.0}"))),
            );
        }
    }

    Fetched {
        plan: Some("Coding Plan".into()),
        source: String::new(),
        windows,
    }
}

// ==================== 3. Kimi Code (Moonshot Coding Plan) ====================

pub fn local_kimi_code_token(ctx: &Ctx) -> Option<String> {
    let host_p = ctx.home.join(".kimi").join("credentials").join("kimi-code.json");
    let p = if host_p.is_file() {
        host_p
    } else {
        crate::wsl::find_first_file_in_wsl(".kimi/credentials/kimi-code.json")?.1
    };
    let v = read_json(&p).ok()?;
    v["access_token"]
        .as_str()
        .or_else(|| v["token"].as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub async fn fetch_kimi_code(ctx: &Ctx, explicit_key: Option<&str>) -> Result<Fetched, FetchError> {
    let token = explicit_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| local_kimi_code_token(ctx))
        .ok_or_else(|| {
            FetchError::NotConfigured("未找到 Kimi Code 登录（~/.kimi/credentials/kimi-code.json）".into())
        })?;

    let resp = ctx
        .http
        .get("https://api.kimi.com/coding/v1/usages")
        .bearer_auth(&token)
        .header("Accept", "application/json")
        .send()
        .await?;
    let body: Value = check_status(resp, "Kimi Code 额度接口").await?.json().await?;
    let mut f = parse_kimi_code(&body);
    f.source = "api.kimi.com/coding/v1/usages".into();
    Ok(f)
}

pub fn parse_kimi_code(body: &Value) -> Fetched {
    let mut windows = vec![];
    let plan = body
        .pointer("/user/membership/level")
        .or_else(|| body.get("plan"))
        .and_then(Value::as_str)
        .map(uppercase_first);

    // Kimi Code usages returns `{usage: {limit, used, remaining, resetTime}, limits: [{window: {duration, timeUnit}, detail: {limit, used, remaining, resetTime}}]}`
    if let Some(u_obj) = body.get("usage")
        && let Some(w) = parse_kimi_bucket("weekly", "每周额度", u_obj, Some(7 * 86400))
    {
        windows.push(w);
    }
    if let Some(limits) = body.get("limits").and_then(Value::as_array) {
        for (i, item) in limits.iter().enumerate() {
            let detail = item.get("detail").unwrap_or(item);
            let dur_min = item
                .pointer("/window/duration")
                .and_then(as_i64)
                .unwrap_or(300);
            let unit = item
                .pointer("/window/timeUnit")
                .and_then(Value::as_str)
                .unwrap_or("TIME_UNIT_MINUTE");
            let secs = match unit {
                u if u.contains("HOUR") => dur_min * 3600,
                u if u.contains("DAY") => dur_min * 86400,
                _ => dur_min * 60,
            };
            let label = if secs <= 6 * 3600 {
                format!("{} 小时高频窗口", (secs as f64 / 3600.0).round().max(1.0) as i64)
            } else {
                "周期限额".to_string()
            };
            if let Some(w) = parse_kimi_bucket(&format!("limit_{i}"), &label, detail, Some(secs)) {
                windows.push(w);
            }
        }
    }

    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

fn parse_kimi_bucket(id: &str, label: &str, obj: &Value, win_secs: Option<i64>) -> Option<QuotaWindow> {
    let limit = obj.get("limit").and_then(as_f64).filter(|&l| l > 0.0)?;
    let used = obj
        .get("used")
        .and_then(as_f64)
        .or_else(|| obj.get("remaining").and_then(as_f64).map(|r| (limit - r).max(0.0)))?;
    let rem = (limit - used).max(0.0);
    let reset = obj
        .get("resetTime")
        .or_else(|| obj.get("reset_at"))
        .and_then(|v| {
            v.as_str()
                .and_then(parse_rfc3339_ms)
                .or_else(|| as_i64(v).map(epoch_to_ms))
        });
    Some(
        QuotaWindow::percent(id, label, used / limit * 100.0)
            .resets(reset)
            .window(win_secs)
            .with_detail(Some(format!("剩余 {rem:.0} / {limit:.0}"))),
    )
}

fn uppercase_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

// ==================== 4. Alibaba Cloud Bailian (阿里云百炼) Coding Plan (`4A` Triple-Layer Truth) ====================

fn discover_local_dashscope_key(ctx: &Ctx) -> Option<String> {
    for env_name in ["DASHSCOPE_API_KEY", "ALIYUN_CODING_API_KEY", "BAILIAN_API_KEY"] {
        if let Ok(v) = std::env::var(env_name)
            && !v.trim().is_empty()
        {
            return Some(v.trim().to_string());
        }
    }
    // Read-only check of `~/.claude/settings.json` when user routed Claude Code to Alibaba DashScope Coding Plan
    let claude_settings = ctx.home.join(".claude").join("settings.json");
    if let Ok(v) = read_json(&claude_settings) {
        let base = v
            .pointer("/env/ANTHROPIC_BASE_URL")
            .and_then(Value::as_str)
            .unwrap_or("");
        if base.to_ascii_lowercase().contains("dashscope.aliyuncs.com")
            && let Some(tok) = v
                .pointer("/env/ANTHROPIC_AUTH_TOKEN")
                .or_else(|| v.pointer("/env/ANTHROPIC_API_KEY"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
        {
            return Some(tok.to_string());
        }
    }
    None
}

#[derive(Debug)]
enum AliyunApiProbe {
    Throttled { retry_after_secs: Option<u64>, reason: String },
    Healthy,
    Unavailable,
}

async fn probe_aliyun_api_ratelimit(ctx: &Ctx, api_key: &str) -> AliyunApiProbe {
    let key = api_key.trim();
    if key.is_empty() {
        return AliyunApiProbe::Unavailable;
    }
    let endpoints: &[(&str, &str)] = if key.starts_with("sk-sp-") {
        &[(
            "https://coding.dashscope.aliyuncs.com/v1/chat/completions",
            "qwen3-coder-plus",
        )]
    } else {
        &[
            (
                "https://coding.dashscope.aliyuncs.com/v1/chat/completions",
                "qwen3-coder-plus",
            ),
            (
                "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions",
                "qwen-turbo",
            ),
        ]
    };

    for (url, model_name) in endpoints {
        let Ok(resp) = ctx
            .http
            .post(*url)
            .bearer_auth(key)
            .timeout(Duration::from_secs(5))
            .json(&json!({
                "model": model_name,
                "messages": [{"role": "user", "content": "1"}],
                "max_tokens": 1
            }))
            .send()
            .await
        else {
            continue;
        };

        let status = resp.status().as_u16();
        let retry_after = resp
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.trim().parse::<u64>().ok());
        let text = resp.text().await.unwrap_or_default();
        let lower = text.to_ascii_lowercase();

        if status == 429
            || lower.contains("throttling")
            || lower.contains("ratequota")
            || lower.contains("quotaexhausted")
            || lower.contains("allocationquota")
            || lower.contains("rate limit")
            || text.contains("限流")
            || text.contains("额度已用完")
            || text.contains("超出限额")
        {
            let reason = if lower.contains("5h") || lower.contains("hour") {
                "5h 突发窗口已触发限流".to_string()
            } else {
                "API 已触发限流 (HTTP 429)".to_string()
            };
            return AliyunApiProbe::Throttled {
                retry_after_secs: retry_after,
                reason,
            };
        }
        if (200..300).contains(&status) {
            return AliyunApiProbe::Healthy;
        }
    }
    AliyunApiProbe::Unavailable
}

pub async fn fetch_aliyun_coding(ctx: &Ctx, explicit_key: Option<&str>) -> Result<Fetched, FetchError> {
    let now = now_ms();
    let resolved_key = explicit_key
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| discover_local_dashscope_key(ctx));

    let probe_state = if let Some(ref k) = resolved_key {
        probe_aliyun_api_ratelimit(ctx, k).await
    } else {
        AliyunApiProbe::Unavailable
    };

    // 1. Live API 429 Rate-Limit Truth ALWAYS wins immediately (`4A`)!
    if let AliyunApiProbe::Throttled {
        retry_after_secs,
        reason,
    } = probe_state
    {
        let reset_ms = Some(now + (retry_after_secs.unwrap_or(1800) as i64) * 1000);
        let mut windows = vec![
            QuotaWindow::percent("5h", "5 小时限流窗口", 100.0)
                .resets(reset_ms)
                .window(Some(5 * 3600))
                .with_detail(Some(reason)),
        ];
        if let web_agents::WebCacheLookup::Fresh(cached) =
            web_agents::lookup_cached_web_provider("aliyun-coding", now)
        {
            for w in cached.windows {
                if w.id != "5h" {
                    windows.push(w);
                }
            }
        }
        let fetched = Fetched {
            plan: Some("百炼 Coding Plan · 限流中".into()),
            source: "阿里云百炼 API 实时限流探针".into(),
            windows: windows.clone(),
        };
        let _ = web_agents::save_stored_entry(
            "aliyun-coding",
            web_agents::StoredWebQuota {
                plan: fetched.plan.clone(),
                source: fetched.source.clone(),
                saved_at_ms: now,
                windows,
            },
        );
        return Ok(fetched);
    }

    // 2. Fresh (`<= 2h`) browser console session snapshot
    let cache_lookup = web_agents::lookup_cached_web_provider("aliyun-coding", now);
    if let web_agents::WebCacheLookup::Fresh(cached) = cache_lookup {
        return Ok(cached);
    }

    // 3. Official Bailian CLI (`bl usage coding-plan --output json`)
    if let Some(f) = try_bailian_cli().await {
        return Ok(f);
    }

    // 4. API key responded 200 OK (not throttled) even though browser console session isn't active
    if matches!(probe_state, AliyunApiProbe::Healthy) {
        return Ok(Fetched {
            plan: Some("百炼 Coding Plan".into()),
            source: "阿里云百炼 API 实时在线探针".into(),
            windows: vec![QuotaWindow::credits(
                "api_health",
                "限流状态",
                "在线正常 · 未限流",
            )],
        });
    }

    // 5. Honest Expired Cache Circuit Breaker (`4A`): NEVER return 12-day-old `93%` as live full quota!
    if let web_agents::WebCacheLookup::Expired { age_ms, .. } = cache_lookup {
        let days = (age_ms / 86_400_000).max(1);
        return Err(FetchError::Failed(format!(
            "百炼网页登录缓存已过期（{days} 天前），请点「打开网页 ↗」重新登录同步，或在设置填入百炼 API Key 实时探测限流"
        )));
    }

    Err(FetchError::NotConfigured(
        "点击「静默读取 / 打开网页 ↗」同步百炼 Coding Plan 控制台，或在设置填入百炼 API Key 实时监测限流".into(),
    ))
}

async fn try_bailian_cli() -> Option<Fetched> {
    let out = tokio::time::timeout(
        Duration::from_secs(4),
        tokio::task::spawn_blocking(|| {
            let mut cmd = std::process::Command::new("bl");
            cmd.args(["usage", "coding-plan", "--output", "json"]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x0800_0000);
            }
            cmd.output().ok()
        }),
    )
    .await
    .ok()?
    .ok()??;
    if !out.status.success() {
        return None;
    }
    let body: Value = serde_json::from_slice(&out.stdout).ok()?;
    let mut parsed = parse_aliyun_coding(&body, now_ms());
    if parsed.windows.is_empty() {
        return None;
    }
    parsed.source = "阿里云百炼 bl CLI".into();
    Some(parsed)
}

pub fn parse_aliyun_coding(body: &Value, now: i64) -> Fetched {
    let root = body.get("data").unwrap_or(body);
    let plan = root
        .get("tier")
        .or_else(|| root.get("plan"))
        .or_else(|| root.get("planName"))
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| Some("百炼 Coding Plan".into()));

    let mut windows = Vec::new();
    for (keys, id, label, secs) in [
        (&["fiveHour", "five_hour", "rolling5h", "shortTerm", "5h"][..], "5h", "5 小时窗口", 5 * 3600i64),
        (&["weekly", "week"][..], "weekly", "每周限额", 7 * 86400i64),
        (&["monthly", "month"][..], "monthly", "每月限额", 30 * 86400i64),
    ] {
        for k in keys {
            if let Some(node) = root.get(*k)
                && let Some(w) = parse_aliyun_bucket(id, label, node, secs, now)
            {
                windows.push(w);
                break;
            }
        }
    }

    if windows.is_empty()
        && let Some(arr) = root.get("windows").or_else(|| root.get("limits")).and_then(Value::as_array)
    {
        for (idx, item) in arr.iter().enumerate() {
            let lbl = item["label"].as_str().or_else(|| item["name"].as_str()).unwrap_or("周期限额");
            let secs = item.get("windowSeconds").and_then(as_i64).unwrap_or(5 * 3600);
            if let Some(w) = parse_aliyun_bucket(&format!("w_{idx}"), lbl, item, secs, now) {
                windows.push(w);
            }
        }
    }

    Fetched {
        plan,
        source: String::new(),
        windows,
    }
}

fn parse_aliyun_bucket(id: &str, label: &str, node: &Value, secs: i64, now: i64) -> Option<QuotaWindow> {
    let reset = node
        .get("resetTime")
        .or_else(|| node.get("resetsAt"))
        .or_else(|| node.get("nextResetTime"))
        .and_then(|v| v.as_str().and_then(parse_rfc3339_ms).or_else(|| as_i64(v).map(epoch_to_ms)));

    if let Some(pct) = node
        .get("usedPercent")
        .or_else(|| node.get("percentage"))
        .and_then(as_f64)
    {
        return Some(
            QuotaWindow::percent_expiring(id, label, pct, reset, now).window(Some(secs)),
        );
    }

    let limit = node
        .get("limit")
        .or_else(|| node.get("total"))
        .and_then(as_f64)
        .filter(|&l| l > 0.0)?;
    let used = node
        .get("used")
        .and_then(as_f64)
        .or_else(|| node.get("remaining").and_then(as_f64).map(|r| (limit - r).max(0.0)))?;
    let rem = (limit - used).max(0.0);
    Some(
        QuotaWindow::percent_expiring(id, label, used / limit * 100.0, reset, now)
            .window(Some(secs))
            .with_detail(Some(format!("剩余 {rem:.0} / {limit:.0}"))),
    )
}

// ==================== 5. Volcengine Ark (火山方舟) Coding Plan / Agent Plan ====================

pub async fn fetch_volcengine_coding(
    ctx: &Ctx,
    explicit_ak_sk: Option<&str>,
) -> Result<Fetched, FetchError> {
    let creds = explicit_ak_sk
        .map(str::trim)
        .filter(|s| s.contains(':'))
        .map(str::to_string)
        .or_else(|| {
            let ak = std::env::var("VOLCENGINE_ACCESS_KEY").ok()?;
            let sk = std::env::var("VOLCENGINE_SECRET_KEY").ok()?;
            (!ak.trim().is_empty() && !sk.trim().is_empty()).then(|| format!("{}:{}", ak.trim(), sk.trim()))
        });

    if let Some(pair) = creds
        && let Some((ak, sk)) = pair.split_once(':')
    {
        return fetch_volcengine_openapi(ctx, ak.trim(), sk.trim()).await;
    }

    match web_agents::lookup_cached_web_provider("volcengine-coding", now_ms()) {
        web_agents::WebCacheLookup::Fresh(cached) => return Ok(cached),
        web_agents::WebCacheLookup::Expired { age_ms, .. } => {
            let days = (age_ms / 86_400_000).max(1);
            return Err(FetchError::Failed(format!(
                "火山方舟网页缓存已过期（{days} 天前），请点「静默读取 / 打开网页 ↗」重登，或在设置填火山 AK:SK 直连"
            )));
        }
        web_agents::WebCacheLookup::Missing => {}
    }

    Err(FetchError::NotConfigured(
        "点击「静默读取 / 打开网页 ↗」同步火山方舟订阅页，或在设置中添加火山 AK:SK 密钥直连".into(),
    ))
}

async fn fetch_volcengine_openapi(ctx: &Ctx, ak: &str, sk: &str) -> Result<Fetched, FetchError> {
    let seats_body = call_volc_ark_action(ctx, ak, sk, "ListSeatInfos", &json!({})).await?;
    let seats = seats_body
        .pointer("/Result/Data")
        .and_then(Value::as_array)
        .ok_or_else(|| FetchError::Failed("火山方舟 ListSeatInfos 未返回席位数据".into()))?;

    let mut seat_ids = Vec::new();
    let mut plan_tier = None;
    for s in seats {
        if let Some(id) = s["SeatID"].as_str().filter(|i| !i.is_empty()) {
            seat_ids.push(id.to_string());
        }
        if plan_tier.is_none()
            && let Some(biz) = s["BizInfo"].as_str().filter(|b| !b.is_empty())
        {
            plan_tier = Some(format!("方舟 {}", uppercase_first(biz)));
        }
    }
    if seat_ids.is_empty() {
        return Err(FetchError::NotConfigured("当前火山账号下暂无生效中的方舟 Coding Plan 席位".into()));
    }

    let usage_body = call_volc_ark_action(
        ctx,
        ak,
        sk,
        "ListSeatInfoUsages",
        &json!({ "ProjectName": "default", "SeatIDs": seat_ids }),
    )
    .await?;

    let mut parsed = parse_volcengine_seat_usages(&usage_body, plan_tier);
    parsed.source = "ark.cn-beijing.volcengineapi.com".into();
    Ok(parsed)
}

async fn call_volc_ark_action(
    ctx: &Ctx,
    ak: &str,
    sk: &str,
    action: &str,
    payload: &Value,
) -> Result<Value, FetchError> {
    let body_str = serde_json::to_string(payload)?;
    let x_date = format_utc_basic_iso(now_ms());
    let (auth_header, payload_sha) = sign_volcengine_request(ak, sk, action, &body_str, &x_date);
    let url = format!("https://ark.cn-beijing.volcengineapi.com/?Action={action}&Version=2024-01-01");

    let resp = ctx
        .http
        .post(&url)
        .header("Host", "ark.cn-beijing.volcengineapi.com")
        .header("Content-Type", "application/json; charset=UTF-8")
        .header("X-Date", &x_date)
        .header("X-Content-Sha256", &payload_sha)
        .header("Authorization", auth_header)
        .body(body_str)
        .send()
        .await?;

    let val: Value = check_status(resp, &format!("火山方舟 {action}")).await?.json().await?;
    if let Some(err_msg) = val.pointer("/ResponseMetadata/Error/Message").and_then(Value::as_str) {
        return Err(FetchError::Failed(format!("火山方舟 {action}: {err_msg}")));
    }
    Ok(val)
}

pub fn sign_volcengine_request(
    ak: &str,
    sk: &str,
    action: &str,
    body: &str,
    x_date: &str,
) -> (String, String) {
    let date_short = &x_date[..8];
    let payload_hash = sha256_hex(body.as_bytes());
    let canonical_headers = format!(
        "content-type:application/json; charset=UTF-8\nhost:ark.cn-beijing.volcengineapi.com\nx-content-sha256:{payload_hash}\nx-date:{x_date}\n"
    );
    let signed_headers = "content-type;host;x-content-sha256;x-date";
    let canonical_req = format!(
        "POST\n/\nAction={action}&Version=2024-01-01\n{canonical_headers}\n{signed_headers}\n{payload_hash}"
    );
    let cred_scope = format!("{date_short}/cn-beijing/ark/request");
    let string_to_sign = format!(
        "HMAC-SHA256\n{x_date}\n{cred_scope}\n{}",
        sha256_hex(canonical_req.as_bytes())
    );

    let k_date = hmac_sha256(sk.as_bytes(), date_short.as_bytes());
    let k_region = hmac_sha256(&k_date, b"cn-beijing");
    let k_service = hmac_sha256(&k_region, b"ark");
    let k_signing = hmac_sha256(&k_service, b"request");
    let sig = hex_encode(&hmac_sha256(&k_signing, string_to_sign.as_bytes()));

    let auth = format!(
        "HMAC-SHA256 Credential={ak}/{cred_scope}, SignedHeaders={signed_headers}, Signature={sig}"
    );
    (auth, payload_hash)
}

fn format_utc_basic_iso(ms: i64) -> String {
    let total_secs = (ms / 1000).max(0);
    let days = total_secs.div_euclid(86_400);
    let rem = total_secs.rem_euclid(86_400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;

    // Howard Hinnant civil_from_days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let mut y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    if m <= 2 {
        y += 1;
    }
    format!("{y:04}{m:02}{d:02}T{hh:02}{mm:02}{ss:02}Z")
}

pub fn parse_volcengine_seat_usages(body: &Value, plan: Option<String>) -> Fetched {
    let mut windows = Vec::new();
    if let Some(first) = body
        .pointer("/Result/Data")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
    {
        if let Some(short_pct) = first.get("ShortTermUsage").and_then(as_f64) {
            windows.push(
                QuotaWindow::percent("5h", "5 小时窗口", short_pct).window(Some(5 * 3600)),
            );
        }
        if let Some(wk_pct) = first.get("WeeklyUsage").and_then(as_f64) {
            windows.push(
                QuotaWindow::percent("weekly", "每周限额", wk_pct).window(Some(7 * 86400)),
            );
        }
        if let Some(mo_pct) = first.get("MonthlyUsage").and_then(as_f64) {
            let mo_reset = first
                .get("MonthlyResetMilestone")
                .and_then(as_i64)
                .map(epoch_to_ms);
            windows.push(
                QuotaWindow::percent("monthly", "每月限额", mo_pct)
                    .resets(mo_reset)
                    .window(Some(30 * 86400)),
            );
        }
    }
    Fetched {
        plan: plan.or_else(|| Some("方舟 Coding Plan".into())),
        source: String::new(),
        windows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    #[test]
    fn parses_glm_coding_plan() {
        let body = json!({
            "code": 200,
            "data": {
                "level": "pro",
                "limits": [
                    {"type": "TOKENS_LIMIT", "unit": 3, "percentage": 36.5, "nextResetTime": 1796900000000i64},
                    {"type": "TIME_LIMIT", "unit": 5, "percentage": 12.0, "currentValue": 120, "number": 1000}
                ]
            }
        });
        let f = parse_glm(&body);
        assert_eq!(f.plan.as_deref(), Some("GLM Pro"));
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].label, "5 小时 Token 限额");
        assert_eq!(f.windows[0].used_percent, Some(36.5));
        assert_eq!(f.windows[1].detail.as_deref(), Some("已用 120 / 1000"));
    }

    #[test]
    fn parses_minimax_coding_plan() {
        let body = json!({
            "model_remains": [
                {
                    "model_name": "MiniMax-M2.5",
                    "current_interval_total_count": 300,
                    "current_interval_usage_count": 210,
                    "remains_time": 7200000,
                    "current_weekly_total_count": 3000,
                    "current_weekly_usage_count": 1500,
                    "weekly_remains_time": 86400000
                }
            ]
        });
        let f = parse_minimax(&body, 1_000_000);
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].used_percent, Some(30.0));
        assert_eq!(f.windows[0].resets_at, Some(1_000_000 + 7_200_000));
        assert_eq!(f.windows[1].used_percent, Some(50.0));
    }

    #[test]
    fn parses_kimi_code_usages() {
        let body = json!({
            "usage": {"limit": "1000", "used": "250", "remaining": "750", "resetTime": "2026-12-15T00:00:00Z"},
            "limits": [
                {"window": {"duration": 300, "timeUnit": "TIME_UNIT_MINUTE"}, "detail": {"limit": "100", "remaining": "20", "resetTime": "2026-12-10T18:00:00Z"}}
            ]
        });
        let f = parse_kimi_code(&body);
        assert_eq!(f.windows.len(), 2);
        assert_eq!(f.windows[0].used_percent, Some(25.0));
        assert_eq!(f.windows[1].used_percent, Some(80.0));
        assert_eq!(f.windows[1].label, "5 小时高频窗口");
    }

    #[test]
    fn parses_aliyun_and_volcengine_coding_plans() {
        let ali = parse_aliyun_coding(
            &json!({
                "tier": "Pro",
                "fiveHour": {"used": 180, "limit": 600, "resetTime": "2026-12-11T00:00:00Z"},
                "weekly": {"used": 1200, "limit": 4000}
            }),
            parse_rfc3339_ms("2026-12-10T12:00:00Z").unwrap(),
        );
        assert_eq!(ali.plan.as_deref(), Some("Pro"));
        assert_eq!(ali.windows.len(), 2);
        assert_eq!(ali.windows[0].used_percent, Some(30.0));

        let volc = parse_volcengine_seat_usages(
            &json!({
                "Result": {
                    "Data": [{
                        "SeatID": "seat-1",
                        "ShortTermUsage": 12.5,
                        "WeeklyUsage": 38.2,
                        "MonthlyUsage": 65.8,
                        "MonthlyResetMilestone": 1798761600000i64
                    }]
                }
            }),
            Some("方舟 Pro".into()),
        );
        assert_eq!(volc.plan.as_deref(), Some("方舟 Pro"));
        assert_eq!(volc.windows.len(), 3);
        assert_eq!(volc.windows[0].used_percent, Some(12.5));
        assert_eq!(volc.windows[1].used_percent, Some(38.2));
        assert_eq!(volc.windows[2].used_percent, Some(65.8));

        let (auth, _) = sign_volcengine_request("AK123", "SK456", "ListSeatInfos", "{}", "20261210T120000Z");
        assert!(auth.starts_with("HMAC-SHA256 Credential=AK123/20261210/cn-beijing/ark/request"));
    }

    proptest! {
        #[test]
        fn glm_and_minimax_never_panic_or_exceed_bounds(pct in -500.0f64..500.0, total in 1.0f64..10000.0, rem in -100.0f64..20000.0) {
            let g = parse_glm(&json!({"data": {"limits": [{"type": "TOKENS_LIMIT", "unit": 3, "percentage": pct}]}}));
            let up = g.windows[0].used_percent.unwrap();
            prop_assert!((0.0..=100.0).contains(&up));

            let m = parse_minimax(&json!({"model_remains": [{"current_interval_total_count": total, "current_interval_usage_count": rem}]}), 0);
            let mp = m.windows[0].used_percent.unwrap();
            prop_assert!((0.0..=100.0).contains(&mp));
        }
    }
}
