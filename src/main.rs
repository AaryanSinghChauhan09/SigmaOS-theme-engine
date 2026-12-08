#![forbid(unsafe_code)]
//! SigmaOS-theme-engine — theme inspection and color tool.
//!
//! Commands:
//!   load <theme-dir>        Load a GTK theme dir, print palette size
//!   colors <theme-dir>      List extracted @define-color tokens
//!   css <theme-dir>         Render palette as CSS variables
//!   parse <#hex>            Normalize a hex color
//!   contrast <hex> <hex>    WCAG contrast ratio
//!   tonal <hex>             Generate a 5-step tonal scale
//!   icons <theme-dir>       Scan an XDG icon theme
//!   schemes                 List built-in color schemes

use std::path::Path;
use std::process::ExitCode;

use sigmaos_theme_engine::gtkcss;
use sigmaos_theme_engine::palette;
use sigmaos_theme_engine::Color;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("theme-engine: {msg}");
    ExitCode::FAILURE
}

macro_rules! pout {
    ($($arg:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout().lock(), $($arg)*);
    }};
}

fn usage() -> ! {
    eprintln!(
        "usage: sigmaos-theme-engine <command> [args]\n\
         commands:\n\
         \x20 load <theme-dir>\n\
         \x20 colors <theme-dir>\n\
         \x20 css <theme-dir>\n\
         \x20 parse <#hex>\n\
         \x20 contrast <hex> <hex>\n\
         \x20 tonal <hex>\n\
         \x20 icons <theme-dir>"
    );
    std::process::exit(2);
}

fn parse_color(s: &str) -> Result<Color, ExitCode> {
    gtkcss::parse_hex(s).ok_or_else(|| fail(format!("bad color: {s}")))
}

fn load(
    dir: &str,
) -> Result<(sigmaos_theme_engine::ColorPalette, Vec<(String, String)>), ExitCode> {
    gtkcss::load_palette(Path::new(dir)).map_err(fail)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };
    let rest = &args[1..];

    match cmd.as_str() {
        "load" => {
            let Some(dir) = rest.first() else { usage() };
            match load(dir) {
                Ok((pal, meta)) => {
                    pout!("{dir}: {} color token(s)", pal.len());
                    for (k, v) in &meta {
                        if k.ends_with("Name") {
                            pout!("name: {v}");
                        }
                    }
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "colors" => {
            let Some(dir) = rest.first() else { usage() };
            match load(dir) {
                Ok((pal, _)) => {
                    // Palette has no iterator; re-extract for display.
                    let css_path = Path::new(dir);
                    let text = if css_path.is_file() {
                        std::fs::read_to_string(css_path).unwrap_or_default()
                    } else {
                        ["gtk-4.0/gtk.css", "gtk-3.0/gtk.css", "gtk-2.0/gtk.css"]
                            .iter()
                            .map(|p| css_path.join(p))
                            .find(|p| p.exists())
                            .and_then(|p| std::fs::read_to_string(p).ok())
                            .unwrap_or_default()
                    };
                    for (name, c) in gtkcss::extract_define_colors(&text) {
                        let _ = pal.get(&name);
                        pout!("{:<40} #{:02X}{:02X}{:02X}", name, c.r, c.g, c.b);
                    }
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "css" => {
            let Some(dir) = rest.first() else { usage() };
            match load(dir) {
                Ok((pal, _)) => {
                    pout!(":root {{");
                    // No palette iterator; render via render_css map.
                    let renderer = sigmaos_theme_engine::ThemeRenderer;
                    let mut vars: Vec<_> = renderer.render_css(&pal).into_iter().collect();
                    vars.sort();
                    for (k, v) in vars {
                        pout!("  --{k}: {v};");
                    }
                    pout!("}}");
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "parse" => {
            let Some(s) = rest.first() else { usage() };
            match parse_color(s) {
                Ok(c) => {
                    pout!("#{:02X}{:02X}{:02X} a={}", c.r, c.g, c.b, c.a);
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "contrast" => {
            let (Some(a), Some(b)) = (rest.first(), rest.get(1)) else {
                usage()
            };
            let (a, b) = match (parse_color(a), parse_color(b)) {
                (Ok(a), Ok(b)) => (a, b),
                (Err(c), _) | (_, Err(c)) => return c,
            };
            let r = gtkcss::contrast(&a, &b);
            pout!("{r:.2}:1");
            if r >= 4.5 {
                pout!("WCAG AA pass (normal text)");
            } else if r >= 3.0 {
                pout!("WCAG AA pass (large text only)");
            } else {
                pout!("below WCAG AA");
            }
            ExitCode::SUCCESS
        }
        "tonal" => {
            let Some(s) = rest.first() else { usage() };
            match parse_color(s) {
                Ok(c) => {
                    for (i, t) in palette::generate_tonal_scale(c).iter().enumerate() {
                        pout!("step{} #{:02X}{:02X}{:02X}", i + 1, t.r, t.g, t.b);
                    }
                    ExitCode::SUCCESS
                }
                Err(c) => c,
            }
        }
        "icons" => {
            let Some(dir) = rest.first() else { usage() };
            match sigmaos_theme_engine::icons::IconTheme::scan(Path::new(dir)) {
                Ok(t) => {
                    pout!("theme:  {}", t.name);
                    pout!("icons:  {}", t.icon_count());
                    pout!("parents: {}", t.parents.join(", "));
                    ExitCode::SUCCESS
                }
                Err(e) => fail(e),
            }
        }
        _ => usage(),
    }
}
