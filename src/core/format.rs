use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

/// Display unit system for file and directory sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizeUnit {
    /// IEC binary units (1 KiB = 1,024 B)
    #[default]
    Binary,
    /// SI decimal units (1 KB = 1,000 B)
    Decimal,
}

/// Which size metric to prioritize across charts and tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SizeMode {
    /// Apparent logical byte length of files
    #[default]
    Logical,
    /// Actual allocated disk space (block/cluster aligned)
    Allocated,
}

/// Format a byte count into a human-readable string (e.g., `1.42 GiB` or `1.53 GB`).
pub fn format_bytes(bytes: u64, unit: SizeUnit) -> String {
    let (base, suffixes): (f64, &[&str]) = match unit {
        SizeUnit::Binary => (1024.0, &["B", "KiB", "MiB", "GiB", "TiB", "PiB"]),
        SizeUnit::Decimal => (1000.0, &["B", "KB", "MB", "GB", "TB", "PB"]),
    };

    if bytes < base as u64 {
        return format!("{bytes} B");
    }

    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= base && idx + 1 < suffixes.len() {
        value /= base;
        idx += 1;
    }

    if value >= 100.0 {
        format!("{value:.1} {}", suffixes[idx])
    } else {
        format!("{value:.2} {}", suffixes[idx])
    }
}

/// Format an integer with comma thousands separators (e.g., `1,234,567`).
pub fn format_count(n: u64) -> String {
    let s = n.to_string();
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + len / 3);
    for (i, &b) in bytes.iter().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(b as char);
    }
    out
}

/// Format a Unix timestamp (seconds) into a compact local date-time string.
pub fn format_timestamp(ts: Option<i64>) -> String {
    match ts {
        Some(secs) => {
            if let Some(utc) = DateTime::<Utc>::from_timestamp(secs, 0) {
                let local: DateTime<Local> = utc.into();
                local.format("%Y-%m-%d %H:%M").to_string()
            } else {
                "—".to_string()
            }
        }
        None => "—".to_string(),
    }
}

/// Format a duration in milliseconds into a concise human string.
pub fn format_duration_ms(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} ms")
    } else if ms < 60_000 {
        format!("{:.2} s", ms as f64 / 1000.0)
    } else {
        let secs = ms / 1000;
        let mins = secs / 60;
        let rem = secs % 60;
        format!("{mins}m {rem:02}s")
    }
}

/// Format percentage cleanly.
pub fn format_percent(part: u64, total: u64) -> String {
    if total == 0 {
        return "0.0%".to_string();
    }
    let pct = (part as f64 / total as f64) * 100.0;
    if pct >= 99.95 {
        "100%".to_string()
    } else if pct < 0.05 && part > 0 {
        "<0.1%".to_string()
    } else {
        format!("{pct:.1}%")
    }
}

/// Parse human size strings like "10MB", "1.5GiB", "500K" into bytes.
pub fn parse_size_filter(input: &str) -> Option<u64> {
    let trimmed = input.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    let num_end = trimmed
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(trimmed.len());
    let num: f64 = trimmed[..num_end].parse().ok()?;
    let suffix = trimmed[num_end..].trim();
    let mult: f64 = match suffix {
        "" | "b" => 1.0,
        "k" | "kb" => 1_000.0,
        "kib" => 1_024.0,
        "m" | "mb" => 1_000_000.0,
        "mib" => 1_048_576.0,
        "g" | "gb" => 1_000_000_000.0,
        "gib" => 1_073_741_824.0,
        "t" | "tb" => 1_000_000_000_000.0,
        "tib" => 1_099_511_627_776.0,
        _ => return None,
    };
    Some((num * mult).max(0.0) as u64)
}
