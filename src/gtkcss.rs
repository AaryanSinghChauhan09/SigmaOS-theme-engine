//! GTK CSS `@define-color` extraction and theme loading.
//!
//! GTK2/3 themes declare palette colors as
//! `@define-color name #RRGGBB[AA];` inside `gtk.css`. This module scans
//! those declarations (plus `index.theme` metadata) to build a
//! [`ColorPalette`].

use crate::{Color, ColorPalette};
use std::path::{Path, PathBuf};

/// Errors loading a GTK theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GtkError {
    /// Theme directory not found or unreadable.
    NotFound(String),
    /// No `gtk.css` found under the expected subdirs.
    NoCss,
}

impl std::fmt::Display for GtkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(p) => write!(f, "theme not found: {p}"),
            Self::NoCss => write!(f, "no gtk.css found (looked in gtk-4.0/, gtk-3.0/)"),
        }
    }
}
impl std::error::Error for GtkError {}

/// Parse a `#RGB`, `#RRGGBB`, or `#RRGGBBAA` hex color.
pub fn parse_hex(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).ok()?;
    match h.len() {
        3 => Some(Color::rgba(
            ((v >> 8) & 0xf) as u8 * 17,
            ((v >> 4) & 0xf) as u8 * 17,
            (v & 0xf) as u8 * 17,
            255,
        )),
        6 => Some(Color::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)),
        8 => Some(Color::rgba(
            (v >> 24) as u8,
            (v >> 16) as u8,
            (v >> 8) as u8,
            v as u8,
        )),
        _ => None,
    }
}

/// Extract all `@define-color name #hex;` pairs from CSS text.
pub fn extract_define_colors(css: &str) -> Vec<(String, Color)> {
    let mut out = Vec::new();
    for line in css.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("@define-color") else {
            continue;
        };
        let mut it = rest.split_whitespace();
        let (Some(name), Some(hex)) = (it.next(), it.next()) else {
            continue;
        };
        if let Some(c) = parse_hex(hex.trim_end_matches(';')) {
            out.push((name.to_string(), c));
        }
    }
    out
}

/// Read `index.theme` metadata (Name, Comment) if present.
pub fn read_index_theme(dir: &Path) -> Vec<(String, String)> {
    let path = dir.join("index.theme");
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut section = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].to_string();
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            out.push((format!("{section}.{k}"), v.trim().to_string()));
        }
    }
    out
}

/// Candidate gtk.css locations, gtk-4.0 preferred over gtk-3.0.
fn css_candidates(dir: &Path) -> Vec<PathBuf> {
    ["gtk-4.0/gtk.css", "gtk-3.0/gtk.css", "gtk-2.0/gtk.css"]
        .iter()
        .map(|p| dir.join(p))
        .collect()
}

/// Load a GTK theme directory into a palette.
///
/// `dir` may be a theme root (`/usr/share/themes/Adwaita`) or point
/// directly at a `gtk.css` file.
pub fn load_palette(dir: &Path) -> Result<(ColorPalette, Vec<(String, String)>), GtkError> {
    if !dir.exists() {
        return Err(GtkError::NotFound(dir.display().to_string()));
    }
    let css_path = if dir.is_file() {
        dir.to_path_buf()
    } else {
        css_candidates(dir)
            .into_iter()
            .find(|p| p.exists())
            .ok_or(GtkError::NoCss)?
    };
    let css = std::fs::read_to_string(&css_path)
        .map_err(|_| GtkError::NotFound(css_path.display().to_string()))?;
    let mut palette = ColorPalette::default();
    for (name, color) in extract_define_colors(&css) {
        palette.set(name, color);
    }
    let meta_dir = if dir.is_file() {
        dir.parent().unwrap_or(dir)
    } else {
        dir
    };
    Ok((palette, read_index_theme(meta_dir)))
}

/// Relative luminance (WCAG) of a color, 0.0–1.0.
pub fn luminance(c: &Color) -> f64 {
    fn chan(v: u8) -> f64 {
        let s = v as f64 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * chan(c.r) + 0.7152 * chan(c.g) + 0.0722 * chan(c.b)
}

/// WCAG contrast ratio between two colors (1.0–21.0).
pub fn contrast(a: &Color, b: &Color) -> f64 {
    let (l1, l2) = (luminance(a), luminance(b));
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    (hi + 0.05) / (lo + 0.05)
}
