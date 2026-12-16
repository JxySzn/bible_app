//! Persistent per-user data: highlights, notes, bookmarks, reading position.
//!
//! This is the writeable companion to the read-only bundled WEB database in
//! the parent module. It lives in its own SQLite file under the user data
//! dir (`$XDG_DATA_HOME/bible-app/user-data.sqlite`, else
//! `~/.local/share/bible-app/user-data.sqlite`) and is created lazily.
//!
//! Sync semantics (YouVersion Platform API, verified 2026-12-16):
//! - Highlights and notes sync to the signed-in account. Local rows carry a
//!   `dirty` flag plus `updated_at` (unix seconds) for merge decisions, and
//!   deletes are tombstones until the server confirms them.
//! - `bible_id = 0` entries are offline-WEB local data: they can never be
//!   pushed (the server keys user data by Platform bible id).
//! - Bookmarks and reading position are stored locally only: the Platform
//!   API explicitly does not support bookmark sync, and has no reading
//!   progress endpoints at all.
//!
//! On wasm (screenshot harness) every operation is a no-op returning
//! defaults, keeping fixture frames hermetic.

use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Minimal RFC 3339 UTC parser for server timestamps (`2026-10-23T17:05:00Z`,
/// optional fractional seconds / numeric offset). Returns unix seconds.
pub fn parse_rfc3339_to_unix(s: &str) -> Option<i64> {
    let s = s.trim();
    let (date, time) = s.split_once('T')?;
    let mut dparts = date.split('-');
    let year: i64 = dparts.next()?.parse().ok()?;
    let month: u32 = dparts.next()?.parse().ok()?;
    let day: u32 = dparts.next()?.parse().ok()?;
    if dparts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (hms, offset_secs) = if let Some((h, _rest)) = time.split_once('Z') {
        (h, 0i64)
    } else if let Some((h, rest)) = time.rsplit_once('+') {
        let mut p = rest.split(':');
        let oh: i64 = p.next()?.parse().ok()?;
        let om: i64 = p.next().unwrap_or("0").parse().ok()?;
        (h, oh * 3600 + om * 60)
    } else if let Some((h, rest)) = time.rsplit_once('-') {
        let mut p = rest.split(':');
        let oh: i64 = p.next()?.parse().ok()?;
        let om: i64 = p.next().unwrap_or("0").parse().ok()?;
        (h, -(oh * 3600 + om * 60))
    } else {
        return None;
    };
    let hms = hms.split('.').next()?;
    let mut tparts = hms.split(':');
    let hour: i64 = tparts.next()?.parse().ok()?;
    let min: i64 = tparts.next()?.parse().ok()?;
    let sec: i64 = tparts.next().unwrap_or("0").parse().ok()?;
    // Days since epoch for the civil date (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hour * 3600 + min * 60 + sec - offset_secs)
}

/// UUIDv4 from OS randomness (desktop). Wasm falls back to time+counter —
/// the store is a no-op there, so uniqueness quality does not matter.
pub fn new_uuid() -> String {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::Read;
        let mut b = [0u8; 16];
        if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
            if f.read_exact(&mut b).is_ok() {
                b[6] = (b[6] & 0x0f) | 0x40;
                b[8] = (b[8] & 0x3f) | 0x80;
                return format!(
                    "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
                    b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12],
                    b[13], b[14], b[15]
                );
            }
        }
    }
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    format!("{:016x}-{:016x}", now_unix() as u64 ^ n.wrapping_mul(0x9e3779b97f4a7c15), n)
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalHighlight {
    pub bible_id: u32,
    pub passage_id: String,
    /// `None` = tombstone (deleted locally, delete not yet pushed).
    pub color: Option<String>,
    pub updated_at: i64,
    pub dirty: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocalNote {
    pub local_id: String,
    pub server_id: Option<String>,
    /// Stable per logical note; reused across create retries so the server
    /// deduplicates (`request_id` idempotency).
    pub request_id: String,
    pub title: Option<String>,
    pub content: String,
    pub color: Option<String>,
    pub bible_id: Option<u32>,
    pub passage_id: Option<String>,
    pub language_tag: Option<String>,
    pub tags: Vec<String>,
    pub status: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub dirty: bool,
    pub deleted: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Bookmark {
    pub id: i64,
    pub bible_id: u32,
    pub passage_id: String,
    pub label: String,
    pub created_at: i64,
}

pub struct UserStore {
    #[cfg(not(target_arch = "wasm32"))]
    conn: std::sync::Mutex<rusqlite::Connection>,
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS highlights (
    bible_id INTEGER NOT NULL,
    passage_id TEXT NOT NULL,
    color TEXT,
    updated_at INTEGER NOT NULL,
    dirty INTEGER NOT NULL DEFAULT 1,
    PRIMARY KEY (bible_id, passage_id)
);
CREATE TABLE IF NOT EXISTS notes (
    local_id TEXT PRIMARY KEY,
    server_id TEXT,
    request_id TEXT NOT NULL,
    title TEXT,
    content TEXT NOT NULL,
    color TEXT,
    bible_id INTEGER,
    passage_id TEXT,
    language_tag TEXT,
    tags TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'private',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    dirty INTEGER NOT NULL DEFAULT 1,
    deleted INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS notes_server_id ON notes(server_id);
CREATE TABLE IF NOT EXISTS bookmarks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    bible_id INTEGER NOT NULL,
    passage_id TEXT NOT NULL,
    label TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS reading_position (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    book TEXT NOT NULL,
    chapter INTEGER NOT NULL,
    bible_id INTEGER
);
";

fn default_data_file() -> Option<std::path::PathBuf> {
    default_data_file_in(
        std::env::var("XDG_DATA_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )
}

fn default_data_file_in(
    xdg_data_home: Option<&str>,
    home: Option<&str>,
) -> Option<std::path::PathBuf> {
    if let Some(x) = xdg_data_home.filter(|v| !v.trim().is_empty()) {
        return Some(std::path::PathBuf::from(x).join("bible-app").join("user-data.sqlite"));
    }
    let home = home.filter(|v| !v.trim().is_empty())?;
    Some(
        std::path::PathBuf::from(home)
            .join(".local")
            .join("share")
            .join("bible-app")
            .join("user-data.sqlite"),
    )
}

impl UserStore {
    pub fn open_default() -> Option<Self> {
        #[cfg(target_arch = "wasm32")]
        {
            Some(Self {})
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            Self::open_at(&default_data_file()?)
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn open_at(path: &std::path::Path) -> Option<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).ok()?;
        }
        let conn = rusqlite::Connection::open(path).ok()?;
        conn.execute_batch(SCHEMA).ok()?;
        Some(Self {
            conn: std::sync::Mutex::new(conn),
        })
    }

    #[cfg(target_arch = "wasm32")]
    pub fn open_at(_path: &std::path::Path) -> Option<Self> {
        Some(Self {})
    }

    // -- Highlights ---------------------------------------------------------

    /// Record a local highlight change (`color = None` deletes). The row is
    /// marked dirty until the sync layer confirms the push.
    pub fn upsert_highlight(&self, bible_id: u32, passage_id: &str, color: Option<&str>, now: i64) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(conn) = self.conn.lock() {
                let _ = conn.execute(
                    "INSERT INTO highlights(bible_id, passage_id, color, updated_at, dirty) \
                     VALUES(?1, ?2, ?3, ?4, 1) \
                     ON CONFLICT(bible_id, passage_id) DO UPDATE SET \
                       color = excluded.color, updated_at = excluded.updated_at, dirty = 1",
                    rusqlite::params![bible_id, passage_id, color, now],
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bible_id, passage_id, color, now);
        }
    }

    /// Current visible color for one verse (tombstones read as none).
    pub fn highlight_color(&self, bible_id: u32, passage_id: &str) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let conn = self.conn.lock().ok()?;
            conn.query_row(
                "SELECT color FROM highlights WHERE bible_id = ?1 AND passage_id = ?2",
                rusqlite::params![bible_id, passage_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .ok()
            .flatten()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bible_id, passage_id);
            None
        }
    }

    /// Visible `(passage_id, color)` pairs whose passage starts with
    /// `prefix` (e.g. chapter prefix `JHN.3`).
    pub fn highlights_with_prefix(&self, bible_id: u32, prefix: &str) -> Vec<(String, String)> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return Vec::new() };
            let Ok(mut stmt) = conn.prepare(
                "SELECT passage_id, color FROM highlights \
                 WHERE bible_id = ?1 AND color IS NOT NULL AND passage_id LIKE ?2 || '.%'",
            ) else {
                return Vec::new();
            };
            stmt.query_map(rusqlite::params![bible_id, prefix], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bible_id, prefix);
            Vec::new()
        }
    }

    /// Platform-version rows awaiting push (offline-WEB rows stay local).
    pub fn pending_highlights(&self) -> Vec<LocalHighlight> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return Vec::new() };
            let Ok(mut stmt) = conn.prepare(
                "SELECT bible_id, passage_id, color, updated_at, dirty FROM highlights \
                 WHERE dirty = 1 AND bible_id != 0",
            ) else {
                return Vec::new();
            };
            stmt.query_map([], |r| {
                Ok(LocalHighlight {
                    bible_id: r.get(0)?,
                    passage_id: r.get(1)?,
                    color: r.get(2)?,
                    updated_at: r.get(3)?,
                    dirty: r.get::<_, i64>(4)? != 0,
                })
            })
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Vec::new()
        }
    }

    /// Confirm a pushed change: clear dirty, purge confirmed tombstones.
    pub fn mark_highlight_synced(&self, bible_id: u32, passage_id: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(conn) = self.conn.lock() {
                let _ = conn.execute(
                    "DELETE FROM highlights WHERE bible_id = ?1 AND passage_id = ?2 AND color IS NULL",
                    rusqlite::params![bible_id, passage_id],
                );
                let _ = conn.execute(
                    "UPDATE highlights SET dirty = 0 WHERE bible_id = ?1 AND passage_id = ?2",
                    rusqlite::params![bible_id, passage_id],
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bible_id, passage_id);
        }
    }

    /// Apply a pulled remote highlight during merge. Dirty local rows that
    /// are at least as new win and are left untouched.
    pub fn apply_remote_highlight(
        &self,
        bible_id: u32,
        passage_id: &str,
        color: &str,
        remote_updated_at: i64,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return };
            let local: Option<(i64, i64)> = conn
                .query_row(
                    "SELECT updated_at, dirty FROM highlights WHERE bible_id = ?1 AND passage_id = ?2",
                    rusqlite::params![bible_id, passage_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .ok();
            if let Some((updated_at, dirty)) = local {
                if dirty != 0 && updated_at >= remote_updated_at {
                    return; // local change is newer; push will win later
                }
            }
            let _ = conn.execute(
                "INSERT INTO highlights(bible_id, passage_id, color, updated_at, dirty) \
                 VALUES(?1, ?2, ?3, ?4, 0) \
                 ON CONFLICT(bible_id, passage_id) DO UPDATE SET \
                   color = excluded.color, updated_at = excluded.updated_at, dirty = 0",
                rusqlite::params![bible_id, passage_id, color, remote_updated_at],
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bible_id, passage_id, color, remote_updated_at);
        }
    }

    // -- Notes ---------------------------------------------------------------

    pub fn create_note(&self, note: &LocalNote) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return false };
            conn.execute(
                "INSERT INTO notes(local_id, server_id, request_id, title, content, color, \
                    bible_id, passage_id, language_tag, tags, status, created_at, updated_at, \
                    dirty, deleted) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,1,0)",
                rusqlite::params![
                    note.local_id,
                    note.server_id,
                    note.request_id,
                    note.title,
                    note.content,
                    note.color,
                    note.bible_id.map(|b| b as i64),
                    note.passage_id,
                    note.language_tag,
                    note.tags.join(","),
                    note.status,
                    note.created_at,
                    note.updated_at,
                ],
            )
            .is_ok()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = note;
            false
        }
    }

    pub fn update_note_local(
        &self,
        local_id: &str,
        title: Option<&str>,
        content: &str,
        color: Option<&str>,
        tags: &[String],
        status: &str,
        now: i64,
    ) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return false };
            conn.execute(
                "UPDATE notes SET title = ?2, content = ?3, color = ?4, tags = ?5, \
                    status = ?6, updated_at = ?7, dirty = 1 \
                 WHERE local_id = ?1 AND deleted = 0",
                rusqlite::params![local_id, title, content, color, tags.join(","), status, now],
            )
            .map(|n| n > 0)
            .unwrap_or(false)
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (local_id, title, content, color, tags, status, now);
            false
        }
    }

    /// Delete locally: hard-delete never-pushed notes, tombstone the rest so
    /// the sync layer can push the delete.
    pub fn delete_note_local(&self, local_id: &str, now: i64) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return false };
            let tombstoned = conn
                .execute(
                    "UPDATE notes SET deleted = 1, dirty = 1, updated_at = ?2 WHERE local_id = ?1 AND server_id IS NOT NULL",
                    rusqlite::params![local_id, now],
                )
                .unwrap_or(0);
            let purged = conn
                .execute(
                    "DELETE FROM notes WHERE local_id = ?1 AND server_id IS NULL",
                    rusqlite::params![local_id],
                )
                .unwrap_or(0);
            tombstoned > 0 || purged > 0
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (local_id, now);
            false
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn row_to_note(r: &rusqlite::Row<'_>) -> rusqlite::Result<LocalNote> {
        let tags_raw: String = r.get(9)?;
        Ok(LocalNote {
            local_id: r.get(0)?,
            server_id: r.get(1)?,
            request_id: r.get(2)?,
            title: r.get(3)?,
            content: r.get(4)?,
            color: r.get(5)?,
            bible_id: r.get::<_, Option<i64>>(6)?.map(|b| b as u32),
            passage_id: r.get(7)?,
            language_tag: r.get(8)?,
            tags: if tags_raw.is_empty() {
                Vec::new()
            } else {
                tags_raw.split(',').map(str::to_owned).collect()
            },
            status: r.get(10)?,
            created_at: r.get(11)?,
            updated_at: r.get(12)?,
            dirty: r.get::<_, i64>(13)? != 0,
            deleted: r.get::<_, i64>(14)? != 0,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    const NOTE_COLS: &str = "local_id, server_id, request_id, title, content, color, \
        bible_id, passage_id, language_tag, tags, status, created_at, updated_at, dirty, deleted";

    /// Visible notes, most recently updated first.
    pub fn list_notes(&self) -> Vec<LocalNote> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return Vec::new() };
            let Ok(mut stmt) = conn.prepare(&format!(
                "SELECT {} FROM notes WHERE deleted = 0 ORDER BY updated_at DESC",
                Self::NOTE_COLS
            )) else {
                return Vec::new();
            };
            stmt.query_map([], Self::row_to_note)
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Vec::new()
        }
    }

    /// Visible notes attached to a chapter (passage `BOOK.CHAPTER[.verse…]`).
    pub fn notes_for_chapter(&self, book: &str, chapter: u16) -> Vec<LocalNote> {
        let prefix = format!("{book}.{chapter}");
        self.list_notes()
            .into_iter()
            .filter(|n| {
                n.passage_id
                    .as_deref()
                    .map(|p| p == prefix || p.starts_with(&format!("{prefix}.")))
                    .unwrap_or(false)
            })
            .collect()
    }

    /// Notes awaiting push (creates, updates, tombstone deletes).
    pub fn pending_notes(&self) -> Vec<LocalNote> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return Vec::new() };
            let Ok(mut stmt) = conn.prepare(&format!(
                "SELECT {} FROM notes WHERE dirty = 1 ORDER BY updated_at ASC",
                Self::NOTE_COLS
            )) else {
                return Vec::new();
            };
            stmt.query_map([], Self::row_to_note)
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Vec::new()
        }
    }

    /// Confirm a pushed create/update. `server_id` binds a new local note to
    /// its server identity; `updated_at` is the server's updated_dt epoch.
    pub fn mark_note_synced(&self, local_id: &str, server_id: &str, server_updated_at: i64) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(conn) = self.conn.lock() {
                let _ = conn.execute(
                    "UPDATE notes SET server_id = ?2, updated_at = ?3, dirty = 0 \
                     WHERE local_id = ?1",
                    rusqlite::params![local_id, server_id, server_updated_at],
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (local_id, server_id, server_updated_at);
        }
    }

    /// Confirm a pushed delete: purge the tombstone row.
    pub fn purge_note(&self, local_id: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(conn) = self.conn.lock() {
                let _ = conn.execute(
                    "DELETE FROM notes WHERE local_id = ?1",
                    rusqlite::params![local_id],
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = local_id;
        }
    }

    /// Merge one pulled remote note. Dirty local rows at least as new as the
    /// server copy win (the push that follows will resolve it); a local
    /// tombstone older than the server copy resurrects.
    #[allow(clippy::too_many_arguments)]
    pub fn apply_remote_note(
        &self,
        server_id: &str,
        title: Option<&str>,
        content: &str,
        color: Option<&str>,
        bible_id: Option<u32>,
        passage_id: Option<&str>,
        language_tag: Option<&str>,
        tags: &[String],
        status: &str,
        created_at: i64,
        updated_at: i64,
    ) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return };
            let local: Option<(String, i64, i64, i64)> = conn
                .query_row(
                    "SELECT local_id, updated_at, dirty, deleted FROM notes WHERE server_id = ?1",
                    rusqlite::params![server_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .ok();
            if let Some((local_id, local_updated, dirty, deleted)) = local {
                if dirty != 0 && deleted == 0 && local_updated >= updated_at {
                    return;
                }
                if dirty != 0 && deleted != 0 && local_updated >= updated_at {
                    return; // our delete is newer; tombstone stands
                }
                let _ = conn.execute(
                    "UPDATE notes SET title = ?2, content = ?3, color = ?4, bible_id = ?5, \
                        passage_id = ?6, language_tag = ?7, tags = ?8, status = ?9, \
                        updated_at = ?10, dirty = 0, deleted = 0 WHERE local_id = ?1",
                    rusqlite::params![
                        local_id,
                        title,
                        content,
                        color,
                        bible_id.map(|b| b as i64),
                        passage_id,
                        language_tag,
                        tags.join(","),
                        status,
                        updated_at,
                    ],
                );
                return;
            }
            let _ = conn.execute(
                "INSERT INTO notes(local_id, server_id, request_id, title, content, color, \
                    bible_id, passage_id, language_tag, tags, status, created_at, updated_at, \
                    dirty, deleted) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,0,0)",
                rusqlite::params![
                    new_uuid(),
                    server_id,
                    new_uuid(),
                    title,
                    content,
                    color,
                    bible_id.map(|b| b as i64),
                    passage_id,
                    language_tag,
                    tags.join(","),
                    status,
                    created_at,
                    updated_at,
                ],
            );
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (
                server_id, title, content, color, bible_id, passage_id, language_tag, tags, status,
                created_at, updated_at,
            );
        }
    }

    // -- Bookmarks (local only — the Platform API cannot sync these) -----------

    pub fn add_bookmark(&self, bible_id: u32, passage_id: &str, label: &str, now: i64) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return false };
            conn.execute(
                "INSERT INTO bookmarks(bible_id, passage_id, label, created_at) VALUES(?1,?2,?3,?4)",
                rusqlite::params![bible_id, passage_id, label, now],
            )
            .is_ok()
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (bible_id, passage_id, label, now);
            false
        }
    }

    pub fn list_bookmarks(&self) -> Vec<Bookmark> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Ok(conn) = self.conn.lock() else { return Vec::new() };
            let Ok(mut stmt) = conn.prepare(
                "SELECT id, bible_id, passage_id, label, created_at FROM bookmarks ORDER BY created_at DESC",
            ) else {
                return Vec::new();
            };
            stmt.query_map([], |r| {
                Ok(Bookmark {
                    id: r.get(0)?,
                    bible_id: r.get(1)?,
                    passage_id: r.get(2)?,
                    label: r.get(3)?,
                    created_at: r.get(4)?,
                })
            })
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
        }
        #[cfg(target_arch = "wasm32")]
        {
            Vec::new()
        }
    }

    pub fn delete_bookmark(&self, id: i64) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(conn) = self.conn.lock() {
                let _ = conn.execute(
                    "DELETE FROM bookmarks WHERE id = ?1",
                    rusqlite::params![id],
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = id;
        }
    }

    // -- Reading position (local only) -----------------------------------------

    pub fn set_position(&self, book: &str, chapter: u16, bible_id: Option<u32>) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Ok(conn) = self.conn.lock() {
                let _ = conn.execute(
                    "INSERT INTO reading_position(id, book, chapter, bible_id) VALUES(1, ?1, ?2, ?3) \
                     ON CONFLICT(id) DO UPDATE SET book = excluded.book, \
                       chapter = excluded.chapter, bible_id = excluded.bible_id",
                    rusqlite::params![book, chapter, bible_id.map(|b| b as i64)],
                );
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (book, chapter, bible_id);
        }
    }

    pub fn position(&self) -> Option<(String, u16, Option<u32>)> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let conn = self.conn.lock().ok()?;
            conn.query_row(
                "SELECT book, chapter, bible_id FROM reading_position WHERE id = 1",
                [],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)? as u16,
                        r.get::<_, Option<i64>>(2)?.map(|b| b as u32),
                    ))
                },
            )
            .ok()
        }
        #[cfg(target_arch = "wasm32")]
        {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> (std::path::PathBuf, UserStore) {
        let dir = std::env::temp_dir().join(format!(
            "bible-app-userdata-{}-{tag}",
            std::process::id()
        ));
        let path = dir.join("user-data.sqlite");
        let _ = std::fs::remove_dir_all(&dir);
        let store = UserStore::open_at(&path).expect("store opens");
        (dir, store)
    }

    #[test]
    fn rfc3339_parsing() {
        assert_eq!(parse_rfc3339_to_unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_rfc3339_to_unix("2026-10-23T17:05:00Z"),
            parse_rfc3339_to_unix("2026-10-23T17:05:00.999Z")
        );
        assert_eq!(
            parse_rfc3339_to_unix("2026-10-23T19:05:00+02:00"),
            parse_rfc3339_to_unix("2026-10-23T17:05:00Z")
        );
        assert_eq!(parse_rfc3339_to_unix("2026-13-01T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_to_unix("garbage"), None);
        assert_eq!(parse_rfc3339_to_unix("2026-10-23"), None);
    }

    #[test]
    fn data_file_resolution() {
        assert_eq!(
            default_data_file_in(Some("/xdg"), Some("/home/u")),
            Some(std::path::PathBuf::from("/xdg/bible-app/user-data.sqlite"))
        );
        assert_eq!(
            default_data_file_in(None, Some("/home/u")),
            Some(std::path::PathBuf::from("/home/u/.local/share/bible-app/user-data.sqlite"))
        );
    }

    #[test]
    fn highlight_lifecycle_and_pending() {
        let (dir, s) = temp_store("hl");
        s.upsert_highlight(3034, "JHN.3.16", Some("fffe00"), 100);
        s.upsert_highlight(0, "JHN.3.16", Some("00d6ff"), 100); // WEB local only
        assert_eq!(s.highlight_color(3034, "JHN.3.16").as_deref(), Some("fffe00"));
        assert_eq!(
            s.highlights_with_prefix(3034, "JHN.3"),
            vec![("JHN.3.16".to_owned(), "fffe00".to_owned())]
        );
        // Only the Platform-version row is pending push.
        let pending = s.pending_highlights();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].bible_id, 3034);
        s.mark_highlight_synced(3034, "JHN.3.16");
        assert!(s.pending_highlights().is_empty());
        // Delete: tombstone, pushed, then purged.
        s.upsert_highlight(3034, "JHN.3.16", None, 200);
        assert_eq!(s.highlight_color(3034, "JHN.3.16"), None);
        assert_eq!(s.pending_highlights().len(), 1);
        assert!(s.pending_highlights()[0].color.is_none());
        s.mark_highlight_synced(3034, "JHN.3.16");
        assert!(s.pending_highlights().is_empty());
        assert_eq!(s.highlight_color(3034, "JHN.3.16"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_merge_respects_dirty_local() {
        let (dir, s) = temp_store("merge");
        s.upsert_highlight(3034, "MAT.1.1", Some("aa0000"), 500);
        // Older remote loses to dirty-newer local.
        s.apply_remote_highlight(3034, "MAT.1.1", "00aa00", 400);
        assert_eq!(s.highlight_color(3034, "MAT.1.1").as_deref(), Some("aa0000"));
        assert_eq!(s.pending_highlights().len(), 1);
        // Newer remote overwrites and cleans.
        s.apply_remote_highlight(3034, "MAT.1.1", "00aa00", 600);
        assert_eq!(s.highlight_color(3034, "MAT.1.1").as_deref(), Some("00aa00"));
        assert!(s.pending_highlights().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn note_lifecycle() {
        let (dir, s) = temp_store("notes");
        let note = LocalNote {
            local_id: new_uuid(),
            server_id: None,
            request_id: new_uuid(),
            title: Some("Morning".into()),
            content: "trust".into(),
            color: Some("44aa44".into()),
            bible_id: Some(3034),
            passage_id: Some("JHN.3.16".into()),
            language_tag: Some("en".into()),
            tags: vec!["faith".into(), "hope".into()],
            status: "private".into(),
            created_at: 100,
            updated_at: 100,
            dirty: true,
            deleted: false,
        };
        assert!(s.create_note(&note));
        assert_eq!(s.list_notes().len(), 1);
        assert_eq!(s.notes_for_chapter("JHN", 3).len(), 1);
        assert_eq!(s.notes_for_chapter("JHN", 4).len(), 0);
        assert_eq!(s.pending_notes().len(), 1);
        s.mark_note_synced(&note.local_id, "40638", 150);
        assert!(s.pending_notes().is_empty());
        assert_eq!(s.list_notes()[0].server_id.as_deref(), Some("40638"));
        // Local delete of a synced note tombstones for the push.
        assert!(s.delete_note_local(&note.local_id, 200));
        assert!(s.list_notes().is_empty());
        assert_eq!(s.pending_notes().len(), 1);
        assert!(s.pending_notes()[0].deleted);
        s.purge_note(&note.local_id);
        assert!(s.pending_notes().is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn remote_note_insert_and_conflict() {
        let (dir, s) = temp_store("remote");
        s.apply_remote_note(
            "99", None, "server text", None, Some(3034), Some("ROM.8.28"), None,
            &["x".into()], "private", 1000, 1100,
        );
        let notes = s.list_notes();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].content, "server text");
        assert!(!notes[0].dirty);
        // Dirty local newer than server wins merge.
        let local_id = notes[0].local_id.clone();
        assert!(s.update_note_local(&local_id, None, "local edit", None, &[], "private", 1200));
        s.apply_remote_note(
            "99", None, "server newer text", None, Some(3034), Some("ROM.8.28"), None,
            &[], "private", 1000, 1150,
        );
        assert_eq!(s.list_notes()[0].content, "local edit");
        assert!(s.list_notes()[0].dirty);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bookmarks_and_position() {
        let (dir, s) = temp_store("misc");
        assert!(s.add_bookmark(3034, "PSA.23", "comfort", 100));
        assert_eq!(s.list_bookmarks().len(), 1);
        s.delete_bookmark(s.list_bookmarks()[0].id);
        assert!(s.list_bookmarks().is_empty());
        assert_eq!(s.position(), None);
        s.set_position("JHN", 3, Some(3034));
        assert_eq!(s.position(), Some(("JHN".to_owned(), 3, Some(3034))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
