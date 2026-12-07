//! Icon theme lookup for SigmaOS-theme-engine.
//!
//! Implements the XDG icon theme spec inheritance chain: each theme lists
//! parent themes, and lookup falls back up the chain to `hicolor`.

use std::collections::HashMap;
use std::path::PathBuf;

/// A single icon theme with its icon registry.
#[derive(Debug, Clone)]
pub struct IconTheme {
    pub name: String,
    pub parents: Vec<String>,
    /// icon_name → path
    icons: HashMap<String, PathBuf>,
}

impl IconTheme {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            parents: Vec::new(),
            icons: HashMap::new(),
        }
    }

    /// Register an icon.
    pub fn add_icon(&mut self, name: impl Into<String>, path: PathBuf) {
        self.icons.insert(name.into(), path);
    }

    /// Look up an icon in this theme only (no fallback).
    pub fn lookup_local(&self, name: &str) -> Option<&PathBuf> {
        self.icons.get(name)
    }

    pub fn icon_count(&self) -> usize {
        self.icons.len()
    }
}

impl IconTheme {
    /// Scan an icon theme directory per the XDG icon theme spec.
    ///
    /// Reads `index.theme` for Name/Inherits, then indexes every icon
    /// file under context dirs (`scalable/`, `48x48/`, `symbolic/`, …).
    /// Icon name = filename without extension.
    pub fn scan(dir: &std::path::Path) -> Result<Self, String> {
        if !dir.is_dir() {
            return Err(format!("not a directory: {}", dir.display()));
        }
        let index = dir.join("index.theme");
        let mut theme = IconTheme::new(
            dir.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
        );
        if let Ok(text) = std::fs::read_to_string(&index) {
            let mut section = String::new();
            for line in text.lines() {
                let line = line.trim();
                if line.starts_with('[') && line.ends_with(']') {
                    section = line[1..line.len() - 1].to_string();
                    continue;
                }
                let Some((k, v)) = line.split_once('=') else {
                    continue;
                };
                let v = v.trim();
                match (section.as_str(), k.trim()) {
                    ("Icon Theme", "Name") => theme.name = v.to_string(),
                    ("Icon Theme", "Inherits") => {
                        theme.parents = v.split(',').map(|s| s.trim().to_string()).collect();
                    }
                    _ => {}
                }
            }
        }
        // Index icon files in context subdirs (any depth ≤ 3).
        fn walk(dir: &std::path::Path, depth: usize, theme: &mut IconTheme) {
            if depth > 3 {
                return;
            }
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for e in entries.flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, depth + 1, theme);
                } else if let Some(name) = p.file_stem().and_then(|s| s.to_str()) {
                    theme.icons.entry(name.to_string()).or_insert(p);
                }
            }
        }
        walk(dir, 0, &mut theme);
        Ok(theme)
    }
}

/// Icon size variants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconSize {
    Small = 16,
    #[default]
    Medium = 24,
    Large = 48,
    Scalable = 0,
}

/// Registry of icon themes with fallback chain resolution.
#[derive(Debug, Default)]
pub struct IconThemeRegistry {
    themes: HashMap<String, IconTheme>,
}

impl IconThemeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, theme: IconTheme) {
        self.themes.insert(theme.name.clone(), theme);
    }

    /// Look up an icon, walking the inheritance chain.
    /// Falls back to `hicolor` if the primary theme doesn't have it.
    pub fn lookup(&self, theme_name: &str, icon_name: &str) -> Option<&PathBuf> {
        let theme = self.themes.get(theme_name)?;
        if let Some(path) = theme.lookup_local(icon_name) {
            return Some(path);
        }
        // Walk parent themes.
        for parent_name in &theme.parents {
            if let Some(path) = self.lookup(parent_name, icon_name) {
                return Some(path);
            }
        }
        // Final fallback: hicolor.
        if theme_name != "hicolor" {
            return self.lookup("hicolor", icon_name);
        }
        None
    }
}
