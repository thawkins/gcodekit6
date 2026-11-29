//! # Font Manager
//!
//! Manages font loading, caching, and lookup for the designer's text tool.
//! Uses `fontdb` for system font discovery and `ttf-parser` for glyph metrics and
//! outlines. Fonts are cached in a global `OnceLock` for thread-safe reuse.

use fontdb::{Database, Family, Query, Stretch, Style, Weight};
use std::{
    collections::{HashMap, HashSet},
    fs,
    sync::{Mutex, OnceLock},
};
pub use ttf_parser::OutlineBuilder;

#[derive(Clone, Eq, PartialEq, Hash)]
struct FontKey {
    family: String,
    bold: bool,
    italic: bool,
}

/// A parsed font face whose data lives for the whole run.
pub type Font = ttf_parser::Face<'static>;

fn default_font() -> &'static Font {
    static FONT: OnceLock<Font> = OnceLock::new();
    FONT.get_or_init(|| {
        let font_data = include_bytes!("../../../assets/fonts/fira-code/FiraCode-Regular.ttf");
        Font::parse(font_data, 0).unwrap_or_else(|_| panic!("bundled FiraCode font is invalid"))
    })
}

/// Parses `bytes` as the first face of a font file, keeping the bytes for the whole run.
fn parse_owned(bytes: Vec<u8>) -> Option<Font> {
    let data: &'static [u8] = Box::leak(bytes.into_boxed_slice());
    Font::parse(data, 0).ok()
}

fn db() -> &'static Database {
    static DB: OnceLock<Database> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = Database::new();
        db.load_system_fonts();
        db
    })
}

pub fn list_font_families() -> Vec<String> {
    let mut set = HashSet::new();
    for face in db().faces() {
        for (name, _) in &face.families {
            set.insert(name.clone());
        }
    }
    let mut out: Vec<_> = set.into_iter().collect();
    out.sort();
    out
}

pub fn get_font_for(family: &str, bold: bool, italic: bool) -> &'static Font {
    static CACHE: OnceLock<Mutex<HashMap<FontKey, &'static Font>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));

    let key = FontKey {
        family: family.to_string(),
        bold,
        italic,
    };

    if let Some(font) = cache.lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return font;
    }

    let loaded = load_font_from_system(family, bold, italic);
    let font_ref: &'static Font = match loaded {
        Some(font) => Box::leak(Box::new(font)),
        None => return default_font(),
    };

    cache
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .insert(key, font_ref);
    font_ref
}

fn load_font_from_system(family: &str, bold: bool, italic: bool) -> Option<Font> {
    let families: Vec<Family<'_>> = match family.trim() {
        "" | "Sans" => vec![Family::SansSerif],
        "Serif" => vec![Family::Serif],
        "Monospace" => vec![Family::Monospace],
        other => vec![Family::Name(other)],
    };

    let query = Query {
        families: &families,
        weight: if bold { Weight::BOLD } else { Weight::NORMAL },
        stretch: Stretch::Normal,
        style: if italic { Style::Italic } else { Style::Normal },
    };

    let id = db().query(&query)?;
    let face = db().face(id)?;

    match &face.source {
        fontdb::Source::File(path) => parse_owned(fs::read(path).ok()?),
        fontdb::Source::SharedFile(path, _) => parse_owned(fs::read(path).ok()?),
        fontdb::Source::Binary(bytes) => parse_owned(bytes.as_ref().as_ref().to_vec()),
    }
}

/// Backwards-compatible default font.
pub fn get_font() -> &'static Font {
    default_font()
}
