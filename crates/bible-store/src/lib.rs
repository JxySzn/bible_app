//! Content storage.
//!
//! The shipped translation is the public-domain World English Bible, bundled
//! verbatim in `data/bibles.sqlite` and deserialized into an in-memory SQLite
//! connection at first use. No files are written and no network is touched.
//!
//! The `fixture` translation is the captured NIV chapter used only by the
//! pixel-diff harness; it is never shipped as app content.

use bible_core::{Block, Chapter, Translation, Verse};

/// A book in a translation, in canonical order (as far as USFM ids allow).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookInfo {
    pub usfm: String,
    pub name: String,
}

/// A chapter and the number of verses it contains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterInfo {
    pub number: u16,
    pub verses: usize,
}

/// One hit from a verse search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub usfm: String,
    pub text: String,
}

const FIXTURE_CHAPTER: &str = include_str!("../../../src/fixture_chapter.html");

#[cfg(not(target_arch = "wasm32"))]
mod web_db {
    use super::*;
    use rusqlite::{params, Connection, OptionalExtension};
    use std::sync::{Mutex, OnceLock};

    /// The generated database is 16 MiB; embedding it keeps the app fully
    /// offline and avoids depending on the desktop asset directory layout.
    const DATABASE: &[u8] = include_bytes!("../../../data/bibles.sqlite");

    fn connection() -> Option<&'static Mutex<Connection>> {
        static DB: OnceLock<Option<Mutex<Connection>>> = OnceLock::new();
        DB.get_or_init(|| {
            let mut conn = Connection::open_in_memory().ok()?;
            conn.deserialize_bytes("main", DATABASE).ok()?;
            Some(Mutex::new(conn))
        })
        .as_ref()
    }

    pub fn translations() -> Vec<Translation> {
        let Some(db) = connection() else { return fallback_translations() };
        let Ok(conn) = db.lock() else { return fallback_translations() };
        let Ok(mut stmt) = conn.prepare(
            "SELECT id, abbreviation, name, language FROM translations ORDER BY id",
        ) else {
            return fallback_translations();
        };
        let rows = stmt
            .query_map([], |row| {
                Ok(Translation {
                    id: row.get(0)?,
                    abbreviation: row.get(1)?,
                    name: row.get(2)?,
                    language: row.get(3)?,
                })
            })
            .ok();
        rows.map(|r| r.flatten().collect()).unwrap_or_default()
    }

    pub fn books(translation: &str) -> Vec<BookInfo> {
        let Some(db) = connection() else { return Vec::new() };
        let Ok(conn) = db.lock() else { return Vec::new() };
        let Ok(mut stmt) = conn.prepare(
            "SELECT usfm, name FROM books WHERE translation = ?1 ORDER BY number, usfm",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![translation], |row| {
            Ok(BookInfo {
                usfm: row.get(0)?,
                name: row.get(1)?,
            })
        })
        .map(|r| r.flatten().collect())
        .unwrap_or_default()
    }

    pub fn chapters(translation: &str, book: &str) -> Vec<ChapterInfo> {
        let Some(db) = connection() else { return Vec::new() };
        let Ok(conn) = db.lock() else { return Vec::new() };
        let Ok(mut stmt) = conn.prepare(
            "SELECT c.number, count(v.usfm) FROM chapters c \
             LEFT JOIN verses v ON v.translation = c.translation \
               AND v.usfm LIKE c.book || '.' || c.number || '.%' \
             WHERE c.translation = ?1 AND c.book = ?2 \
             GROUP BY c.number ORDER BY c.number",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![translation, book], |row| {
            Ok(ChapterInfo {
                number: row.get(0)?,
                verses: row.get::<_, i64>(1)? as usize,
            })
        })
        .map(|r| r.flatten().collect())
        .unwrap_or_default()
    }

    pub fn chapter(translation: &str, book: &str, number: u16) -> Option<Chapter> {
        let db = connection()?;
        let conn = db.lock().ok()?;
        let name: String = conn
            .query_row(
                "SELECT name FROM books WHERE translation = ?1 AND usfm = ?2",
                params![translation, book],
                |row| row.get(0),
            )
            .ok()?;
        let mut stmt = conn
            .prepare(
                "SELECT usfm, text FROM verses \
                 WHERE translation = ?1 AND usfm LIKE ?2 || '.' || ?3 || '.%'",
            )
            .ok()?;
        let mut verses: Vec<Verse> = stmt
            .query_map(params![translation, book, number], |row| {
                let usfm: String = row.get(0)?;
                let text: String = row.get(1)?;
                let label = usfm
                    .rsplit('.')
                    .next()
                    .and_then(|n| n.parse::<u16>().ok());
                Ok(Verse {
                    usfm,
                    label,
                    text,
                })
            })
            .ok()?
            .flatten()
            .collect();
        // USFM ids are strings in the database: 10 sorts before 2.
        verses.sort_by_key(|v| v.label.unwrap_or(u16::MAX));
        Some(Chapter {
            book_usfm: book.to_owned(),
            book_name: name,
            number,
            blocks: vec![Block {
                marker: "p".into(),
                verses,
                heading: None,
            }],
        })
    }

    pub fn chapter_html(translation: &str, book: &str, number: u16) -> Option<String> {
        let db = connection()?;
        let conn = db.lock().ok()?;
        conn.query_row(
            "SELECT html FROM chapters WHERE translation = ?1 AND book = ?2 AND number = ?3",
            params![translation, book, number],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn verse(translation: &str, usfm: &str) -> Option<String> {
        let db = connection()?;
        let conn = db.lock().ok()?;
        conn.query_row(
            "SELECT text FROM verses WHERE translation = ?1 AND usfm = ?2",
            params![translation, usfm],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn search(translation: &str, query: &str, limit: u16) -> Vec<SearchResult> {
        let Some(db) = connection() else { return Vec::new() };
        let Ok(conn) = db.lock() else { return Vec::new() };
        let pattern = format!("%{query}%");
        let Ok(mut stmt) = conn.prepare(
            "SELECT usfm, text FROM verses \
             WHERE translation = ?1 AND text LIKE ?2 ESCAPE '\\' \
             ORDER BY usfm LIMIT ?3",
        ) else {
            return Vec::new();
        };
        stmt.query_map(params![translation, pattern, limit], |row| {
            Ok(SearchResult {
                usfm: row.get(0)?,
                text: row.get(1)?,
            })
        })
        .map(|r| r.flatten().collect())
        .unwrap_or_default()
    }
}

/// Short display names for the 66 commonly used canonical books. The USFM
/// names in the database are descriptive ("The First Book of Moses…"), which
/// is not what a reader wants above the chapter text.
pub fn book_title(usfm: &str) -> Option<&'static str> {
    const NAMES: &[(&str, &str)] = &[
        ("GEN", "Genesis"), ("EXO", "Exodus"), ("LEV", "Leviticus"),
        ("NUM", "Numbers"), ("DEU", "Deuteronomy"), ("JOS", "Joshua"),
        ("JDG", "Judges"), ("RUT", "Ruth"), ("1SA", "1 Samuel"),
        ("2SA", "2 Samuel"), ("1KI", "1 Kings"), ("2KI", "2 Kings"),
        ("1CH", "1 Chronicles"), ("2CH", "2 Chronicles"), ("EZR", "Ezra"),
        ("NEH", "Nehemiah"), ("EST", "Esther"), ("JOB", "Job"),
        ("PSA", "Psalms"), ("PRO", "Proverbs"), ("ECC", "Ecclesiastes"),
        ("SNG", "Song of Songs"), ("ISA", "Isaiah"), ("JER", "Jeremiah"),
        ("LAM", "Lamentations"), ("EZK", "Ezekiel"), ("DAN", "Daniel"),
        ("HOS", "Hosea"), ("JOL", "Joel"), ("AMO", "Amos"),
        ("OBA", "Obadiah"), ("JON", "Jonah"), ("MIC", "Micah"),
        ("NAM", "Nahum"), ("HAB", "Habakkuk"), ("ZEP", "Zephaniah"),
        ("HAG", "Haggai"), ("ZEC", "Zechariah"), ("MAL", "Malachi"),
        ("MAT", "Matthew"), ("MRK", "Mark"), ("LUK", "Luke"),
        ("JHN", "John"), ("ACT", "Acts"), ("ROM", "Romans"),
        ("1CO", "1 Corinthians"), ("2CO", "2 Corinthians"),
        ("GAL", "Galatians"), ("EPH", "Ephesians"), ("PHP", "Philippians"),
        ("COL", "Colossians"), ("1TH", "1 Thessalonians"),
        ("2TH", "2 Thessalonians"), ("1TI", "1 Timothy"),
        ("2TI", "2 Timothy"), ("TIT", "Titus"), ("PHM", "Philemon"),
        ("HEB", "Hebrews"), ("JAS", "James"), ("1PE", "1 Peter"),
        ("2PE", "2 Peter"), ("1JN", "1 John"), ("2JN", "2 John"),
        ("3JN", "3 John"), ("JUD", "Jude"), ("REV", "Revelation"),
    ];
    NAMES
        .iter()
        .find(|(code, _)| *code == usfm)
        .map(|(_, name)| *name)
}

fn fallback_translations() -> Vec<Translation> {
    vec![Translation {
        id: "web".into(),
        abbreviation: "WEB".into(),
        name: "World English Bible".into(),
        language: "en".into(),
    }]
}

pub fn translations() -> Vec<Translation> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let found = web_db::translations();
        if !found.is_empty() {
            return found;
        }
    }
    fallback_translations()
}

pub fn books(translation: &str) -> Vec<BookInfo> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::books(translation)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = translation;
        Vec::new()
    }
}

pub fn chapters(translation: &str, book: &str) -> Vec<ChapterInfo> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::chapters(translation, book)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (translation, book);
        Vec::new()
    }
}

pub fn chapter(translation: &str, book: &str, number: u16) -> Option<Chapter> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::chapter(translation, book, number)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (translation, book, number);
        None
    }
}

/// Pre-rendered chapter body in the site's `cat7xG_*` markup shape.
pub fn chapter_html(translation: &str, book: &str, number: u16) -> Option<String> {
    if translation == "fixture" && book == "GEN" && number == 1 {
        return Some(FIXTURE_CHAPTER.to_owned());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::chapter_html(translation, book, number)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (translation, book, number);
        None
    }
}

pub fn verse(translation: &str, usfm: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::verse(translation, usfm)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (translation, usfm);
        None
    }
}

pub fn search(translation: &str, query: &str, limit: u16) -> Vec<SearchResult> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::search(translation, query, limit)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (translation, query, limit);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_chapter_is_rendered_and_clean() {
        let html = chapter_html("web", "GEN", 1).expect("web Genesis 1");
        assert!(html.contains("cat7xG_verse"));
        assert!(html.contains("In the beginning"));
        assert!(!html.contains("\\w"), "raw USFM markers leaked into the HTML");
    }

    #[test]
    fn fixture_is_dev_only() {
        assert!(chapter_html("fixture", "GEN", 1).is_some());
        assert!(chapter_html("fixture", "GEN", 2).is_none());
    }

    #[test]
    fn navigation_data_is_available() {
        assert!(books("web").len() >= 66);
        assert!(chapters("web", "GEN").len() >= 50);
        assert_eq!(book_title("GEN"), Some("Genesis"));
    }
}
