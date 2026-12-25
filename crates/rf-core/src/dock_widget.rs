//! Declarative Dock widgets (schema v1): wire DTOs, strict boundary validation,
//! Arabic/RTL-safe text sanitization, and pure countdown formatting.
//!
//! WHY: external add-ons stay out-of-process (docs/addons.md) and write one small atomic
//! JSON file per widget into `<addons_root>/dock-widgets/<id>.json`. Keeping the parser,
//! caps, sanitization, and countdown math here lets Windows, Linux, and macOS share one
//! contract and lets every edge case be unit-tested without starting GPUI or Win32.

use serde::Deserialize;

/// Current wire schema version. Unknown fields are ignored so v1 stays additive.
pub const SCHEMA_VERSION: u32 = 1;
/// Hard ceiling for one widget JSON file before parsing.
pub const MAX_PAYLOAD_BYTES: usize = 16 * 1024;
/// Maximum number of external widgets shown on the Dock at once.
pub const MAX_WIDGETS: usize = 4;
/// Maximum number of schedule/info rows rendered in a widget flyout panel.
pub const MAX_PANEL_ROWS: usize = 16;

pub const MIN_TTL_SECS: u64 = 15;
pub const MAX_TTL_SECS: u64 = 300;
pub const DEFAULT_TTL_SECS: u64 = 120;
/// Allowed forward clock skew when validating `updated_at_unix`.
pub const MAX_FUTURE_SKEW_SECS: i64 = 60;

pub const MAX_ID_LEN: usize = 32;
pub const MAX_TITLE_CHARS: usize = 48;
pub const MAX_PILL_CHARS: usize = 24;
pub const MAX_TOOLTIP_CHARS: usize = 160;
pub const MAX_HEADER_CHARS: usize = 48;
pub const MAX_SUBTITLE_CHARS: usize = 80;
pub const MAX_ROW_LABEL_CHARS: usize = 48;
pub const MAX_ROW_VALUE_CHARS: usize = 32;
pub const MAX_BADGE_CHARS: usize = 16;
pub const MAX_ACTION_LABEL_CHARS: usize = 32;
pub const MAX_ACTION_SLUG_LEN: usize = 32;

pub const MIN_WIDTH_UNITS_FLOOR: f32 = 32.0;
pub const MIN_WIDTH_UNITS_CEIL: f32 = 220.0;

const DEFAULT_EXPIRED_TEXT: &str = "Now";
const MAX_SHOW_SECONDS_UNDER_SECS: u32 = 3600;

fn default_ttl() -> u64 {
    DEFAULT_TTL_SECS
}

// ---- Wire DTOs (v1, forward-compatible) ----

#[derive(Clone, Debug, Deserialize)]
pub struct WidgetFileV1 {
    pub version: u32,
    pub id: String,
    pub pid: u32,
    pub pid_start_unix_ms: i64,
    pub updated_at_unix: i64,
    #[serde(default = "default_ttl")]
    pub ttl_secs: u64,
    pub title: String,
    #[serde(default)]
    pub dir: WidgetDir,
    #[serde(default)]
    pub slot: WidgetSlot,
    #[serde(default)]
    pub position: WidgetPosition,
    #[serde(default)]
    pub order: i32,
    pub pill: PillDto,
    #[serde(default)]
    pub panel: Option<PanelDto>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetDir {
    #[default]
    Auto,
    Ltr,
    Rtl,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSlot {
    #[default]
    Right,
    Left,
    /// Unknown future slots map cleanly to `Right` during v1 validation.
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetPosition {
    Start,
    #[default]
    Before,
    After,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetTextSize {
    #[default]
    Normal,
    Large,
    Xlarge,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CountdownFormat {
    #[default]
    Hm,
    Colon,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IconTint {
    #[default]
    Default,
    Accent,
    Muted,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CountdownDto {
    pub target_unix: i64,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub expired_text: Option<String>,
    #[serde(default)]
    pub show_seconds_under_secs: u32,
    #[serde(default)]
    pub format: CountdownFormat,
    #[serde(default)]
    pub unit_h: Option<String>,
    #[serde(default)]
    pub unit_m: Option<String>,
    #[serde(default)]
    pub unit_s: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PillDto {
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub icon_tint: IconTint,
    pub primary_text: String,
    #[serde(default)]
    pub secondary_text: Option<String>,
    #[serde(default)]
    pub countdown: Option<CountdownDto>,
    #[serde(default)]
    pub min_width_units: Option<f32>,
    #[serde(default)]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub text_size: WidgetTextSize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowState {
    #[default]
    Normal,
    Passed,
    Current,
    Next,
    Muted,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PanelRowDto {
    pub label: String,
    pub value: String,
    #[serde(default)]
    pub state: RowState,
    #[serde(default)]
    pub badge: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FooterActionDto {
    pub label: String,
    pub action: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PanelDto {
    pub header: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub countdown_label: Option<String>,
    #[serde(default)]
    pub countdown_target_unix: Option<i64>,
    #[serde(default)]
    pub rows: Vec<PanelRowDto>,
    #[serde(default)]
    pub footer_action: Option<FooterActionDto>,
    #[serde(default)]
    pub text_size: WidgetTextSize,
}

// ---- Validated domain types ----

/// Closed icon allowlist mapped to `rf_ui::IconName` in `rf-app`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WidgetIcon {
    Moon,
    Sun,
    Sunset,
    SunMoon,
    CloudSun,
    CloudMoon,
    Clock,
    Timer,
    Bell,
    BellOff,
    Calendar,
    CalendarClock,
    Sparkles,
    Star,
    Puzzle,
}

impl WidgetIcon {
    pub fn parse(name: &str) -> WidgetIcon {
        match name.trim().to_ascii_lowercase().as_str() {
            "moon" => WidgetIcon::Moon,
            "sun" => WidgetIcon::Sun,
            "sunset" => WidgetIcon::Sunset,
            "sun-moon" | "sun_moon" | "sunmoon" => WidgetIcon::SunMoon,
            "cloud-sun" | "cloud_sun" | "cloudsun" => WidgetIcon::CloudSun,
            "cloud-moon" | "cloud_moon" | "cloudmoon" => WidgetIcon::CloudMoon,
            "clock" => WidgetIcon::Clock,
            "timer" => WidgetIcon::Timer,
            "bell" => WidgetIcon::Bell,
            "bell-off" | "bell_off" | "belloff" => WidgetIcon::BellOff,
            "calendar" => WidgetIcon::Calendar,
            "calendar-clock" | "calendar_clock" | "calendarclock" => WidgetIcon::CalendarClock,
            "sparkles" => WidgetIcon::Sparkles,
            "star" => WidgetIcon::Star,
            _ => WidgetIcon::Puzzle,
        }
    }
}

/// Safe, allowlisted action trigger sent back to the trusted add-on binary.
/// Payloads can never carry executable paths, shell commands, or arbitrary argv.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ValidatedAction {
    OpenSettings,
    Custom(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedCountdown {
    pub target_unix: i64,
    pub prefix: String,
    pub expired_text: String,
    pub show_seconds_under_secs: u32,
    pub format: CountdownFormat,
    pub unit_h: String,
    pub unit_m: String,
    pub unit_s: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValidatedPill {
    pub icon: Option<WidgetIcon>,
    pub icon_tint: IconTint,
    pub primary_text: String,
    pub secondary_text: Option<String>,
    pub countdown: Option<ValidatedCountdown>,
    pub min_width_units: Option<f32>,
    pub tooltip: Option<String>,
    pub text_size: WidgetTextSize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedRow {
    pub label: String,
    pub value: String,
    pub state: RowState,
    pub badge: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedFooterAction {
    pub label: String,
    pub action: ValidatedAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidatedPanel {
    pub header: String,
    pub subtitle: Option<String>,
    pub countdown_label: Option<String>,
    pub countdown_target_unix: Option<i64>,
    pub rows: Vec<ValidatedRow>,
    pub footer_action: Option<ValidatedFooterAction>,
    pub text_size: WidgetTextSize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ValidatedWidget {
    pub id: String,
    pub pid: u32,
    pub pid_start_unix_ms: i64,
    pub updated_at_unix: i64,
    pub ttl_secs: u64,
    pub title: String,
    pub dir: WidgetDir,
    pub slot: WidgetSlot,
    pub position: WidgetPosition,
    pub order: i32,
    pub pill: ValidatedPill,
    pub panel: Option<ValidatedPanel>,
}

impl ValidatedWidget {
    /// Returns true when the widget should be rendered right-to-left.
    pub fn is_rtl(&self) -> bool {
        match self.dir {
            WidgetDir::Rtl => true,
            WidgetDir::Ltr => false,
            WidgetDir::Auto | WidgetDir::Other => {
                text_has_rtl(&self.pill.primary_text)
                    || self.panel.as_ref().is_some_and(|p| text_has_rtl(&p.header))
            }
        }
    }
}

/// True when `s` contains characters in standard Hebrew/Arabic/Syriac/Thaana RTL Unicode blocks.
pub fn text_has_rtl(s: &str) -> bool {
    s.chars().any(|c| matches!(c as u32, 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFF))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WidgetError {
    PayloadTooLarge,
    InvalidFilenameId,
    InvalidJson(String),
    UnsupportedVersion(u32),
    IdMismatch,
    InvalidPid,
    Expired,
    EmptyPill,
}

impl std::fmt::Display for WidgetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WidgetError::PayloadTooLarge => write!(f, "widget payload exceeds {MAX_PAYLOAD_BYTES} bytes"),
            WidgetError::InvalidFilenameId => write!(f, "widget filename stem is not a valid id"),
            WidgetError::InvalidJson(msg) => write!(f, "invalid widget json: {msg}"),
            WidgetError::UnsupportedVersion(v) => write!(f, "unsupported widget schema version {v}"),
            WidgetError::IdMismatch => write!(f, "widget id does not match filename"),
            WidgetError::InvalidPid => write!(f, "widget pid must be non-zero"),
            WidgetError::Expired => write!(f, "widget payload TTL has expired"),
            WidgetError::EmptyPill => write!(f, "widget pill has neither text nor countdown"),
        }
    }
}

impl std::error::Error for WidgetError {}

// ---- Validation & sanitization helpers ----

/// Valid widget ID: 1..=32 ASCII bytes, starting with `[a-z0-9]`, followed by `[a-z0-9_-]`.
/// Rejects separators, dots, uppercase ambiguity, and NTFS tricks.
pub fn valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_ID_LEN {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes[1..].iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_')
}

/// Strictly parses `"open_settings"` or `"custom:<slug>"` (`[a-z0-9_-]`, 1..=32 bytes).
pub fn parse_action(raw: &str) -> Option<ValidatedAction> {
    let trimmed = raw.trim();
    if trimmed == "open_settings" {
        return Some(ValidatedAction::OpenSettings);
    }
    let slug = trimmed.strip_prefix("custom:")?;
    let bytes = slug.as_bytes();
    if bytes.is_empty() || bytes.len() > MAX_ACTION_SLUG_LEN {
        return None;
    }
    if bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-' || *b == b'_') {
        Some(ValidatedAction::Custom(slug.to_string()))
    } else {
        None
    }
}

/// True only for Trojan-Source bidi override, embedding, and isolate controls.
/// Normal Arabic/RTL text, diacritics, ALM (U+061C), LRM/RLM (U+200E/U+200F),
/// and ZWJ/ZWNJ (U+200D/U+200C) are intentionally preserved.
pub fn is_bidi_spoof(c: char) -> bool {
    matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// Strips C0/C1 controls (turning `\r`, `\n`, `\t` into spaces) and bidi spoofing
/// overrides, collapses repeated ASCII spaces, trims, and truncates on char boundaries.
pub fn sanitize_text(input: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let mut cleaned = String::with_capacity(input.len().min(max_chars.saturating_mul(4)));
    let mut prev_space = true;
    for ch in input.chars() {
        if is_bidi_spoof(ch) {
            continue;
        }
        if matches!(ch, '\r' | '\n' | '\t' | ' ') {
            if !prev_space {
                cleaned.push(' ');
                prev_space = true;
            }
            continue;
        }
        if ch.is_control() {
            continue;
        }
        cleaned.push(ch);
        prev_space = false;
    }
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    if max_chars == 1 {
        return trimmed.chars().next().map(|c| c.to_string()).unwrap_or_default();
    }
    let mut out: String = trimmed.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

fn sanitize_optional_text(input: Option<&str>, max_chars: usize) -> Option<String> {
    let s = sanitize_text(input?, max_chars);
    (!s.is_empty()).then_some(s)
}

/// Preserves a trailing space on countdown prefixes like `"in "` after sanitizing.
fn sanitize_prefix(input: Option<&str>, max_chars: usize) -> String {
    let Some(raw) = input else { return String::new() };
    let had_trailing_space = raw.ends_with(' ');
    let mut s = sanitize_text(raw, max_chars);
    if had_trailing_space && !s.is_empty() && s.chars().count() < max_chars {
        s.push(' ');
    }
    s
}

/// Validates and sanitizes raw bytes read from `<addons_root>/dock-widgets/<filename_stem>.json`.
pub fn validate_widget(filename_stem: &str, bytes: &[u8], now_unix: i64) -> Result<ValidatedWidget, WidgetError> {
    if bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(WidgetError::PayloadTooLarge);
    }
    if !valid_id(filename_stem) {
        return Err(WidgetError::InvalidFilenameId);
    }
    let dto: WidgetFileV1 = serde_json::from_slice(bytes).map_err(|e| WidgetError::InvalidJson(e.to_string()))?;
    if dto.version != SCHEMA_VERSION {
        return Err(WidgetError::UnsupportedVersion(dto.version));
    }
    if dto.id != filename_stem {
        return Err(WidgetError::IdMismatch);
    }
    if dto.pid == 0 {
        return Err(WidgetError::InvalidPid);
    }
    let ttl_secs = dto.ttl_secs.clamp(MIN_TTL_SECS, MAX_TTL_SECS);
    // Reject stale payloads and implausibly future-dated heartbeats that would bypass TTL.
    let expires_at = dto.updated_at_unix.saturating_add(ttl_secs as i64);
    let max_updated = now_unix.saturating_add(MAX_FUTURE_SKEW_SECS);
    if now_unix > expires_at || dto.updated_at_unix > max_updated {
        return Err(WidgetError::Expired);
    }

    let sanitize_unit = |raw: Option<&str>, fallback: &str| -> String {
        let s = raw.map(|u| sanitize_text(u, 6)).unwrap_or_default();
        if s.is_empty() { fallback.to_string() } else { s }
    };

    let primary_text = sanitize_text(&dto.pill.primary_text, MAX_PILL_CHARS);
    let countdown = dto.pill.countdown.map(|c| {
        let expired = sanitize_text(c.expired_text.as_deref().unwrap_or(DEFAULT_EXPIRED_TEXT), MAX_PILL_CHARS);
        ValidatedCountdown {
            target_unix: c.target_unix,
            prefix: sanitize_prefix(c.prefix.as_deref(), MAX_PILL_CHARS / 2),
            expired_text: if expired.is_empty() { DEFAULT_EXPIRED_TEXT.to_string() } else { expired },
            show_seconds_under_secs: c.show_seconds_under_secs.min(MAX_SHOW_SECONDS_UNDER_SECS),
            format: match c.format {
                CountdownFormat::Other => CountdownFormat::Hm,
                other => other,
            },
            unit_h: sanitize_unit(c.unit_h.as_deref(), "h"),
            unit_m: sanitize_unit(c.unit_m.as_deref(), "m"),
            unit_s: sanitize_unit(c.unit_s.as_deref(), "s"),
        }
    });
    if primary_text.is_empty() && countdown.is_none() {
        return Err(WidgetError::EmptyPill);
    }

    let icon = dto.pill.icon.as_deref().and_then(|raw| {
        let t = raw.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("none") {
            None
        } else {
            Some(WidgetIcon::parse(t))
        }
    });
    let icon_tint = match dto.pill.icon_tint {
        IconTint::Other => IconTint::Default,
        other => other,
    };
    let min_width_units = dto.pill.min_width_units.filter(|w| w.is_finite() && *w > 0.0).map(|w| w.clamp(MIN_WIDTH_UNITS_FLOOR, MIN_WIDTH_UNITS_CEIL));

    let pill = ValidatedPill {
        icon,
        icon_tint,
        primary_text,
        secondary_text: sanitize_optional_text(dto.pill.secondary_text.as_deref(), MAX_PILL_CHARS),
        countdown,
        min_width_units,
        tooltip: sanitize_optional_text(dto.pill.tooltip.as_deref(), MAX_TOOLTIP_CHARS),
        text_size: match dto.pill.text_size {
            WidgetTextSize::Other => WidgetTextSize::Normal,
            other => other,
        },
    };

    let title = {
        let t = sanitize_text(&dto.title, MAX_TITLE_CHARS);
        if t.is_empty() { dto.id.clone() } else { t }
    };

    let panel = dto.panel.map(|p| {
        let header = sanitize_text(&p.header, MAX_HEADER_CHARS);
        let rows = p
            .rows
            .into_iter()
            .take(MAX_PANEL_ROWS)
            .map(|r| ValidatedRow {
                label: sanitize_text(&r.label, MAX_ROW_LABEL_CHARS),
                value: sanitize_text(&r.value, MAX_ROW_VALUE_CHARS),
                state: match r.state {
                    RowState::Other => RowState::Normal,
                    other => other,
                },
                badge: sanitize_optional_text(r.badge.as_deref(), MAX_BADGE_CHARS),
            })
            .collect();
        let footer_action = p.footer_action.and_then(|fa| {
            let action = parse_action(&fa.action)?;
            let label = sanitize_text(&fa.label, MAX_ACTION_LABEL_CHARS);
            (!label.is_empty()).then_some(ValidatedFooterAction { label, action })
        });
        ValidatedPanel {
            header: if header.is_empty() { title.clone() } else { header },
            subtitle: sanitize_optional_text(p.subtitle.as_deref(), MAX_SUBTITLE_CHARS),
            countdown_label: sanitize_optional_text(p.countdown_label.as_deref(), MAX_HEADER_CHARS),
            countdown_target_unix: p.countdown_target_unix,
            rows,
            footer_action,
            text_size: match p.text_size {
                WidgetTextSize::Other => WidgetTextSize::Normal,
                other => other,
            },
        }
    });

    Ok(ValidatedWidget {
        id: dto.id,
        pid: dto.pid,
        pid_start_unix_ms: dto.pid_start_unix_ms,
        updated_at_unix: dto.updated_at_unix,
        ttl_secs,
        title,
        dir: match dto.dir {
            WidgetDir::Other => WidgetDir::Auto,
            other => other,
        },
        slot: match dto.slot {
            WidgetSlot::Left => WidgetSlot::Left,
            WidgetSlot::Right | WidgetSlot::Other => WidgetSlot::Right,
        },
        position: match dto.position {
            WidgetPosition::Other => WidgetPosition::Before,
            other => other,
        },
        order: dto.order,
        pill,
        panel,
    })
}

/// Deterministic ordering by `(order, id)`, capped at [`MAX_WIDGETS`].
pub fn sort_and_cap_widgets(widgets: &mut Vec<ValidatedWidget>) {
    widgets.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.id.cmp(&b.id)));
    widgets.truncate(MAX_WIDGETS);
}

// ---- Countdown formatting & scheduling ----

/// Formats remaining seconds as `HH:MM:SS` for open flyout panels; clamps `<= 0` to `00:00:00`.
pub fn format_countdown_hms(remaining_secs: i64) -> String {
    let total = remaining_secs.max(0);
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    format!("{h:02}:{m:02}:{s:02}")
}

/// Formats the compact pill countdown string.
/// Uses floor minutes (clamped to `>= 1m` when still positive and `< 1h`), localized units or `HH:MM`
/// colon format, switching to seconds only inside `show_seconds_under_secs`.
pub fn format_pill_countdown(spec: &ValidatedCountdown, now_unix: i64) -> String {
    let remaining = spec.target_unix.saturating_sub(now_unix);
    if remaining <= 0 {
        return spec.expired_text.clone();
    }
    let show_secs = spec.show_seconds_under_secs > 0 && remaining < i64::from(spec.show_seconds_under_secs);
    match spec.format {
        CountdownFormat::Colon => {
            if show_secs {
                format!("{}{}", spec.prefix, format_countdown_hms(remaining))
            } else {
                let hours = remaining / 3600;
                let mins = if hours == 0 { (remaining / 60).max(1) } else { (remaining % 3600) / 60 };
                format!("{}{hours:02}:{mins:02}", spec.prefix)
            }
        }
        CountdownFormat::Hm | CountdownFormat::Other => {
            if show_secs {
                if remaining < 60 {
                    format!("{}{remaining}{}", spec.prefix, spec.unit_s)
                } else {
                    let mins = remaining / 60;
                    let secs = remaining % 60;
                    format!("{}{mins}{} {secs:02}{}", spec.prefix, spec.unit_m, spec.unit_s)
                }
            } else if remaining < 3600 {
                let mins = (remaining / 60).max(1);
                format!("{}{mins}{}", spec.prefix, spec.unit_m)
            } else {
                let hours = remaining / 3600;
                let mins = (remaining % 3600) / 60;
                format!("{}{hours}{} {mins:02}{}", spec.prefix, spec.unit_h, spec.unit_m)
            }
        }
    }
}

/// Milliseconds until the next displayed pill countdown change. Returns `None` once expired.
pub fn next_countdown_tick_ms(spec: &ValidatedCountdown, now_unix_ms: i64) -> Option<u64> {
    let target_ms = spec.target_unix.saturating_mul(1000);
    let remaining_ms = target_ms.saturating_sub(now_unix_ms);
    if remaining_ms <= 0 {
        return None;
    }
    let seconds_window_ms = i64::from(spec.show_seconds_under_secs).saturating_mul(1000);
    if seconds_window_ms > 0 && remaining_ms <= seconds_window_ms {
        let rem = remaining_ms % 1000;
        let wait = if rem == 0 { 1000 } else { rem };
        return Some(wait.saturating_add(5) as u64);
    }
    let to_next_minute = {
        let rem = remaining_ms % 60_000;
        if rem == 0 { 60_000 } else { rem }
    };
    let (wait, pad) = if seconds_window_ms > 0 {
        let to_window = remaining_ms.saturating_sub(seconds_window_ms);
        if to_window > 0 && to_window <= to_next_minute {
            (to_window, 5)
        } else {
            (to_next_minute, 50)
        }
    } else {
        (to_next_minute, 50)
    };
    Some(wait.saturating_add(pad) as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_766_618_400;

    fn sample_prayer_json() -> String {
        serde_json::json!({
            "version": 1,
            "id": "rustyfiles-prayer",
            "pid": 18420,
            "pid_start_unix_ms": 1_766_617_200_123_i64,
            "updated_at_unix": NOW,
            "ttl_secs": 120,
            "title": "Prayer Times",
            "slot": "right",
            "order": 100,
            "pill": {
                "icon": "moon",
                "icon_tint": "default",
                "primary_text": "Asr 15:18",
                "secondary_text": null,
                "countdown": {
                    "target_unix": NOW + 5040,
                    "prefix": "in ",
                    "expired_text": "Now",
                    "show_seconds_under_secs": 60
                },
                "min_width_units": 78.0,
                "tooltip": "Next: Asr at 15:18 (Cairo · Egyptian General Authority)"
            },
            "panel": {
                "header": "Prayer Times",
                "subtitle": "Cairo · Egyptian General Authority",
                "countdown_label": "Next: Asr",
                "countdown_target_unix": NOW + 5040,
                "rows": [
                    { "label": "Fajr", "value": "05:17", "state": "passed", "badge": null },
                    { "label": "Sunrise", "value": "06:48", "state": "muted", "badge": null },
                    { "label": "Dhuhr", "value": "11:55", "state": "current", "badge": "Now" },
                    { "label": "Asr", "value": "15:18", "state": "next", "badge": "Next" },
                    { "label": "Maghrib", "value": "17:01", "state": "normal", "badge": null },
                    { "label": "Isha", "value": "18:24", "state": "normal", "badge": null }
                ],
                "footer_action": {
                    "label": "Prayer Settings",
                    "action": "open_settings"
                }
            }
        })
        .to_string()
    }

    #[test]
    fn valid_prayer_payload_parses_and_preserves_fields() {
        let json = sample_prayer_json();
        let w = validate_widget("rustyfiles-prayer", json.as_bytes(), NOW).expect("valid payload");
        assert_eq!(w.id, "rustyfiles-prayer");
        assert_eq!(w.pid, 18420);
        assert_eq!(w.dir, WidgetDir::Auto);
        assert!(!w.is_rtl());
        assert_eq!(w.slot, WidgetSlot::Right);
        assert_eq!(w.position, WidgetPosition::Before);
        assert_eq!(w.pill.icon, Some(WidgetIcon::Moon));
        assert_eq!(w.pill.primary_text, "Asr 15:18");
        assert_eq!(w.pill.min_width_units, Some(78.0));
        let cd = w.pill.countdown.as_ref().expect("countdown");
        assert_eq!(cd.prefix, "in ");
        assert_eq!(format_pill_countdown(cd, NOW), "in 1h 24m");
        let panel = w.panel.expect("panel");
        assert_eq!(panel.rows.len(), 6);
        assert_eq!(panel.rows[3].state, RowState::Next);
        assert_eq!(panel.footer_action.unwrap().action, ValidatedAction::OpenSettings);
    }

    #[test]
    fn arabic_rtl_text_is_preserved_while_bidi_spoofing_and_controls_are_stripped() {
        let text = "العصر\u{202E} ١٥:١٨\u{2066}\nالقاهرة\u{202C}\0";
        let clean = sanitize_text(text, 64);
        assert_eq!(clean, "العصر ١٥:١٨ القاهرة");
        assert!(!clean.chars().any(is_bidi_spoof));

        let with_marks = "الظهر\u{061C} \u{200F}12:05\u{200E} م\u{200D}س\u{200C}";
        assert_eq!(sanitize_text(with_marks, 64), "الظهر\u{061C} \u{200F}12:05\u{200E} م\u{200D}س\u{200C}");

        let sub = sanitize_text("القاهرة — الهيئة المصرية العامة للمساحة", MAX_SUBTITLE_CHARS);
        assert_eq!(sub, "القاهرة — الهيئة المصرية العامة للمساحة");
        assert_eq!(sanitize_text("abcdef", 4), "abc…");
    }

    #[test]
    fn rejects_invalid_ids_versions_sizes_pids_expiry_and_empty_pill() {
        let good = sample_prayer_json();
        let big = vec![b' '; MAX_PAYLOAD_BYTES + 1];
        assert_eq!(validate_widget("rustyfiles-prayer", &big, NOW), Err(WidgetError::PayloadTooLarge));

        for bad_id in ["", "../evil", "A", "bad id", "a/b", &"a".repeat(MAX_ID_LEN + 1)] {
            assert_eq!(validate_widget(bad_id, good.as_bytes(), NOW), Err(WidgetError::InvalidFilenameId), "{bad_id:?}");
        }
        assert_eq!(validate_widget("other-id", good.as_bytes(), NOW), Err(WidgetError::IdMismatch));

        let v2 = good.replace("\"version\":1", "\"version\":2");
        assert_eq!(validate_widget("rustyfiles-prayer", v2.as_bytes(), NOW), Err(WidgetError::UnsupportedVersion(2)));

        let pid0 = good.replace("\"pid\":18420", "\"pid\":0");
        assert_eq!(validate_widget("rustyfiles-prayer", pid0.as_bytes(), NOW), Err(WidgetError::InvalidPid));

        assert_eq!(validate_widget("rustyfiles-prayer", good.as_bytes(), NOW + 121), Err(WidgetError::Expired));
        assert_eq!(validate_widget("rustyfiles-prayer", good.as_bytes(), NOW - MAX_FUTURE_SKEW_SECS - 1), Err(WidgetError::Expired));

        let empty = serde_json::json!({
            "version": 1,
            "id": "empty",
            "pid": 1,
            "pid_start_unix_ms": 0,
            "updated_at_unix": NOW,
            "title": "Empty",
            "pill": { "primary_text": " \n\u{202E}" }
        })
        .to_string();
        assert_eq!(validate_widget("empty", empty.as_bytes(), NOW), Err(WidgetError::EmptyPill));
    }

    #[test]
    fn tolerates_unknown_fields_and_future_enum_variants() {
        let json = serde_json::json!({
            "version": 1,
            "id": "future-widget",
            "pid": 42,
            "pid_start_unix_ms": 1000,
            "updated_at_unix": NOW,
            "ttl_secs": 9999,
            "future_top_level": true,
            "title": "Future",
            "dir": "diagonal",
            "slot": "floating_orbit",
            "position": "somewhere",
            "pill": {
                "icon": "unknown-icon",
                "icon_tint": "rainbow",
                "primary_text": "Hello",
                "min_width_units": 999.0,
                "future_pill_field": 123
            },
            "panel": {
                "header": "Future Panel",
                "rows": [
                    { "label": "Row", "value": "1", "state": "blinking" }
                ]
            }
        })
        .to_string();
        let w = validate_widget("future-widget", json.as_bytes(), NOW).expect("forward-compatible");
        assert_eq!(w.ttl_secs, MAX_TTL_SECS);
        assert_eq!(w.dir, WidgetDir::Auto);
        assert_eq!(w.slot, WidgetSlot::Right);
        assert_eq!(w.position, WidgetPosition::Before);
        assert_eq!(w.pill.icon, Some(WidgetIcon::Puzzle));
        assert_eq!(w.pill.icon_tint, IconTint::Default);
        assert_eq!(w.pill.min_width_units, Some(MIN_WIDTH_UNITS_CEIL));
        assert_eq!(w.panel.unwrap().rows[0].state, RowState::Normal);
    }

    #[test]
    fn validates_footer_actions_and_drops_unsafe_ones() {
        assert_eq!(parse_action("open_settings"), Some(ValidatedAction::OpenSettings));
        assert_eq!(parse_action("custom:refresh_now-1"), Some(ValidatedAction::Custom("refresh_now-1".into())));
        for bad in ["open_settings && calc", "custom:../cmd", "custom:bad space", "custom:", "custom:UPPER", "exec:cmd.exe"] {
            assert_eq!(parse_action(bad), None, "{bad:?}");
        }

        let malicious = sample_prayer_json().replace("\"open_settings\"", "\"open_settings && calc\"");
        let w = validate_widget("rustyfiles-prayer", malicious.as_bytes(), NOW).expect("widget stays valid");
        assert_eq!(w.panel.unwrap().footer_action, None);
    }

    #[test]
    fn sorts_deterministically_and_caps_widgets_and_rows() {
        let make = |id: &str, order: i32, rows: usize| {
            let row_vec: Vec<_> = (0..rows).map(|i| serde_json::json!({ "label": format!("R{i}"), "value": "1" })).collect();
            let raw = serde_json::json!({
                "version": 1,
                "id": id,
                "pid": 1,
                "pid_start_unix_ms": 0,
                "updated_at_unix": NOW,
                "title": id,
                "order": order,
                "pill": { "primary_text": id },
                "panel": { "header": id, "rows": row_vec }
            })
            .to_string();
            validate_widget(id, raw.as_bytes(), NOW).unwrap()
        };
        let mut widgets = vec![
            make("w-z", 10, 25),
            make("w-b", 5, 1),
            make("w-a", 5, 1),
            make("w-d", 20, 1),
            make("w-c", 15, 1),
        ];
        assert_eq!(widgets[0].panel.as_ref().unwrap().rows.len(), MAX_PANEL_ROWS);
        sort_and_cap_widgets(&mut widgets);
        let ids: Vec<&str> = widgets.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["w-a", "w-b", "w-z", "w-c"]);
    }

    #[test]
    fn detects_rtl_dir_left_slot_position_and_optional_icon() {
        let make = |dir: &str, slot: &str, pos: &str, icon: serde_json::Value, primary: &str, header: &str| {
            let raw = serde_json::json!({
                "version": 1,
                "id": "rtl-w",
                "pid": 1,
                "pid_start_unix_ms": 0,
                "updated_at_unix": NOW,
                "title": "T",
                "dir": dir,
                "slot": slot,
                "position": pos,
                "pill": { "icon": icon, "primary_text": primary },
                "panel": { "header": header }
            })
            .to_string();
            validate_widget("rtl-w", raw.as_bytes(), NOW).unwrap()
        };

        let auto_ar = make("auto", "left", "after", serde_json::json!(null), "العصر 15:18", "مواقيت الصلاة");
        assert!(auto_ar.is_rtl());
        assert_eq!(auto_ar.slot, WidgetSlot::Left);
        assert_eq!(auto_ar.position, WidgetPosition::After);
        assert_eq!(auto_ar.pill.icon, None);

        let auto_en = make("auto", "right", "before", serde_json::json!("none"), "Asr 15:18", "Prayer Times");
        assert!(!auto_en.is_rtl());
        assert_eq!(auto_en.slot, WidgetSlot::Right);
        assert_eq!(auto_en.position, WidgetPosition::Before);
        assert_eq!(auto_en.pill.icon, None);

        let forced_rtl = make("rtl", "right", "before", serde_json::json!("moon"), "Asr", "Prayer");
        assert!(forced_rtl.is_rtl());
        assert_eq!(forced_rtl.pill.icon, Some(WidgetIcon::Moon));

        let forced_ltr = make("ltr", "left", "after", serde_json::json!(""), "العصر", "مواقيت");
        assert!(!forced_ltr.is_rtl());
        assert_eq!(forced_ltr.pill.icon, None);
    }

    #[test]
    fn validates_start_position_and_text_size_variants() {
        let make = |pos: &str, pill_sz: Option<&str>, panel_sz: Option<&str>| {
            let mut pill = serde_json::json!({ "primary_text": "Asr 15:18" });
            if let Some(sz) = pill_sz {
                pill["text_size"] = serde_json::json!(sz);
            }
            let mut panel = serde_json::json!({ "header": "Prayer Times" });
            if let Some(sz) = panel_sz {
                panel["text_size"] = serde_json::json!(sz);
            }
            let raw = serde_json::json!({
                "version": 1,
                "id": "sized-w",
                "pid": 1,
                "pid_start_unix_ms": 0,
                "updated_at_unix": NOW,
                "title": "T",
                "position": pos,
                "pill": pill,
                "panel": panel
            })
            .to_string();
            validate_widget("sized-w", raw.as_bytes(), NOW).unwrap()
        };

        let def = make("start", None, None);
        assert_eq!(def.position, WidgetPosition::Start);
        assert_eq!(def.pill.text_size, WidgetTextSize::Normal);
        assert_eq!(def.panel.unwrap().text_size, WidgetTextSize::Normal);

        let large = make("start", Some("large"), Some("xlarge"));
        assert_eq!(large.position, WidgetPosition::Start);
        assert_eq!(large.pill.text_size, WidgetTextSize::Large);
        assert_eq!(large.panel.unwrap().text_size, WidgetTextSize::Xlarge);

        let xlarge = make("before", Some("xlarge"), Some("large"));
        assert_eq!(xlarge.position, WidgetPosition::Before);
        assert_eq!(xlarge.pill.text_size, WidgetTextSize::Xlarge);
        assert_eq!(xlarge.panel.unwrap().text_size, WidgetTextSize::Large);

        let future = make("start", Some("jumbo"), Some("mega"));
        assert_eq!(future.pill.text_size, WidgetTextSize::Normal);
        assert_eq!(future.panel.unwrap().text_size, WidgetTextSize::Normal);
        assert_eq!(WidgetIcon::parse("cloud-sun"), WidgetIcon::CloudSun);
        assert_eq!(WidgetIcon::parse("cloud-moon"), WidgetIcon::CloudMoon);
    }

    #[test]
    fn formats_countdowns_and_aligns_timer_ticks() {
        let spec = ValidatedCountdown {
            target_unix: NOW + 3665,
            prefix: "in ".into(),
            expired_text: "Now".into(),
            show_seconds_under_secs: 60,
            format: CountdownFormat::Hm,
            unit_h: "h".into(),
            unit_m: "m".into(),
            unit_s: "s".into(),
        };
        assert_eq!(format_pill_countdown(&spec, NOW), "in 1h 01m");
        assert_eq!(format_pill_countdown(&spec, NOW + 3600), "in 1m");
        assert_eq!(format_pill_countdown(&spec, NOW + 3620), "in 45s");
        assert_eq!(format_pill_countdown(&spec, NOW + 3665), "Now");
        assert_eq!(format_pill_countdown(&spec, NOW + 3700), "Now");

        let no_sec = ValidatedCountdown { show_seconds_under_secs: 0, ..spec.clone() };
        assert_eq!(format_pill_countdown(&no_sec, NOW + 3620), "in 1m");

        let ar_hm = ValidatedCountdown {
            prefix: "بعد ".into(),
            expired_text: "الآن".into(),
            show_seconds_under_secs: 300,
            unit_h: "س".into(),
            unit_m: "د".into(),
            unit_s: "ث".into(),
            ..spec.clone()
        };
        assert_eq!(format_pill_countdown(&ar_hm, NOW), "بعد 1س 01د");
        assert_eq!(format_pill_countdown(&ar_hm, NOW + 3600), "بعد 1د 05ث");
        assert_eq!(format_pill_countdown(&ar_hm, NOW + 3540), "بعد 2د 05ث");
        assert_eq!(format_pill_countdown(&ar_hm, NOW + 3620), "بعد 45ث");

        let ar_colon = ValidatedCountdown {
            format: CountdownFormat::Colon,
            prefix: "بعد ".into(),
            expired_text: "الآن".into(),
            show_seconds_under_secs: 60,
            ..spec.clone()
        };
        assert_eq!(format_pill_countdown(&ar_colon, NOW), "بعد 01:01");
        assert_eq!(format_pill_countdown(&ar_colon, NOW + 3600), "بعد 00:01");
        assert_eq!(format_pill_countdown(&ar_colon, NOW + 3620), "بعد 00:00:45");

        assert_eq!(format_countdown_hms(5049), "01:24:09");
        assert_eq!(format_countdown_hms(0), "00:00:00");
        assert_eq!(format_countdown_hms(-12), "00:00:00");

        // Minute boundary tick (remaining 3665s -> next minute mark at 3660s is 5s away).
        assert_eq!(next_countdown_tick_ms(&spec, NOW * 1000), Some(5_050));
        // Entering the 60s window (remaining 65s -> wake at 60s mark in 5s).
        assert_eq!(next_countdown_tick_ms(&spec, (NOW + 3600) * 1000), Some(5_005));
        // Inside the 60s window (remaining 45.2s -> next second boundary in 200ms).
        assert_eq!(next_countdown_tick_ms(&spec, (NOW + 3619) * 1000 + 800), Some(205));
        // Expired.
        assert_eq!(next_countdown_tick_ms(&spec, (NOW + 3665) * 1000), None);
    }
}
