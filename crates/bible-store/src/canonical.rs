//! The 66-book canon in canonical order, with chapter counts.
//!
//! The bundled database stores `books.number = 0` for every book, so ordering
//! by that column yields an alphabetical list and makes book-boundary
//! navigation wrong (Genesis 50 -> Habakkuk 1). This table is the single
//! source of truth for order, display titles, chapter counts and the
//! Old/New Testament split. It also works on wasm, where there is no DB.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Testament {
    Old,
    New,
}

#[derive(Debug, Clone, Copy)]
pub struct CanonicalBook {
    pub usfm: &'static str,
    pub name: &'static str,
    pub chapters: u16,
    pub testament: Testament,
}

macro_rules! book {
    ($usfm:literal, $name:literal, $chapters:literal, $testament:expr) => {
        CanonicalBook { usfm: $usfm, name: $name, chapters: $chapters, testament: $testament }
    };
}

use Testament::{New, Old};

pub const CANON: &[CanonicalBook] = &[
    book!("GEN", "Genesis", 50, Old),
    book!("EXO", "Exodus", 40, Old),
    book!("LEV", "Leviticus", 27, Old),
    book!("NUM", "Numbers", 36, Old),
    book!("DEU", "Deuteronomy", 34, Old),
    book!("JOS", "Joshua", 24, Old),
    book!("JDG", "Judges", 21, Old),
    book!("RUT", "Ruth", 4, Old),
    book!("1SA", "1 Samuel", 31, Old),
    book!("2SA", "2 Samuel", 24, Old),
    book!("1KI", "1 Kings", 22, Old),
    book!("2KI", "2 Kings", 25, Old),
    book!("1CH", "1 Chronicles", 29, Old),
    book!("2CH", "2 Chronicles", 36, Old),
    book!("EZR", "Ezra", 10, Old),
    book!("NEH", "Nehemiah", 13, Old),
    book!("EST", "Esther", 10, Old),
    book!("JOB", "Job", 42, Old),
    book!("PSA", "Psalms", 150, Old),
    book!("PRO", "Proverbs", 31, Old),
    book!("ECC", "Ecclesiastes", 12, Old),
    book!("SNG", "Song of Songs", 8, Old),
    book!("ISA", "Isaiah", 66, Old),
    book!("JER", "Jeremiah", 52, Old),
    book!("LAM", "Lamentations", 5, Old),
    book!("EZK", "Ezekiel", 48, Old),
    book!("DAN", "Daniel", 12, Old),
    book!("HOS", "Hosea", 14, Old),
    book!("JOL", "Joel", 3, Old),
    book!("AMO", "Amos", 9, Old),
    book!("OBA", "Obadiah", 1, Old),
    book!("JON", "Jonah", 4, Old),
    book!("MIC", "Micah", 7, Old),
    book!("NAM", "Nahum", 3, Old),
    book!("HAB", "Habakkuk", 3, Old),
    book!("ZEP", "Zephaniah", 3, Old),
    book!("HAG", "Haggai", 2, Old),
    book!("ZEC", "Zechariah", 14, Old),
    book!("MAL", "Malachi", 4, Old),
    book!("MAT", "Matthew", 28, New),
    book!("MRK", "Mark", 16, New),
    book!("LUK", "Luke", 24, New),
    book!("JHN", "John", 21, New),
    book!("ACT", "Acts", 28, New),
    book!("ROM", "Romans", 16, New),
    book!("1CO", "1 Corinthians", 16, New),
    book!("2CO", "2 Corinthians", 13, New),
    book!("GAL", "Galatians", 6, New),
    book!("EPH", "Ephesians", 6, New),
    book!("PHP", "Philippians", 4, New),
    book!("COL", "Colossians", 4, New),
    book!("1TH", "1 Thessalonians", 5, New),
    book!("2TH", "2 Thessalonians", 3, New),
    book!("1TI", "1 Timothy", 6, New),
    book!("2TI", "2 Timothy", 4, New),
    book!("TIT", "Titus", 3, New),
    book!("PHM", "Philemon", 1, New),
    book!("HEB", "Hebrews", 13, New),
    book!("JAS", "James", 5, New),
    book!("1PE", "1 Peter", 5, New),
    book!("2PE", "2 Peter", 3, New),
    book!("1JN", "1 John", 5, New),
    book!("2JN", "2 John", 1, New),
    book!("3JN", "3 John", 1, New),
    book!("JUD", "Jude", 1, New),
    book!("REV", "Revelation", 22, New),
];

pub fn index(usfm: &str) -> Option<usize> {
    CANON.iter().position(|b| b.usfm == usfm)
}

pub fn title(usfm: &str) -> Option<&'static str> {
    index(usfm).map(|i| CANON[i].name)
}

pub fn chapter_count(usfm: &str) -> Option<u16> {
    index(usfm).map(|i| CANON[i].chapters)
}

/// Neighbouring chapter, crossing book boundaries in canonical order.
pub fn adjacent(usfm: &str, number: u16) -> (Option<(String, u16)>, Option<(String, u16)>) {
    let Some(i) = index(usfm) else {
        return (None, None);
    };
    let prev = if number > 1 {
        Some((usfm.to_owned(), number - 1))
    } else if i > 0 {
        let before = CANON[i - 1];
        Some((before.usfm.to_owned(), before.chapters))
    } else {
        None
    };
    let next = if number < CANON[i].chapters {
        Some((usfm.to_owned(), number + 1))
    } else if let Some(after) = CANON.get(i + 1) {
        Some((after.usfm.to_owned(), 1))
    } else {
        None
    };
    (prev, next)
}

/// Resolve a written-out book name (case-insensitive, with common aliases
/// and numeric prefixes) to its USFM id.
pub fn resolve_name(name: &str) -> Option<&'static str> {
    let n = name.trim().to_lowercase();
    let n = n
        .replace("first ", "1 ")
        .replace("second ", "2 ")
        .replace("third ", "3 ")
        .replace("1st ", "1 ")
        .replace("2nd ", "2 ")
        .replace("3rd ", "3 ");
    let n = n.trim();

    // Exact USFM ids and full names first.
    for b in CANON {
        if b.usfm.eq_ignore_ascii_case(n) || b.name.eq_ignore_ascii_case(n) {
            return Some(b.usfm);
        }
    }
    // Common spoken abbreviations.
    let alias: &[(&str, &str)] = &[
        ("genesis", "GEN"), ("gen", "GEN"),
        ("exodus", "EXO"), ("exo", "EXO"), ("exod", "EXO"),
        ("leviticus", "LEV"), ("lev", "LEV"),
        ("numbers", "NUM"), ("num", "NUM"),
        ("deuteronomy", "DEU"), ("deut", "DEU"), ("deo", "DEU"),
        ("joshua", "JOS"), ("josh", "JOS"),
        ("judges", "JDG"), ("judg", "JDG"),
        ("ruth", "RUT"),
        ("samuel", "1SA"), ("1 samuel", "1SA"), ("2 samuel", "2SA"),
        ("kings", "1KI"), ("1 kings", "1KI"), ("2 kings", "2KI"),
        ("chronicles", "1CH"), ("1 chronicles", "1CH"), ("2 chronicles", "2CH"),
        ("ezra", "EZR"), ("nehemiah", "NEH"), ("neh", "NEH"),
        ("esther", "EST"), ("job", "JOB"),
        ("psalm", "PSA"), ("psalms", "PSA"), ("psa", "PSA"), ("ps", "PSA"),
        ("proverb", "PRO"), ("proverbs", "PRO"), ("prov", "PRO"), ("pr", "PRO"),
        ("ecclesiastes", "ECC"), ("ecc", "ECC"),
        ("song of songs", "SNG"), ("song of solomon", "SNG"), ("songs", "SNG"), ("sng", "SNG"),
        ("isaiah", "ISA"), ("isa", "ISA"),
        ("jeremiah", "JER"), ("jer", "JER"),
        ("lamentations", "LAM"), ("lam", "LAM"),
        ("ezekiel", "EZK"), ("ezk", "EZK"),
        ("daniel", "DAN"), ("dan", "DAN"),
        ("hosea", "HOS"), ("hos", "HOS"),
        ("joel", "JOL"),
        ("amos", "AMO"),
        ("obadiah", "OBA"), ("oba", "OBA"),
        ("jonah", "JON"),
        ("micah", "MIC"), ("mic", "MIC"),
        ("nahum", "NAM"),
        ("habakkuk", "HAB"), ("hab", "HAB"),
        ("zephaniah", "ZEP"), ("zep", "ZEP"),
        ("haggai", "HAG"),
        ("zechariah", "ZEC"), ("zec", "ZEC"),
        ("malachi", "MAL"), ("mal", "MAL"),
        ("matthew", "MAT"), ("matt", "MAT"), ("mat", "MAT"),
        ("mark", "MRK"), ("mrk", "MRK"),
        ("luke", "LUK"), ("luk", "LUK"),
        ("john", "JHN"), ("jhn", "JHN"),
        ("acts", "ACT"),
        ("romans", "ROM"), ("rom", "ROM"),
        ("corinthians", "1CO"), ("1 corinthians", "1CO"), ("2 corinthians", "2CO"),
        ("galatians", "GAL"), ("gal", "GAL"),
        ("ephesians", "EPH"), ("eph", "EPH"),
        ("philippians", "PHP"), ("php", "PHP"), ("phil", "PHP"),
        ("colossians", "COL"), ("col", "COL"),
        ("thessalonians", "1TH"), ("1 thessalonians", "1TH"), ("2 thessalonians", "2TH"),
        ("timothy", "1TI"), ("1 timothy", "1TI"), ("2 timothy", "2TI"),
        ("titus", "TIT"),
        ("philemon", "PHM"), ("phm", "PHM"),
        ("hebrews", "HEB"), ("heb", "HEB"),
        ("james", "JAS"), ("jas", "JAS"),
        ("peter", "1PE"), ("1 peter", "1PE"), ("2 peter", "2PE"),
        ("john", "1JN"), ("1 john", "1JN"), ("2 john", "2JN"), ("3 john", "3JN"),
        ("jude", "JUD"),
        ("revelation", "REV"), ("rev", "REV"), ("revelations", "REV"),
    ];
    alias.iter().find(|(a, _)| *a == n).map(|(_, u)| *u)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canon_has_66_books_in_order() {
        assert_eq!(CANON.len(), 66);
        assert_eq!(CANON[0].usfm, "GEN");
        assert_eq!(CANON[38].usfm, "MAL");
        assert_eq!(CANON[39].usfm, "MAT");
        assert_eq!(CANON[65].usfm, "REV");
    }

    #[test]
    fn adjacent_crosses_book_boundaries() {
        assert_eq!(adjacent("GEN", 50), (Some(("GEN".into(), 49)), Some(("EXO".into(), 1))));
        assert_eq!(adjacent("EXO", 1), (Some(("GEN".into(), 50)), Some(("EXO".into(), 2))));
        assert_eq!(adjacent("MAL", 4), (Some(("MAL".into(), 3)), Some(("MAT".into(), 1))));
        assert_eq!(adjacent("REV", 22).1, None);
    }

    #[test]
    fn names_resolve() {
        assert_eq!(resolve_name("proverbs"), Some("PRO"));
        assert_eq!(resolve_name("1 corinthians"), Some("1CO"));
        assert_eq!(resolve_name("Psalm"), Some("PSA"));
        assert_eq!(resolve_name("Song of Songs"), Some("SNG"));
        assert_eq!(resolve_name("Genesis"), Some("GEN"));
    }
}
