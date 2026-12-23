//! Official AI Upstream Service Incident / Outage Radar (`14A`, inspired by `steipete/CodexBar`).
//!
//! Polls public Statuspage `/api/v2/status.json` endpoints with a 5-minute TTL cache so developers
//! immediately know whether an API failure is their own rate-limit vs an official upstream outage!

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

const INCIDENT_CACHE_TTL: Duration = Duration::from_secs(300);

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UpstreamIncident {
    /// "minor" | "major" | "critical"
    pub indicator: String,
    pub description: String,
    pub status_url: String,
}

#[derive(Default)]
pub struct IncidentRadar {
    last_checked: Mutex<Option<(Instant, HashMap<String, UpstreamIncident>)>>,
}

const STATUS_FEEDS: &[(&str, &str, &[&str])] = &[
    (
        "https://status.anthropic.com/api/v2/status.json",
        "https://status.anthropic.com",
        &["claude", "claude-web"],
    ),
    (
        "https://status.openai.com/api/v2/status.json",
        "https://status.openai.com",
        &["chatgpt-web", "codex"],
    ),
    (
        "https://status.cursor.com/api/v2/status.json",
        "https://status.cursor.com",
        &["cursor"],
    ),
    (
        "https://www.githubstatus.com/api/v2/status.json",
        "https://www.githubstatus.com",
        &["copilot"],
    ),
    (
        "https://status.deepseek.com/api/v2/status.json",
        "https://status.deepseek.com",
        &["deepseek"],
    ),
];

pub fn parse_statuspage_json(body: &Value, status_url: &str) -> Option<UpstreamIncident> {
    let ind = body
        .pointer("/status/indicator")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .trim()
        .to_ascii_lowercase();
    if ind == "none" || ind.is_empty() {
        return None;
    }
    let desc = body
        .pointer("/status/description")
        .and_then(Value::as_str)
        .unwrap_or("Upstream service degradation reported")
        .trim()
        .to_string();
    Some(UpstreamIncident {
        indicator: ind,
        description: desc,
        status_url: status_url.to_string(),
    })
}

impl IncidentRadar {
    pub async fn check_active_incidents(
        &self,
        http: &reqwest::Client,
        enabled_ids: &[String],
    ) -> HashMap<String, UpstreamIncident> {
        {
            let guard = self.last_checked.lock().await;
            if let Some((ts, ref cached)) = *guard
                && ts.elapsed() < INCIDENT_CACHE_TTL
            {
                return cached.clone();
            }
        }

        let active_feeds: Vec<_> = STATUS_FEEDS
            .iter()
            .filter(|(_, _, targets)| {
                targets
                    .iter()
                    .any(|t| enabled_ids.iter().any(|e| e == t))
            })
            .collect();

        let futs = active_feeds.into_iter().map(|(api_url, page_url, targets)| {
            let client = http.clone();
            async move {
                let resp = client
                    .get(*api_url)
                    .timeout(Duration::from_secs(4))
                    .send()
                    .await
                    .ok()?;
                if !resp.status().is_success() {
                    return None;
                }
                let val: Value = resp.json().await.ok()?;
                let inc = parse_statuspage_json(&val, page_url)?;
                Some((*targets, inc))
            }
        });

        let results = futures::future::join_all(futs).await;
        let mut map = HashMap::new();
        for (targets, inc) in results.into_iter().flatten() {
            for t in targets {
                map.insert((*t).to_string(), inc.clone());
            }
        }

        let mut guard = self.last_checked.lock().await;
        *guard = Some((Instant::now(), map.clone()));
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_statuspage_healthy_vs_degraded_states() {
        let healthy = json!({"status": {"indicator": "none", "description": "All Systems Operational"}});
        assert!(parse_statuspage_json(&healthy, "https://status.anthropic.com").is_none());

        let major = json!({"status": {"indicator": "major", "description": "Elevated error rates on Claude API"}});
        let inc = parse_statuspage_json(&major, "https://status.anthropic.com").unwrap();
        assert_eq!(inc.indicator, "major");
        assert!(inc.description.contains("Elevated error rates"));
    }
}
