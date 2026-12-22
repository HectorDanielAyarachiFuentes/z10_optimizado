use std::fs;
use std::path::{Path, PathBuf};

pub const STYLE_SPECS: &[(&str, &str)] = &[
    ("classic", "Clásico (Reloj + Barras)  [Favorito]"),
    ("stealth_cyber", "Gamer: Stealth Cyber (Biselado)"),
    ("oled_pure", "Gamer: OLED Pure (Minimalista)"),
    ("tactical_visor", "Gamer: Tactical Visor (Mira + Gráfica)"),
    ("esports_core", "Gamer: Esports Core (Dígitos XXL)"),
    ("hud", "Gamer HUD (Original)"),
    ("cockpit", "Cockpit (Reloj Central)"),
    ("minimal", "Minimalista (Estudio)"),
    ("telemetry", "Telemetría (Máximo Hardware)"),
    ("graphs", "Dual Gráficas (CPU + GPU)"),
    ("net", "Monitor de Red (↓ ↑ + Reloj)"),
    ("big_clock", "Reloj Gigante (Escritorio)"),
    ("custom_text", "Texto Personalizado (Retro 50s)"),
];

pub const GAME_STYLE_OPTIONS: &[&str] = &[
    "stealth_cyber",
    "oled_pure",
    "tactical_visor",
    "esports_core",
    "hud",
    "telemetry",
    "graphs",
];

pub fn style_name(key: &str) -> &str {
    STYLE_SPECS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, name)| *name)
        .unwrap_or(key)
}

pub fn is_valid_style(key: &str) -> bool {
    STYLE_SPECS.iter().any(|(k, _)| *k == key)
}

pub fn is_valid_game_style(key: &str) -> bool {
    GAME_STYLE_OPTIONS.contains(&key)
}

pub fn next_style(current: &str) -> &'static str {
    let idx = STYLE_SPECS
        .iter()
        .position(|(k, _)| *k == current)
        .unwrap_or(0);
    STYLE_SPECS[(idx + 1) % STYLE_SPECS.len()].0
}

#[derive(Clone, Debug)]
pub struct Config {
    pub style: String,
    pub auto_game: bool,
    pub game_style: String,
    pub use_12h: bool,
    pub custom_text: String,
    pub custom_text_mode: String, // "retro50" | "static"
}

impl Default for Config {
    fn default() -> Self {
        Self {
            style: "classic".to_string(),
            auto_game: true,
            game_style: "stealth_cyber".to_string(),
            use_12h: false,
            custom_text: "¡FELIZ NAVIDAD! ★".to_string(),
            custom_text_mode: "retro50".to_string(),
        }
    }
}

pub fn lcd_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn app_dir(lcd: &Path) -> PathBuf {
    if let Some(parent) = lcd.parent() {
        let cand = parent.join("app");
        if cand.is_dir() {
            return cand;
        }
    }
    lcd.to_path_buf()
}

pub fn config_path(lcd: &Path) -> PathBuf {
    lcd.join("z10_config.json")
}

fn extract_json_str(text: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\"", key);
    let pos = text.find(&pat)?;
    let rest = &text[pos + pat.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if !after_colon.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = after_colon[1..].chars();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => return Some(out),
            '\\' => match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => {}
                Some('t') => out.push(' '),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => out.push(other),
                None => break,
            },
            _ => out.push(ch),
        }
    }
    None
}

fn extract_json_bool(text: &str, key: &str) -> Option<bool> {
    let pat = format!("\"{}\"", key);
    let pos = text.find(&pat)?;
    let rest = &text[pos + pat.len()..];
    let colon = rest.find(':')?;
    let after_colon = rest[colon + 1..].trim_start();
    if after_colon.starts_with("true") {
        Some(true)
    } else if after_colon.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn escape_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => {}
            _ => out.push(ch),
        }
    }
    out
}

pub fn load_config(path: &Path) -> Config {
    let mut cfg = Config::default();
    if let Ok(raw) = fs::read_to_string(path) {
        let text = raw.trim_start_matches('\u{feff}');
        if let Some(st) = extract_json_str(text, "style") {
            if is_valid_style(&st) {
                cfg.style = st;
            }
        }
        if let Some(ag) = extract_json_bool(text, "auto_game") {
            cfg.auto_game = ag;
        }
        if let Some(gs) = extract_json_str(text, "game_style") {
            if is_valid_game_style(&gs) {
                cfg.game_style = gs;
            }
        }
        if let Some(tf) = extract_json_str(text, "time_format") {
            cfg.use_12h = tf.eq_ignore_ascii_case("12h");
        }
        if let Some(ct) = extract_json_str(text, "custom_text") {
            if !ct.trim().is_empty() {
                cfg.custom_text = ct;
            }
        }
        if let Some(cm) = extract_json_str(text, "custom_text_mode") {
            if cm == "retro50" || cm == "static" {
                cfg.custom_text_mode = cm;
            }
        }
    }
    cfg
}

pub fn save_config(path: &Path, cfg: &Config) {
    let tf = if cfg.use_12h { "12h" } else { "24h" };
    let body = format!(
        "{{\n  \"style\": \"{}\",\n  \"auto_game\": {},\n  \"game_style\": \"{}\",\n  \"time_format\": \"{}\",\n  \"custom_text\": \"{}\",\n  \"custom_text_mode\": \"{}\"\n}}\n",
        cfg.style,
        cfg.auto_game,
        cfg.game_style,
        tf,
        escape_json(&cfg.custom_text),
        cfg.custom_text_mode
    );
    let _ = fs::write(path, body);
}
