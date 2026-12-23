//! Local Project-Level Token Burn Leaderboard & Prompt Cache Cost-Savings X-Ray (`13A`, inspired by `ccusage`).
//!
//! 100% Privacy-Safe & Read-Only:
//! - Inspects ONLY numeric `usage` / `total_token_usage` counters and workspace `cwd` paths from
//!   recent (last 7 days) `~/.claude/projects/**/*.jsonl` and `~/.codex/sessions/**/*.jsonl`
//!   (including active WSL2 homes!).
//! - NEVER reads or stores prompt text, assistant replies, or code snippets.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const SEVEN_DAYS_SECS: u64 = 7 * 86_400;
const MAX_CODEX_FILES: usize = 80;
const MAX_CLAUDE_FILES: usize = 90;
const CODEX_HEAD_BYTES: usize = 6 * 1024;
const CODEX_TAIL_BYTES: u64 = 48 * 1024;
const CLAUDE_MAX_FILE_BYTES: u64 = 512 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectBurnEntry {
    pub project_name: String,
    pub tool: String,
    pub total_tokens: u64,
    pub cached_tokens: u64,
    pub output_tokens: u64,
    pub cache_hit_pct: f64,
    pub saved_usd: f64,
    pub share_pct: f64,
    pub sessions_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectAnalyticsReport {
    pub total_tokens_7d: u64,
    pub total_cached_tokens_7d: u64,
    pub overall_cache_hit_pct: f64,
    pub total_saved_usd_7d: f64,
    pub top_projects: Vec<ProjectBurnEntry>,
}

#[derive(Default)]
struct ProjectAcc {
    project_name: String,
    tools: Vec<&'static str>,
    uncached_input: u64,
    cached_read: u64,
    output: u64,
    saved_usd: f64,
    sessions: usize,
}

pub fn analyze_local_projects(host_home: &Path) -> ProjectAnalyticsReport {
    let cutoff = SystemTime::now()
        .checked_sub(Duration::from_secs(SEVEN_DAYS_SECS))
        .unwrap_or(SystemTime::UNIX_EPOCH);

    let mut homes: Vec<PathBuf> = vec![host_home.to_path_buf()];
    for wh in crate::wsl::discover_wsl_homes() {
        homes.push(wh.home_path);
    }

    let mut acc_map: HashMap<String, ProjectAcc> = HashMap::new();

    for home in &homes {
        scan_codex_sessions(&home.join(".codex").join("sessions"), cutoff, &mut acc_map);
        scan_claude_projects(&home.join(".claude").join("projects"), cutoff, &mut acc_map);
    }

    let mut grand_total_tokens = 0u64;
    let mut grand_cached_tokens = 0u64;
    let mut grand_input_pool = 0u64;
    let mut grand_saved_usd = 0.0f64;

    let mut items: Vec<(String, ProjectAcc, u64)> = acc_map
        .into_iter()
        .filter_map(|(k, acc)| {
            let total = acc.uncached_input + acc.cached_read + acc.output;
            if total < 500 {
                return None;
            }
            grand_total_tokens += total;
            grand_cached_tokens += acc.cached_read;
            grand_input_pool += acc.uncached_input + acc.cached_read;
            grand_saved_usd += acc.saved_usd;
            Some((k, acc, total))
        })
        .collect();

    items.sort_by_key(|(_, _, total)| std::cmp::Reverse(*total));

    let top_projects = items
        .into_iter()
        .take(6)
        .map(|(_, acc, total)| {
            let input_pool = acc.uncached_input + acc.cached_read;
            let hit_pct = if input_pool > 0 {
                ((acc.cached_read as f64 / input_pool as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            let share = if grand_total_tokens > 0 {
                ((total as f64 / grand_total_tokens as f64) * 1000.0).round() / 10.0
            } else {
                0.0
            };
            ProjectBurnEntry {
                project_name: acc.project_name,
                tool: acc.tools.join(" + "),
                total_tokens: total,
                cached_tokens: acc.cached_read,
                output_tokens: acc.output,
                cache_hit_pct: hit_pct,
                saved_usd: (acc.saved_usd * 100.0).round() / 100.0,
                share_pct: share,
                sessions_count: acc.sessions,
            }
        })
        .collect();

    let overall_cache_hit_pct = if grand_input_pool > 0 {
        ((grand_cached_tokens as f64 / grand_input_pool as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    ProjectAnalyticsReport {
        total_tokens_7d: grand_total_tokens,
        total_cached_tokens_7d: grand_cached_tokens,
        overall_cache_hit_pct,
        total_saved_usd_7d: (grand_saved_usd * 100.0).round() / 100.0,
        top_projects,
    }
}

pub fn clean_project_display_name(raw_cwd: &str) -> String {
    let trimmed = raw_cwd
        .trim()
        .trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return "Workspace".into();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("omb-claude-background") || lower.contains("\\temp\\") || lower.contains("/tmp/") {
        return "Background Tasks".into();
    }
    let base = trimmed
        .rsplit(['\\', '/'])
        .find(|seg| !seg.is_empty() && *seg != "scratch")
        .unwrap_or(trimmed);
    if base.eq_ignore_ascii_case("administrator") || base.eq_ignore_ascii_case("users") {
        return "Home Workspace".into();
    }
    base.chars().take(32).collect()
}

fn record_into_acc(
    map: &mut HashMap<String, ProjectAcc>,
    project_name: String,
    tool: &'static str,
    uncached_in: u64,
    cached_in: u64,
    out_tok: u64,
    discount_per_million_usd: f64,
) {
    let key = project_name.to_ascii_lowercase();
    let entry = map.entry(key).or_insert_with(|| ProjectAcc {
        project_name,
        ..Default::default()
    });
    if !entry.tools.contains(&tool) {
        entry.tools.push(tool);
    }
    entry.uncached_input = entry.uncached_input.saturating_add(uncached_in);
    entry.cached_read = entry.cached_read.saturating_add(cached_in);
    entry.output = entry.output.saturating_add(out_tok);
    entry.saved_usd += (cached_in as f64 / 1_000_000.0) * discount_per_million_usd;
    entry.sessions += 1;
}

fn collect_recent_jsonl(dir: &Path, cutoff: SystemTime, out: &mut Vec<(SystemTime, PathBuf)>, depth: usize) {
    if depth > 4 || !dir.is_dir() {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_recent_jsonl(&p, cutoff, out, depth + 1);
        } else if p.extension().is_some_and(|x| x == "jsonl")
            && let Ok(meta) = e.metadata()
            && let Ok(mtime) = meta.modified()
            && mtime >= cutoff
        {
            out.push((mtime, p));
        }
    }
}

fn scan_codex_sessions(sessions_dir: &Path, cutoff: SystemTime, acc: &mut HashMap<String, ProjectAcc>) {
    let mut files = Vec::new();
    collect_recent_jsonl(sessions_dir, cutoff, &mut files, 0);
    files.sort_by_key(|(t, _)| std::cmp::Reverse(*t));

    for (_, path) in files.into_iter().take(MAX_CODEX_FILES) {
        let Ok(mut f) = std::fs::File::open(&path) else {
            continue;
        };
        let Ok(meta) = f.metadata() else { continue };
        let len = meta.len();
        if len == 0 {
            continue;
        }

        // 1. Read header (<6 KB) ONLY for `cwd`
        let mut head_buf = vec![0u8; (len as usize).min(CODEX_HEAD_BYTES)];
        if f.read(&mut head_buf).is_err() {
            continue;
        }
        let head_str = String::from_utf8_lossy(&head_buf);
        let mut project_name = "Codex Session".to_string();
        for line in head_str.lines().take(5) {
            if !line.contains("\"cwd\"") {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(line)
                && let Some(cwd) = v
                    .pointer("/payload/cwd")
                    .or_else(|| v.get("cwd"))
                    .and_then(Value::as_str)
            {
                project_name = clean_project_display_name(cwd);
                break;
            }
        }

        // 2. Read tail (<48 KB) in reverse for final cumulative `total_token_usage`
        let offset = len.saturating_sub(CODEX_TAIL_BYTES);
        if f.seek(SeekFrom::Start(offset)).is_err() {
            continue;
        }
        let mut tail_buf = Vec::with_capacity((len - offset) as usize);
        if f.read_to_end(&mut tail_buf).is_err() {
            continue;
        }
        let tail_str = String::from_utf8_lossy(&tail_buf);
        let slice = if offset > 0 {
            tail_str.find('\n').map(|i| &tail_str[i + 1..]).unwrap_or("")
        } else {
            &tail_str
        };

        for line in slice.lines().rev() {
            if !line.contains("\"total_token_usage\"") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(line) else {
                continue;
            };
            let Some(u) = v.pointer("/payload/info/total_token_usage") else {
                continue;
            };
            let input_total = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0);
            let cached = u
                .get("cached_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0)
                .min(input_total);
            let uncached = input_total.saturating_sub(cached);
            let output = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
            if input_total + output > 0 {
                // Frontier OpenAI prompt cache discount (~$2.25 saved per 1M cached input tokens)
                record_into_acc(acc, project_name, "Codex", uncached, cached, output, 2.25);
                break;
            }
        }
    }
}

fn scan_claude_projects(projects_dir: &Path, cutoff: SystemTime, acc: &mut HashMap<String, ProjectAcc>) {
    let mut files = Vec::new();
    collect_recent_jsonl(projects_dir, cutoff, &mut files, 0);
    files.sort_by_key(|(t, _)| std::cmp::Reverse(*t));

    for (_, path) in files.into_iter().take(MAX_CLAUDE_FILES) {
        let Ok(mut f) = std::fs::File::open(&path) else {
            continue;
        };
        let Ok(meta) = f.metadata() else { continue };
        let len = meta.len();
        if len == 0 {
            continue;
        }
        if len > CLAUDE_MAX_FILE_BYTES {
            let _ = f.seek(SeekFrom::Start(len - CLAUDE_MAX_FILE_BYTES));
        }
        let reader = BufReader::new(f);

        let fallback_slug = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("Claude Project");
        let mut project_name = if fallback_slug.contains("omb-claude-background") {
            "Background Tasks".to_string()
        } else {
            fallback_slug
                .rsplit('-')
                .find(|s| !s.is_empty())
                .unwrap_or(fallback_slug)
                .to_string()
        };
        let mut got_cwd = false;

        let mut file_uncached = 0u64;
        let mut file_cached = 0u64;
        let mut file_out = 0u64;

        for line in reader.lines().map_while(Result::ok) {
            if !got_cwd && line.contains("\"cwd\"")
                && let Ok(v) = serde_json::from_str::<Value>(&line)
                && let Some(cwd) = v.get("cwd").and_then(Value::as_str)
            {
                project_name = clean_project_display_name(cwd);
                got_cwd = true;
            }
            if !line.contains("\"usage\"") {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let Some(u) = v.pointer("/message/usage").or_else(|| v.get("usage")) else {
                continue;
            };
            let uncached = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0)
                + u.get("cache_creation_input_tokens")
                    .and_then(Value::as_u64)
                    .unwrap_or(0);
            let cached = u
                .get("cache_read_input_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let out = u.get("output_tokens").and_then(Value::as_u64).unwrap_or(0);
            file_uncached = file_uncached.saturating_add(uncached);
            file_cached = file_cached.saturating_add(cached);
            file_out = file_out.saturating_add(out);
        }

        if file_uncached + file_cached + file_out > 0 {
            // Anthropic Sonnet/Opus cache read saves 90% (~$2.70 per 1M cached input tokens)
            record_into_acc(
                acc,
                project_name,
                "Claude Code",
                file_uncached,
                file_cached,
                file_out,
                2.70,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_clean_project_names_from_windows_and_unix_cwds() {
        assert_eq!(
            clean_project_display_name(r"C:\Users\Administrator\.gemini\antigravity\scratch\quotatray"),
            "quotatray"
        );
        assert_eq!(
            clean_project_display_name("/home/dev/projects/starrift-lone/"),
            "starrift-lone"
        );
        assert_eq!(
            clean_project_display_name(r"C:\Users\ADMINI~1\AppData\Local\Temp\omb-claude-background-0qzYFj"),
            "Background Tasks"
        );
    }
}
