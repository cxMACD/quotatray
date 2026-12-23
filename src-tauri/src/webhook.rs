//! Remote Rate-Limit & Recovery Webhook Push (`11A`).
//!
//! Auto-adapts JSON payload format for:
//! - **Feishu / Lark** (`open.feishu.cn` / `open.larksuite.com` -> `{"msg_type":"text","content":{"text":...}}`)
//! - **DingTalk** (`oapi.dingtalk.com` -> `{"msgtype":"text","text":{"content":...}}`)
//! - **Enterprise WeChat (WeCom)** (`qyapi.weixin.qq.com` -> `{"msgtype":"text","text":{"content":...}}`)
//! - **Bark (iOS)** (`api.day.app` -> `{"title":...,"body":...,"group":"QuotaTray"}`)
//! - **Generic / Discord / Slack** (`hooks.slack.com` / `discord.com/api/webhooks` / custom JSON)

use crate::model::redact_secrets;
use serde_json::{json, Value};
use std::time::Duration;

pub fn build_webhook_payload(webhook_url: &str, title: &str, body: &str) -> Value {
    let clean_title = redact_secrets(title);
    let clean_body = redact_secrets(body);
    let combined = format!("【QuotaTray】{clean_title}\n{clean_body}");
    let u = webhook_url.to_ascii_lowercase();

    if u.contains("feishu.cn") || u.contains("larksuite.com") {
        json!({
            "msg_type": "text",
            "content": { "text": combined }
        })
    } else if u.contains("dingtalk.com") || u.contains("qyapi.weixin.qq.com") {
        json!({
            "msgtype": "text",
            "text": { "content": combined }
        })
    } else if u.contains("discord.com/api/webhooks") {
        json!({
            "content": combined
        })
    } else if u.contains("hooks.slack.com") {
        json!({
            "text": combined
        })
    } else {
        // Bark (`api.day.app/<key>`) and generic automation webhooks (n8n / Zapier / custom)
        json!({
            "title": clean_title,
            "body": clean_body,
            "text": combined,
            "group": "QuotaTray"
        })
    }
}

pub async fn push_webhook(
    http: &reqwest::Client,
    webhook_url: &str,
    title: &str,
    body: &str,
) -> Result<(), String> {
    let url = webhook_url.trim();
    if url.is_empty() {
        return Err("尚未填写 Webhook URL".into());
    }
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("Webhook URL 需以 https:// 或 http:// 开头".into());
    }

    let payload = build_webhook_payload(url, title, body);
    let resp = http
        .post(url)
        .timeout(Duration::from_secs(8))
        .json(&payload)
        .send()
        .await
        .map_err(|e| format!("Webhook 推送连接失败: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Webhook 服务返回 HTTP {}", resp.status()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_feishu_dingtalk_and_generic_payloads_with_secret_redaction() {
        let feishu = build_webhook_payload(
            "https://open.feishu.cn/open-apis/bot/v2/hook/abc",
            "限流告警：阿里云",
            "5h 窗口已耗尽 sk-secret1234567890",
        );
        assert_eq!(feishu["msg_type"], "text");
        let txt = feishu["content"]["text"].as_str().unwrap();
        assert!(txt.contains("阿里云"));
        assert!(!txt.contains("secret1234567890"));

        let ding = build_webhook_payload(
            "https://oapi.dingtalk.com/robot/send?access_token=1",
            "回血通知",
            "已解封",
        );
        assert_eq!(ding["msgtype"], "text");
    }
}
