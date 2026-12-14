//! The level summary (port of `src/ui/summary.ts`).

use wolfs_sim::sim::Stats;

use super::text;

/// `m:ss`, seconds floored; negative or non-finite input gives `0:00`.
pub fn format_time(sec: f64) -> String {
    let s = if sec.is_finite() && sec > 0.0 { sec.floor() as u64 } else { 0 };
    format!("{}:{:02}", s / 60, s % 60)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SummaryRow {
    pub label: &'static str,
    pub value: String,
}

/// Time, Kills x/y, Secrets x/y (no points).
pub fn summary_rows(stats: &Stats, time_sec: f64) -> Vec<SummaryRow> {
    vec![
        SummaryRow { label: text::TIME, value: format_time(time_sec) },
        SummaryRow { label: text::KILLS, value: format!("{}/{}", stats.kills, stats.enemies) },
        SummaryRow { label: text::SECRETS, value: format!("{}/{}", stats.secrets, stats.secrets_total) },
    ]
}
