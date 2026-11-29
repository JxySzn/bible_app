//! Content storage.
//!
//! The shipped translation is the public-domain World English Bible, bundled
//! verbatim in `data/bibles.sqlite` and deserialized into an in-memory SQLite
//! connection at first use. No files are written and no network is touched.
//!
//! The `fixture` translation is the captured NIV chapter used only by the
//! pixel-diff harness; it is never shipped as app content.

use bible_core::{Block, Chapter, Translation, Verse};

pub mod canonical;
pub use canonical::{adjacent, chapter_count, resolve_name, CanonicalBook, Testament, CANON};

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

/// Short display names for the 66 canonical books. The USFM names in the
/// database are descriptive ("The First Book of Moses…"), which is not what a
/// reader wants above the chapter text.
pub fn book_title(usfm: &str) -> Option<&'static str> {
    canonical::title(usfm)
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

/// The 66 canonical books in canonical order. The bundled DB stores
/// `books.number = 0` for every row, so `web_db::books` (which orders by that
/// column) is alphabetical; the static canon is authoritative everywhere.
pub fn books(translation: &str) -> Vec<BookInfo> {
    let _ = translation;
    CANON
        .iter()
        .map(|b| BookInfo {
            usfm: b.usfm.to_owned(),
            name: b.name.to_owned(),
        })
        .collect()
}

pub fn chapters(translation: &str, book: &str) -> Vec<ChapterInfo> {
    let from_db: Vec<ChapterInfo> = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            web_db::chapters(translation, book)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (translation, book);
            Vec::new()
        }
    };
    if !from_db.is_empty() {
        return from_db;
    }
    // wasm has no bundled DB; chapter counts still come from the canon so the
    // picker grid renders in the screenshot harness.
    (1..=canonical::chapter_count(book).unwrap_or(0))
        .map(|n| ChapterInfo { number: n, verses: 0 })
        .collect()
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

/// Suggestion snippets captured from bible.com with the query "love". Used by
/// the pixel harness (the wasm bundle has no DB) and by the `fixture`
/// translation on desktop.
const FIXTURE_SUGGESTIONS: &[(&str, &str)] = &[
    ("1CO.13.4", "love is patient"),
    ("1JN.4.8", "god is love"),
    ("JHN.15.12", "love one another"),
    ("ROM.5.8", "gods love"),
    ("MAT.22.39", "love your neighbor"),
];

/// Full results from the captured bible.com "love" search page ("View all
/// results" target). Each entry is (usfm, verse text).
const FIXTURE_RESULTS: &[(&str, &str)] = &[
    ("JHN.3.16", "For God so loved the world, that he gave his only born  Son, that whoever believes in him should not perish, but have eternal life."),
    ("ROM.5.8", "But God commends his own love toward us, in that while we were yet sinners, Christ died for us."),
    ("1CO.13.4", "Love is patient and is kind. Love doesn’t envy. Love doesn’t brag, is not proud,"),
    ("1CO.13.5", "doesn’t behave itself inappropriately, doesn’t seek its own way, is not provoked, takes no account of evil;"),
    ("1CO.13.6", "doesn’t rejoice in unrighteousness, but rejoices with the truth;"),
    ("1CO.13.7", "bears all things, believes all things, hopes all things, and endures all things."),
    ("LUK.6.35", "But love your enemies, and do good, and lend, expecting nothing back; and your reward will be great, and you will be children of the Most High; for he is kind toward the unthankful and evil."),
    ("1JN.4.8", "He who doesn’t love doesn’t know God, for God is love."),
    ("1JN.4.9", "By this God’s love was revealed in us, that God has sent his only born Son into the world that we might live through him."),
    ("1JN.4.10", "In this is love, not that we loved God, but that he loved us, and sent his Son as the atoning sacrifice for our sins."),
    ("1JN.4.19", "We love him, because he first loved us."),
    ("ROM.8.38", "For I am persuaded that neither death, nor life, nor angels, nor principalities, nor things present, nor things to come, nor powers,"),
    ("ROM.8.39", "nor height, nor depth, nor any other created thing will be able to separate us from God’s love which is in Christ Jesus our Lord."),
    ("2JN.1.6", "This is love, that we should walk according to his commandments. This is the commandment, even as you heard from the beginning, that you should walk in it."),
    ("LUK.6.32", "“If you love those who love you, what credit is that to you? For even sinners love those who love them."),
    ("1JN.4.18", "There is no fear in love; but perfect love casts out fear, because fear has punishment. He who fears is not made perfect in love."),
    ("1CO.13.13", "But now faith, hope, and love remain—these three. The greatest of these is love."),
    ("REV.2.4", "But I have this against you, that you left your first love."),
    ("PRO.20.28", "Love and faithfulness keep the king safe. His throne is sustained by love."),
    ("ROM.13.10", "Love doesn’t harm a neighbor. Love therefore is the fulfillment of the law."),
    ("REV.3.19", "As many as I love, I reprove and chasten. Be zealous therefore, and repent."),
    ("PRO.8.17", "I love those who love me. Those who seek me diligently will find me."),
    ("TIT.2.4", "that they may train the young wives to love their husbands, to love their children,"),
    ("EPH.6.24", "Grace be with all those who love our Lord Jesus Christ with incorruptible love. Amen."),
    ("HEB.13.1", "Let brotherly love continue."),
];

fn fixture_suggestions(query: &str, limit: u16) -> Vec<SearchResult> {
    let q = query.trim().to_lowercase();
    FIXTURE_SUGGESTIONS
        .iter()
        .filter(|(_, text)| q.is_empty() || text.contains(&q) || q.contains(*text))
        .take(limit as usize)
        .map(|(usfm, text)| SearchResult {
            usfm: (*usfm).to_owned(),
            text: (*text).to_owned(),
        })
        .collect()
}

pub fn search(translation: &str, query: &str, limit: u16) -> Vec<SearchResult> {
    if translation == "fixture" {
        return fixture_suggestions(query, limit);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::search(translation, query, limit)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = translation;
        fixture_suggestions(query, limit)
    }
}

/// Results for the full "View all results" screen.
pub fn all_results(translation: &str, query: &str) -> Vec<SearchResult> {
    if translation == "fixture" {
        return FIXTURE_RESULTS
            .iter()
            .map(|(usfm, text)| SearchResult {
                usfm: (*usfm).to_owned(),
                text: (*text).to_owned(),
            })
            .collect();
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        web_db::search(translation, query, 25)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (translation, query);
        FIXTURE_RESULTS
            .iter()
            .map(|(usfm, text)| SearchResult {
                usfm: (*usfm).to_owned(),
                text: (*text).to_owned(),
            })
            .collect()
    }
}

/// Parse a written reference such as "proverbs 7", "Psalm 23",
/// "1 corinthians 13:4" or a bare book name into (usfm, chapter, verse).
pub fn parse_reference(query: &str) -> Option<(String, u16, Option<u16>)> {
    let raw = query.trim();
    if raw.is_empty() {
        return None;
    }
    let (head, verse) = match raw.rsplit_once(':') {
        Some((h, v)) => (h.trim(), v.trim().parse::<u16>().ok()),
        None => (raw, None),
    };
    // Find the last run of digits in `head` — that is the chapter number.
    let mut chapter_end = head.len();
    while chapter_end > 0 && head.as_bytes()[chapter_end - 1].is_ascii_digit() {
        chapter_end -= 1;
    }
    let name_part = head[..chapter_end].trim();
    let chapter = head[chapter_end..].trim().parse::<u16>().ok();

    let usfm = resolve_name(name_part)?;
    let chapter = chapter.unwrap_or(1);
    if chapter == 0 || canonical::chapter_count(usfm).is_some_and(|max| chapter > max) {
        return None;
    }
    if verse == Some(0) {
        return None;
    }
    Some((usfm.to_owned(), chapter, verse))
}

/// Suggestions for a parsed reference (e.g. "proverbs 7:1" ...).
pub fn reference_suggestions(query: &str, limit: u16) -> Vec<SearchResult> {
    let Some((usfm, chapter, verse)) = parse_reference(query) else {
        return Vec::new();
    };
    let title = canonical::title(&usfm).unwrap_or("Bible");
    let max = canonical::chapter_count(&usfm).unwrap_or(1);
    let start = verse.unwrap_or(1);
    (start..=max.min(start.saturating_add(limit as u16 - 1)))
        .map(|v| {
            let label = format!("{} {}:{}", title, chapter, v);
            #[cfg(not(target_arch = "wasm32"))]
            let text = {
                let usfm_ref = format!("{}.{}.{}", usfm, chapter, v);
                verse_text("web", &usfm_ref).unwrap_or(label.clone())
            };
            #[cfg(target_arch = "wasm32")]
            let text = label.clone();
            SearchResult {
                usfm: format!("{}.{}.{}", usfm, chapter, v),
                text,
            }
        })
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
fn verse_text(translation: &str, usfm: &str) -> Option<String> {
    web_db::verse(translation, usfm)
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
        assert_eq!(books("web").len(), 66);
        assert!(chapters("web", "GEN").len() >= 50);
        assert_eq!(book_title("GEN"), Some("Genesis"));
    }

    #[test]
    fn canonical_counts_match_database() {
        for b in CANON {
            assert_eq!(
                chapters("web", b.usfm).len() as u16,
                b.chapters,
                "chapter count mismatch for {}",
                b.usfm
            );
        }
    }

    #[test]
    fn canonical_books_are_in_bible_order() {
        let list = books("web");
        assert_eq!(list[0].usfm, "GEN");
        assert_eq!(list[38].usfm, "MAL");
        assert_eq!(list[39].usfm, "MAT");
        assert_eq!(list[65].usfm, "REV");
    }

    #[test]
    fn parses_references() {
        assert_eq!(parse_reference("proverbs 7"), Some(("PRO".into(), 7, None)));
        assert_eq!(parse_reference("Psalm 23"), Some(("PSA".into(), 23, None)));
        assert_eq!(parse_reference("1 corinthians 13"), Some(("1CO".into(), 13, None)));
        assert_eq!(parse_reference("proverbs 7:3"), Some(("PRO".into(), 7, Some(3))));
        assert_eq!(parse_reference("Genesis"), Some(("GEN".into(), 1, None)));
        assert_eq!(parse_reference("not a book 9"), None);
        assert_eq!(parse_reference("genesis 51"), None);
    }

    #[test]
    fn fixture_search_returns_captured_snippets() {
        let hits = search("fixture", "love", 5);
        assert_eq!(hits.len(), 5);
        assert_eq!(hits[0].text, "love is patient");
        assert_eq!(all_results("fixture", "love").len(), 25);
    }
}
