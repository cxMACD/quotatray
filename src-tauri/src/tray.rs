use crate::model::{ProviderSnapshot, ProviderStatus, QuotaWindow};

pub const ICON_SIZE: u32 = 32;

/// Computes the representative `(used_percent, label)` for a single provider across its windows.
///
/// For multi-pool providers whose window IDs carry `<Pool>:<window>` prefixes (such as Antigravity's
/// independent `Gemini` and `Claude & GPT` pools), if one sub-pool is 100% depleted (`>= 99.5%`) while
/// another pool still has available quota (`< 99.5%`), the summary tracks the **usable** pool so an
/// exhausted secondary pool never pins the tray gauge & desktop bar at `0%` for the rest of the week.
pub fn provider_representative(windows: &[QuotaWindow]) -> Option<(f64, String)> {
    let mut pools: Vec<(String, f64, String)> = Vec::new();
    for w in windows {
        let Some(p) = w.used_percent else { continue };
        let pool_key = w
            .id
            .split_once(':')
            .map(|(k, _)| k.to_string())
            .unwrap_or_else(|| "_single".to_string());
        if let Some(entry) = pools.iter_mut().find(|(k, _, _)| k == &pool_key) {
            if p > entry.1 {
                entry.1 = p;
                entry.2 = w.label.clone();
            }
        } else {
            pools.push((pool_key, p, w.label.clone()));
        }
    }
    if pools.is_empty() {
        return None;
    }
    let has_usable = pools.iter().any(|(_, p, _)| *p < 99.5);
    pools
        .into_iter()
        .filter(|(_, p, _)| !has_usable || *p < 99.5)
        .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(_, p, lbl)| (p, lbl))
}

/// Highest representative used percentage across all healthy providers, plus a label for the tooltip.
pub fn tightest(snaps: &[ProviderSnapshot]) -> Option<(f64, String)> {
    snaps
        .iter()
        .filter(|s| s.status == ProviderStatus::Ok)
        .filter_map(|s| {
            provider_representative(&s.windows).map(|(p, lbl)| (p, format!("{} · {lbl}", s.name)))
        })
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal))
}

#[cfg(test)]
pub fn tooltip(snaps: &[ProviderSnapshot]) -> String {
    tooltip_localized(snaps, false)
}

pub fn tooltip_localized(snaps: &[ProviderSnapshot], is_en: bool) -> String {
    let mut lines = vec!["QuotaTray".to_string()];
    for s in snaps.iter().filter(|s| s.status == ProviderStatus::Ok) {
        match provider_representative(&s.windows) {
            Some((p, lbl)) => lines.push(format!("{}: {:.0}% {lbl}", s.name, p)),
            None => {
                if let Some(d) = s.windows.first().and_then(|w| w.detail.clone()) {
                    lines.push(format!("{}: {}", s.name, d));
                }
            }
        }
    }
    if lines.len() == 1 {
        lines.push(if is_en {
            "No active quota data yet".into()
        } else {
            "暂无可用额度数据".into()
        });
    }
    // Windows truncates tray tooltips at 127 UTF-16 units.
    let mut text = lines.join("\n");
    while text.encode_utf16().count() > 127 {
        text.pop();
    }
    text
}

pub fn color_for(pct: Option<f64>, warn: f64, critical: f64) -> [u8; 3] {
    match pct {
        None => [140, 145, 156],
        Some(p) if p >= critical => [239, 68, 68],
        Some(p) if p >= warn => [245, 158, 11],
        Some(_) => [76, 139, 245],
    }
}

/// Renders a crisp ring gauge: dark track, coloured arc clockwise from 12 o'clock proportional to usage.
pub fn render_icon(pct: Option<f64>, warn: f64, critical: f64) -> Vec<u8> {
    let n = ICON_SIZE as i32;
    let mut buf = vec![0u8; (n * n * 4) as usize];
    let c = (n as f64 - 1.0) / 2.0;
    let (outer, inner) = (c + 0.5, c - 5.2);
    let frac = pct.map(|p| p.clamp(0.0, 100.0) / 100.0).unwrap_or(0.0);
    let col = color_for(pct, warn, critical);
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f64 - c, y as f64 - c);
            let r = (dx * dx + dy * dy).sqrt();
            // Cheap anti-aliasing on both edges.
            let alpha = (outer - r).clamp(0.0, 1.0) * (r - inner).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let angle = (dx.atan2(-dy) / std::f64::consts::TAU).rem_euclid(1.0);
            let rgb = if angle <= frac && frac > 0.0 { col } else { [90, 90, 100] };
            let i = ((y * n + x) * 4) as usize;
            buf[i..i + 3].copy_from_slice(&rgb);
            buf[i + 3] = (alpha * 255.0) as u8;
        }
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::QuotaWindow;

    fn s(id: &str, ok: bool, pct: f64) -> ProviderSnapshot {
        ProviderSnapshot {
            id: id.into(),
            name: id.into(),
            category: "ide".into(),
            plan: None,
            source: String::new(),
            status: if ok { ProviderStatus::Ok } else { ProviderStatus::Error { message: "x".into() } },
            windows: vec![QuotaWindow::percent("w", "w", pct)],
            fetched_at: 0,
            stale: false,
            stale_reason: None,
        }
    }

    #[test]
    fn tightest_ignores_errors() {
        let t = tightest(&[s("a", true, 30.0), s("b", false, 99.0), s("c", true, 70.0)]).unwrap();
        assert_eq!(t.0, 70.0);
        assert!(tightest(&[]).is_none());
    }

    #[test]
    fn antigravity_exhausted_claude_pool_yields_to_usable_gemini_pool() {
        let wins = vec![
            QuotaWindow::percent("Gemini:5h", "5h (Gemini)", 34.7),
            QuotaWindow::percent("Gemini:weekly", "周限 (Gemini)", 69.4),
            QuotaWindow::percent("Claude & GPT:5h", "5h (Claude & GPT)", 100.0),
            QuotaWindow::percent("Claude & GPT:weekly", "周限 (Claude & GPT)", 100.0),
        ];
        let (used, lbl) = provider_representative(&wins).unwrap();
        assert!((used - 69.4).abs() < 0.01);
        assert_eq!(lbl, "周限 (Gemini)");
    }

    #[test]
    fn tooltip_fits_windows_limit() {
        let many: Vec<_> = (0..20).map(|i| s(&format!("provider-{i}"), true, 50.0)).collect();
        assert!(tooltip(&many).encode_utf16().count() <= 127);
    }

    #[test]
    fn icon_has_expected_size_and_colour() {
        let px = render_icon(Some(100.0), 80.0, 95.0);
        assert_eq!(px.len(), (ICON_SIZE * ICON_SIZE * 4) as usize);
        // Top-centre pixel of the ring must carry the red "critical" colour.
        let i = ((ICON_SIZE + ICON_SIZE / 2) * 4) as usize;
        assert_eq!(&px[i..i + 3], &[239, 68, 68]);
        // Centre is transparent.
        let c = ((ICON_SIZE / 2 * ICON_SIZE + ICON_SIZE / 2) * 4) as usize;
        assert_eq!(px[c + 3], 0);
    }
}
