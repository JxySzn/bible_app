//! YouVersion Platform REST client (the official Bible.com API).
//!
//! Docs: <https://developers.youversion.com> (verified 2026-12-16).
//!
//! Contract points that shape this crate:
//! - Every request needs an App Key in the `X-YVP-App-Key` header. The key
//!   comes from the `YVP_APP_KEY` environment variable or, for packaged
//!   desktop installs (where the shell environment is not inherited), from
//!   `~/.config/bible-app/youversion-app-key` (first line, trimmed).
//!   The key is never committed and never embedded in the binary.
//! - A Bible version is only readable if the owning organization accepted
//!   that publisher's license (`403` otherwise; metadata included). Callers
//!   must discover versions via [`BibleClient::list_bibles`] instead of
//!   hardcoding ids.
//! - "Caching is not a license to keep a copy": responses are cached
//!   in-memory only, per-user, for exactly the `Cache-Control` `max-age`
//!   (minus `Age`) the server sent. `no-store`/`no-cache`/missing `max-age`
//!   and all error responses are never cached. Nothing is persisted to disk,
//!   so there is no offline library of licensed text.
//! - Search returns references only; text comes from the passages endpoint.
//! - Attribution (`copyright`, falling back to `promotional_content`) is
//!   required on every displayed passage; see [`BibleMeta::attribution`].
//!
//! On `wasm32` there is no HTTP client (the screenshot harness must stay
//! hermetic), so [`shared_client`] is `None` and methods return
//! [`ApiError::UnsupportedPlatform`].

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub mod auth;

use serde::{Deserialize, Serialize};

pub const BASE_URL: &str = "https://api.youversion.com/v1";
pub const BIBLE_CSS_URL: &str = "https://cdn.youversion.com/platform/1/bible.css";
const MAX_PAGES: usize = 20;
const MAX_KEY_FILE_BYTES: u64 = 4096;

// ---------------------------------------------------------------------------
// App Key lookup
// ---------------------------------------------------------------------------

/// The configured App Key, if any: `YVP_APP_KEY` first, then the config file
/// `$XDG_CONFIG_HOME/bible-app/youversion-app-key` or
/// `~/.config/bible-app/youversion-app-key` (first line, trimmed).
#[cfg(not(target_arch = "wasm32"))]
pub fn app_key() -> Option<String> {
    if let Ok(v) = std::env::var("YVP_APP_KEY") {
        let v = v.trim().to_owned();
        if !v.is_empty() {
            return Some(v);
        }
    }
    for path in key_file_candidates() {
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.len() > MAX_KEY_FILE_BYTES {
                continue;
            }
            if let Ok(text) = std::fs::read_to_string(&path) {
                if let Some(line) = text.lines().next() {
                    let v = line.trim().to_owned();
                    if !v.is_empty() {
                        return Some(v);
                    }
                }
            }
        }
    }
    None
}

#[cfg(target_arch = "wasm32")]
pub fn app_key() -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn key_file_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        if !xdg.trim().is_empty() {
            out.push(PathBuf::from(xdg).join("bible-app").join("youversion-app-key"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.trim().is_empty() {
            out.push(
                PathBuf::from(home)
                    .join(".config")
                    .join("bible-app")
                    .join("youversion-app-key"),
            );
        }
    }
    out
}

pub fn has_app_key() -> bool {
    app_key().is_some()
}

/// Fonts API stylesheet URL for "Untitled Serif" (font id 1). The key must be
/// URL-encoded; do not download or self-host the font files (per docs).
pub fn fonts_stylesheet_url(key: &str) -> String {
    format!(
        "https://api.youversion.com/v1/fonts/1/stylesheet?app_key={}",
        percent_encode(key)
    )
}

fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Errors (status-first parsing: bodies differ by layer, 429 is text/plain)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    MissingKey,
    UnsupportedPlatform,
    /// 401 — missing/invalid App Key (gateway fault envelope).
    Unauthorized(String),
    /// 403 — key valid, but this App Key is not licensed for the resource.
    Forbidden(String),
    /// 404 — does not exist, or (search) not available to this App Key.
    NotFound(String),
    /// 429 — plain-text `Rate limit exceeded.` plus optional `Retry-After`.
    RateLimited { retry_after: Option<u64> },
    /// 400/422 — invalid or missing parameters.
    Validation(String),
    /// 5xx — retry with backoff.
    Server(u16, String),
    Network(String),
    Parse(String),
    Http { status: u16, message: String },
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ApiError::MissingKey => write!(f, "no YouVersion App Key configured (set YVP_APP_KEY or ~/.config/bible-app/youversion-app-key)"),
            ApiError::UnsupportedPlatform => write!(f, "YouVersion API is unavailable on this platform"),
            ApiError::Unauthorized(m) => write!(f, "unauthorized (401): {m}"),
            ApiError::Forbidden(m) => write!(f, "forbidden (403, version not licensed for this App Key): {m}"),
            ApiError::NotFound(m) => write!(f, "not found (404): {m}"),
            ApiError::RateLimited { retry_after } => match retry_after {
                Some(s) => write!(f, "rate limited (429), retry after {s}s"),
                None => write!(f, "rate limited (429)"),
            },
            ApiError::Validation(m) => write!(f, "validation error: {m}"),
            ApiError::Server(c, m) => write!(f, "server error ({c}): {m}"),
            ApiError::Network(m) => write!(f, "network error: {m}"),
            ApiError::Parse(m) => write!(f, "parse error: {m}"),
            ApiError::Http { status, message } => write!(f, "http {status}: {message}"),
        }
    }
}

impl std::error::Error for ApiError {}

/// Best-effort message from an error body: gateway `fault.faultstring`,
/// then `message`, then `error_description` / `error`, else trimmed raw text.
pub fn error_message(body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(body) {
        if let Some(s) = v.pointer("/fault/faultstring").and_then(|x| x.as_str()) {
            return s.to_owned();
        }
        for key in ["message", "error_description", "error"] {
            if let Some(s) = v.get(key).and_then(|x| x.as_str()) {
                if !s.is_empty() {
                    return s.to_owned();
                }
            }
        }
    }
    let t = body.trim();
    if t.chars().count() > 200 {
        t.chars().take(200).collect()
    } else {
        t.to_owned()
    }
}

/// Map an HTTP status + body to an error. `429` bodies are `text/plain`,
/// never JSON — callers must check status before parsing (we do).
pub fn error_from_response(status: u16, body: &str, retry_after: Option<u64>) -> ApiError {
    let msg = error_message(body);
    match status {
        401 => ApiError::Unauthorized(msg),
        403 => ApiError::Forbidden(msg),
        404 => ApiError::NotFound(msg),
        429 => ApiError::RateLimited { retry_after },
        400 | 422 => ApiError::Validation(msg),
        500..=599 => ApiError::Server(status, msg),
        _ => ApiError::Http { status, message: msg },
    }
}

// ---------------------------------------------------------------------------
// Cache-Control handling (RFC 9111 subset the docs require)
// ---------------------------------------------------------------------------

/// How long a response may be reused: `max-age` minus `Age`, or `None` when
/// `no-store`/`no-cache` is present or there is no usable `max-age`.
/// (`private` is acceptable here: the cache is in-memory and per-user.)
pub fn cache_ttl(cache_control: Option<&str>, age_secs: Option<u64>) -> Option<Duration> {
    let cc = cache_control?;
    let mut max_age: Option<u64> = None;
    for directive in cc.split(',') {
        let d = directive.trim().to_ascii_lowercase();
        if d == "no-store" || d == "no-cache" {
            return None;
        }
        if let Some(v) = d.strip_prefix("max-age=") {
            max_age = v.trim().trim_matches('"').parse::<u64>().ok();
        }
    }
    max_age.map(|n| Duration::from_secs(n.saturating_sub(age_secs.unwrap_or(0))))
}

// ---------------------------------------------------------------------------
// Wire types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BibleMeta {
    pub id: u32,
    #[serde(default)]
    pub abbreviation: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub localized_abbreviation: Option<String>,
    #[serde(default)]
    pub localized_title: Option<String>,
    #[serde(default)]
    pub language_tag: Option<String>,
    #[serde(default)]
    pub copyright: Option<String>,
    #[serde(default)]
    pub promotional_content: Option<String>,
    #[serde(default)]
    pub publisher_name: Option<String>,
    #[serde(default)]
    pub books: Vec<String>,
}

impl BibleMeta {
    /// Required display attribution: `copyright`, else `promotional_content`.
    /// Example payloads wrap the text in literal quotes; strip one pair.
    pub fn attribution(&self) -> Option<String> {
        clean_attribution(self.copyright.as_deref())
            .or_else(|| clean_attribution(self.promotional_content.as_deref()))
    }

    pub fn display_abbreviation(&self) -> &str {
        if !self.abbreviation.trim().is_empty() {
            &self.abbreviation
        } else if let Some(a) = &self.localized_abbreviation {
            a
        } else {
            ""
        }
    }
}

pub fn clean_attribution(raw: Option<&str>) -> Option<String> {
    let mut t = raw?.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t = t[1..t.len() - 1].trim();
    }
    if t.is_empty() || t.eq_ignore_ascii_case("null") {
        None
    } else {
        Some(t.to_owned())
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct BibleCollection {
    #[serde(default)]
    pub data: Vec<BibleMeta>,
    #[serde(default)]
    pub next_page_token: Option<String>,
    #[serde(default)]
    pub total_size: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Passage {
    pub id: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub reference: String,
}

/// A chapter fetched for display: API HTML wrapped in the documented
/// rendering container, plus the mandatory attribution text.
#[derive(Debug, Clone, PartialEq)]
pub struct YvChapter {
    pub html: String,
    pub reference: String,
    pub attribution: String,
}

/// Wrap raw REST HTML for display. The docs' no-SDK path renders
/// `passage.content` inside `[data-yv-sdk][data-slot="yv-bible-renderer"]`
/// with `bible.css`; the API states this HTML is safe to render.
pub fn wrap_passage_html(html: &str) -> String {
    format!("<div data-yv-sdk=\"\" data-slot=\"yv-bible-renderer\">{html}</div>")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassageFormat {
    Text,
    Html,
}

impl PassageFormat {
    pub fn as_str(&self) -> &'static str {
        match self {
            PassageFormat::Text => "text",
            PassageFormat::Html => "html",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct VerseRef {
    pub reference: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SearchVersesPage {
    #[serde(default)]
    pub verses: Vec<VerseRef>,
    #[serde(default)]
    pub next_page_token: Option<String>,
    #[serde(default)]
    pub user_intent: Option<String>,
    #[serde(default)]
    pub did_you_mean: Vec<String>,
    #[serde(default)]
    pub search_instead_for: Option<String>,
}

// ---------------------------------------------------------------------------
// User-data wire types (sign-in required; see `auth` module and the
// Sign-in / Notes / Highlights guides, verified 2026-12-16)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Highlight {
    pub bible_id: u32,
    pub passage_id: String,
    /// Six lowercase hex digits, no `#` (API pattern `^[0-9a-f]{6}$`).
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct HighlightCollection {
    #[serde(default)]
    data: Vec<Highlight>,
    #[serde(default)]
    next_page_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NotePassage {
    pub bible_id: u32,
    pub passage_id: String,
}

/// A signed-in user's note. The server is authoritative once `id` exists.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Note {
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    pub content: String,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub passage: Option<NotePassage>,
    #[serde(default)]
    pub language_tag: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub status: String,
    #[serde(default)]
    pub created_dt: Option<String>,
    #[serde(default)]
    pub updated_dt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
struct NotePage {
    #[serde(default)]
    data: Vec<Note>,
    #[serde(default)]
    next_page_token: Option<String>,
}

/// Create body. `request_id` is generated once per logical note by the call
/// store and reused on retry, making creates idempotent server-side.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NoteCreate {
    pub request_id: String,
    pub content: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passage: Option<NotePassage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language_tag: Option<String>,
    #[serde(skip_serializing_if = "is_empty_strings")]
    pub tags: Vec<String>,
}

fn is_empty_strings(v: &[String]) -> bool {
    v.is_empty()
}

/// Partial update. `Some(None)` clears a nullable field (sent as JSON null);
/// `None` leaves the field untouched. `content`/`status` cannot be null.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NotePatch {
    pub title: Option<Option<String>>,
    pub content: Option<String>,
    pub status: Option<String>,
    pub color: Option<Option<String>>,
    pub passage: Option<Option<NotePassage>>,
    pub language_tag: Option<Option<String>>,
    pub tags: Option<Option<Vec<String>>>,
}

impl NotePatch {
    fn to_json(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        let mut put_opt = |key: &str, v: &Option<Option<serde_json::Value>>| {
            if let Some(inner) = v {
                m.insert(key.to_owned(), inner.clone().unwrap_or(serde_json::Value::Null));
            }
        };
        put_opt("title", &self.title.clone().map(|o| o.map(|s| serde_json::Value::String(s))));
        put_opt("color", &self.color.clone().map(|o| o.map(|s| serde_json::Value::String(s))));
        put_opt(
            "language_tag",
            &self.language_tag.clone().map(|o| o.map(|s| serde_json::Value::String(s))),
        );
        put_opt(
            "passage",
            &self.passage.clone().map(|o| {
                o.map(|p| serde_json::to_value(p).unwrap_or(serde_json::Value::Null))
            }),
        );
        put_opt(
            "tags",
            &self.tags.clone().map(|o| {
                o.map(|t| {
                    serde_json::Value::Array(
                        t.into_iter().map(serde_json::Value::String).collect(),
                    )
                })
            }),
        );
        if let Some(c) = &self.content {
            m.insert("content".into(), serde_json::Value::String(c.clone()));
        }
        if let Some(s) = &self.status {
            m.insert("status".into(), serde_json::Value::String(s.clone()));
        }
        serde_json::Value::Object(m)
    }
}

fn valid_highlight_passage(p: &str) -> bool {
    !p.is_empty()
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
}

fn valid_note_passage(p: &str) -> bool {
    !p.is_empty()
        && p.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '+'))
}

/// Six hex digits, normalized to the API's lowercase form.
fn normalize_color(color: &str) -> Result<String, ApiError> {
    let c = color.trim().trim_start_matches('#').to_ascii_lowercase();
    if c.len() == 6 && c.chars().all(|ch| ch.is_ascii_hexdigit()) {
        Ok(c)
    } else {
        Err(ApiError::Validation(format!(
            "invalid highlight color {color:?} (want 6 hex digits)"
        )))
    }
}

// ---------------------------------------------------------------------------
// Client
// ---------------------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
struct CachedEntry {
    body: String,
    expires: Instant,
}

pub fn shared_client() -> Option<BibleClient> {
    shared_client_impl()
}

#[cfg(not(target_arch = "wasm32"))]
fn shared_client_impl() -> Option<BibleClient> {
    static SHARED: OnceLock<Option<BibleClient>> = OnceLock::new();
    SHARED.get_or_init(|| BibleClient::from_env().ok()).clone()
}

#[cfg(target_arch = "wasm32")]
fn shared_client_impl() -> Option<BibleClient> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct BibleClient {
    base_url: String,
    app_key: String,
    http: reqwest::Client,
    cache: std::sync::Arc<Mutex<HashMap<String, CachedEntry>>>,
}

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone)]
pub struct BibleClient {
    app_key: String,
}

impl BibleClient {
    pub fn from_env() -> Result<Self, ApiError> {
        let key = app_key().ok_or(ApiError::MissingKey)?;
        Ok(Self::with_base_url(key, BASE_URL))
    }

    pub fn new(app_key: impl Into<String>) -> Self {
        Self::with_base_url(app_key, BASE_URL)
    }

    pub fn with_base_url(app_key: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self::build(app_key.into(), base_url.into())
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn build(app_key: String, base_url: String) -> Self {
        BibleClient {
            base_url: base_url.trim_end_matches('/').to_owned(),
            app_key,
            http: reqwest::Client::new(),
            cache: std::sync::Arc::new(Mutex::new(HashMap::new())),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn build(app_key: String, _base_url: String) -> Self {
        BibleClient { app_key }
    }

    pub fn app_key(&self) -> &str {
        &self.app_key
    }

    /// Versions this App Key is licensed for, in `language` (e.g. `"en"`).
    /// Follows `next_page_token` (bounded). `204` yields an empty list.
    pub async fn list_bibles(&self, language: &str) -> Result<Vec<BibleMeta>, ApiError> {
        if language.is_empty()
            || !language
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '*' | '_'))
        {
            return Err(ApiError::Validation(format!(
                "invalid language range: {language:?}"
            )));
        }
        let mut out = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut url = self.url("/bibles");
            url.query_pairs_mut()
                .append_pair("language_ranges[]", language)
                .append_pair("page_size", "99");
            if let Some(t) = &token {
                url.query_pairs_mut().append_pair("page_token", t);
            }
            let page: Option<BibleCollection> = self.get_json(url).await?;
            let Some(page) = page else { break }; // 204: no content
            let next = page.next_page_token.filter(|t| !t.is_empty());
            out.extend(page.data);
            token = next;
            if token.is_none() {
                break;
            }
        }
        Ok(out)
    }

    pub async fn get_bible(&self, bible_id: u32) -> Result<BibleMeta, ApiError> {
        let page: Option<BibleMeta> = self.get_json(self.url(&format!("/bibles/{bible_id}"))).await?;
        page.ok_or_else(|| ApiError::NotFound(format!("bible {bible_id} not found")))
    }

    /// A verse (`JHN.3.16`), in-chapter range (`JHN.3.16-18`), chapter
    /// (`JHN.3`) or introduction (`GEN.INTRO`). Ranges cannot cross chapters.
    pub async fn get_passage(
        &self,
        bible_id: u32,
        passage_id: &str,
        format: PassageFormat,
    ) -> Result<Passage, ApiError> {
        if passage_id.is_empty()
            || !passage_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        {
            return Err(ApiError::Validation(format!(
                "invalid passage id: {passage_id:?}"
            )));
        }
        let mut url = self.url(&format!("/bibles/{bible_id}/passages/{passage_id}"));
        url.query_pairs_mut().append_pair("format", format.as_str());
        if format == PassageFormat::Html {
            url.query_pairs_mut()
                .append_pair("include_headings", "true")
                .append_pair("include_notes", "true");
        }
        let page: Option<Passage> = self.get_json(url).await?;
        page.ok_or_else(|| {
            ApiError::NotFound(format!("passage {passage_id} for version {bible_id} not found"))
        })
    }

    /// Whole chapter as display-ready HTML plus attribution.
    pub async fn get_chapter_html(
        &self,
        bible_id: u32,
        book_usfm: &str,
        chapter: u16,
    ) -> Result<Passage, ApiError> {
        self.get_passage(
            bible_id,
            &format!("{book_usfm}.{chapter}"),
            PassageFormat::Html,
        )
        .await
    }

    /// Verse search: references only (resolve text via `get_passage`).
    pub async fn search_verses(
        &self,
        query: &str,
        bible_id: u32,
        page_token: Option<&str>,
    ) -> Result<SearchVersesPage, ApiError> {
        let q = query.trim();
        if q.is_empty() || q.chars().count() > 100 {
            return Err(ApiError::Validation(
                "search query must be 1-100 characters".into(),
            ));
        }
        let mut url = self.url("/search-verses");
        url.query_pairs_mut()
            .append_pair("query", q)
            .append_pair("bible_id", &bible_id.to_string())
            .append_pair("page_size", "25");
        if let Some(t) = page_token {
            if !t.is_empty() {
                url.query_pairs_mut().append_pair("page_token", t);
            }
        }
        let page: Option<SearchVersesPage> = self.get_json(url).await?;
        Ok(page.unwrap_or(SearchVersesPage {
            verses: Vec::new(),
            next_page_token: None,
            user_intent: None,
            did_you_mean: Vec::new(),
            search_instead_for: None,
        }))
    }

    // -- User sign-in & user data -----------------------------------------
    //
    // These calls act on the signed-in user's account, so they are never
    // cached (not even when the server offers a max-age) — the in-memory
    // cache in `get_raw` is for Bible content only.

    /// `https://api.youversion.com` derived from `base_url` (which ends in
    /// `/v1` for content; auth endpoints live at the host root).
    fn auth_base(&self) -> String {
        #[cfg(not(target_arch = "wasm32"))]
        let base = self.base_url.as_str();
        #[cfg(target_arch = "wasm32")]
        let base = BASE_URL;
        base.strip_suffix("/v1").unwrap_or(base).to_owned()
    }

    fn auth_url(&self, path: &str) -> url::Url {
        url::Url::parse(&format!("{}{path}", self.auth_base()))
            .expect("auth_base + path is a valid URL")
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn authed_send(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<Option<String>, ApiError> {
        let resp = req
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        match status {
            204 => Ok(None),
            429 => {
                let retry_after = resp
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok());
                let _ = resp.text().await;
                Err(ApiError::RateLimited { retry_after })
            }
            200..=299 => Ok(Some(
                resp.text()
                    .await
                    .map_err(|e| ApiError::Network(e.to_string()))?,
            )),
            _ => {
                let body = resp.text().await.unwrap_or_default();
                Err(error_from_response(status, &body, None))
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn bearer_req(
        &self,
        method: reqwest::Method,
        url: url::Url,
        access_token: &str,
    ) -> Result<reqwest::RequestBuilder, ApiError> {
        if access_token.trim().is_empty() {
            return Err(ApiError::Validation(
                "missing access token (sign in first)".into(),
            ));
        }
        Ok(self
            .http
            .request(method, url)
            .header("X-YVP-App-Key", &self.app_key)
            .header("Authorization", format!("Bearer {access_token}"))
            .header("Accept", "application/json"))
    }

    /// Exchange an authorization code for tokens (Auth Call 3). Public
    /// client: PKCE verifier, no client secret.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn exchange_code(
        &self,
        code: &str,
        code_verifier: &str,
        redirect_uri: &str,
    ) -> Result<auth::TokenSet, ApiError> {
        let body: Vec<(&str, &str)> = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("client_id", self.app_key.as_str()),
            ("code_verifier", code_verifier),
        ];
        let text = self
            .authed_send(
                self.http
                    .post(self.auth_url("/auth/token"))
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .form(&body),
            )
            .await?
            .ok_or_else(|| ApiError::Parse("token endpoint returned no body".into()))?;
        serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn exchange_code(
        &self,
        _code: &str,
        _code_verifier: &str,
        _redirect_uri: &str,
    ) -> Result<auth::TokenSet, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    /// Rotate a (single-use) refresh token for a new token pair. Persist the
    /// returned pair immediately — see `auth::Session::apply_refresh`.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn refresh_tokens(&self, refresh_token: &str) -> Result<auth::TokenSet, ApiError> {
        if refresh_token.trim().is_empty() {
            return Err(ApiError::Validation("missing refresh token".into()));
        }
        let body: Vec<(&str, &str)> = vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
            ("client_id", self.app_key.as_str()),
        ];
        let text = self
            .authed_send(
                self.http
                    .post(self.auth_url("/auth/token"))
                    .header("Content-Type", "application/x-www-form-urlencoded")
                    .form(&body),
            )
            .await?
            .ok_or_else(|| ApiError::Parse("token endpoint returned no body".into()))?;
        serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn refresh_tokens(&self, _refresh_token: &str) -> Result<auth::TokenSet, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    /// Fetch the JWKS used to verify ID tokens.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn fetch_jwks(&self) -> Result<String, ApiError> {
        self.authed_send(
            self.http
                .get(self.auth_url("/.well-known/jwks.json"))
                .header("Accept", "application/json"),
        )
        .await?
        .ok_or_else(|| ApiError::Parse("JWKS endpoint returned no body".into()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn fetch_jwks(&self) -> Result<String, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    /// Fetch JWKS then verify an ID token in one step (sign-in path).
    pub async fn verify_id_token(
        &self,
        id_token: &str,
        expected_nonce: Option<&str>,
    ) -> Result<auth::UserInfo, ApiError> {
        let jwks = self.fetch_jwks().await?;
        auth::verify_id_token(id_token, &self.app_key, expected_nonce, &jwks)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn list_highlights(
        &self,
        access_token: &str,
        bible_id: u32,
        passage_id: &str,
    ) -> Result<Vec<Highlight>, ApiError> {
        if bible_id == 0 {
            return Err(ApiError::Validation("bible_id must be positive".into()));
        }
        if !valid_highlight_passage(passage_id) {
            return Err(ApiError::Validation(format!(
                "invalid passage id: {passage_id:?}"
            )));
        }
        let mut url = self.url("/highlights");
        url.query_pairs_mut()
            .append_pair("bible_id", &bible_id.to_string())
            .append_pair("passage_id", passage_id);
        let req = self.bearer_req(reqwest::Method::GET, url, access_token)?;
        match self.authed_send(req).await? {
            None => Ok(Vec::new()), // 204: no highlights in this passage
            Some(body) => {
                let page: HighlightCollection =
                    serde_json::from_str(&body).map_err(|e| ApiError::Parse(e.to_string()))?;
                Ok(page.data)
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn list_highlights(
        &self,
        _t: &str,
        _b: u32,
        _p: &str,
    ) -> Result<Vec<Highlight>, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    /// Create or update a highlight. Verse ranges are accepted server-side.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn upsert_highlight(
        &self,
        access_token: &str,
        bible_id: u32,
        passage_id: &str,
        color: &str,
    ) -> Result<Highlight, ApiError> {
        if bible_id == 0 {
            return Err(ApiError::Validation("bible_id must be positive".into()));
        }
        if !valid_highlight_passage(passage_id) {
            return Err(ApiError::Validation(format!(
                "invalid passage id: {passage_id:?}"
            )));
        }
        let color = normalize_color(color)?;
        let body = serde_json::json!({
            "request_id": auth::new_uuid()?,
            "highlight": {
                "bible_id": bible_id,
                "passage_id": passage_id,
                "color": color,
            }
        });
        let req = self
            .bearer_req(reqwest::Method::POST, self.url("/highlights"), access_token)?
            .json(&body);
        let text = self
            .authed_send(req)
            .await?
            .ok_or_else(|| ApiError::Parse("highlight create returned no body".into()))?;
        serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn upsert_highlight(
        &self,
        _t: &str,
        _b: u32,
        _p: &str,
        _c: &str,
    ) -> Result<Highlight, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    /// Clear a highlight. One DELETE per verse passage id (range deletes
    /// are unverified per the official SDK). 404 = already gone = success.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn delete_highlight(
        &self,
        access_token: &str,
        bible_id: u32,
        passage_id: &str,
    ) -> Result<(), ApiError> {
        if bible_id == 0 {
            return Err(ApiError::Validation("bible_id must be positive".into()));
        }
        if !valid_highlight_passage(passage_id) {
            return Err(ApiError::Validation(format!(
                "invalid passage id: {passage_id:?}"
            )));
        }
        let mut url = self.url(&format!("/highlights/{}", percent_encode(passage_id)));
        url.query_pairs_mut().append_pair("bible_id", &bible_id.to_string());
        let req = self.bearer_req(reqwest::Method::DELETE, url, access_token)?;
        match self.authed_send(req).await {
            Ok(_) => Ok(()),
            Err(ApiError::NotFound(_)) => Ok(()),
            Err(e) => Err(e),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn delete_highlight(&self, _t: &str, _b: u32, _p: &str) -> Result<(), ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn list_notes_page(
        &self,
        access_token: &str,
        passage_id: Option<&str>,
        bible_id: Option<u32>,
        page_token: Option<&str>,
    ) -> Result<(Vec<Note>, Option<String>), ApiError> {
        if let Some(p) = passage_id {
            if !valid_note_passage(p) {
                return Err(ApiError::Validation(format!("invalid passage id: {p:?}")));
            }
        }
        let mut url = self.url("/notes");
        if let Some(p) = passage_id {
            url.query_pairs_mut().append_pair("passage_id", p);
        }
        if let Some(b) = bible_id {
            url.query_pairs_mut().append_pair("bible_id", &b.to_string());
        }
        url.query_pairs_mut().append_pair("page_size", "99");
        if let Some(t) = page_token {
            url.query_pairs_mut().append_pair("page_token", t);
        }
        let req = self.bearer_req(reqwest::Method::GET, url, access_token)?;
        match self.authed_send(req).await? {
            None => Ok((Vec::new(), None)), // 204: no notes match
            Some(body) => {
                let page: NotePage =
                    serde_json::from_str(&body).map_err(|e| ApiError::Parse(e.to_string()))?;
                Ok((page.data, page.next_page_token.filter(|t| !t.is_empty())))
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn list_notes_page(
        &self,
        _t: &str,
        _p: Option<&str>,
        _b: Option<u32>,
        _pt: Option<&str>,
    ) -> Result<(Vec<Note>, Option<String>), ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    /// Every matching note, following `next_page_token` (bounded). A page
    /// may be empty yet carry a continuation token — keep following.
    pub async fn list_all_notes(
        &self,
        access_token: &str,
        passage_id: Option<&str>,
        bible_id: Option<u32>,
    ) -> Result<Vec<Note>, ApiError> {
        let mut out = Vec::new();
        let mut token: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let (mut page, next) = self
                .list_notes_page(access_token, passage_id, bible_id, token.as_deref())
                .await?;
            out.append(&mut page);
            token = next;
            if token.is_none() {
                break;
            }
        }
        Ok(out)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn create_note(&self, access_token: &str, create: &NoteCreate) -> Result<Note, ApiError> {
        if create.request_id.trim().is_empty() {
            return Err(ApiError::Validation(
                "note create requires a request_id".into(),
            ));
        }
        if !matches!(create.status.as_str(), "private" | "public") {
            return Err(ApiError::Validation(format!(
                "invalid note status: {:?}",
                create.status
            )));
        }
        if let Some(c) = &create.color {
            normalize_color(c)?;
        }
        if let Some(p) = &create.passage {
            if p.bible_id == 0 || !valid_note_passage(&p.passage_id) {
                return Err(ApiError::Validation("invalid note passage".into()));
            }
        }
        let req = self
            .bearer_req(reqwest::Method::POST, self.url("/notes"), access_token)?
            .json(create);
        let text = self
            .authed_send(req)
            .await?
            .ok_or_else(|| ApiError::Parse("note create returned no body".into()))?;
        serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn create_note(&self, _t: &str, _c: &NoteCreate) -> Result<Note, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn get_note(&self, access_token: &str, note_id: &str) -> Result<Note, ApiError> {
        if note_id.trim().is_empty() {
            return Err(ApiError::Validation("note id is empty".into()));
        }
        let req = self.bearer_req(
            reqwest::Method::GET,
            self.url(&format!("/notes/{}", percent_encode(note_id))),
            access_token,
        )?;
        let text = self
            .authed_send(req)
            .await?
            .ok_or_else(|| ApiError::NotFound(format!("note {note_id} not found")))?;
        serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn get_note(&self, _t: &str, _id: &str) -> Result<Note, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn update_note(
        &self,
        access_token: &str,
        note_id: &str,
        patch: &NotePatch,
    ) -> Result<Note, ApiError> {
        if note_id.trim().is_empty() {
            return Err(ApiError::Validation("note id is empty".into()));
        }
        let body = patch.to_json();
        if body.as_object().map(|m| m.is_empty()).unwrap_or(true) {
            return Err(ApiError::Validation(
                "note patch must change at least one field".into(),
            ));
        }
        let req = self
            .bearer_req(
                reqwest::Method::PATCH,
                self.url(&format!("/notes/{}", percent_encode(note_id))),
                access_token,
            )?
            .json(&body);
        let text = self
            .authed_send(req)
            .await?
            .ok_or_else(|| ApiError::Parse("note update returned no body".into()))?;
        serde_json::from_str(&text).map_err(|e| ApiError::Parse(e.to_string()))
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn update_note(
        &self,
        _t: &str,
        _id: &str,
        _p: &NotePatch,
    ) -> Result<Note, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub async fn delete_note(&self, access_token: &str, note_id: &str) -> Result<(), ApiError> {
        if note_id.trim().is_empty() {
            return Err(ApiError::Validation("note id is empty".into()));
        }
        let req = self.bearer_req(
            reqwest::Method::DELETE,
            self.url(&format!("/notes/{}", percent_encode(note_id))),
            access_token,
        )?;
        match self.authed_send(req).await {
            Ok(_) => Ok(()),
            Err(ApiError::NotFound(_)) => Ok(()), // already gone = goal state
            Err(e) => Err(e),
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub async fn delete_note(&self, _t: &str, _id: &str) -> Result<(), ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }

    fn url(&self, path: &str) -> url::Url {
        #[cfg(not(target_arch = "wasm32"))]
        let base = self.base_url.as_str();
        #[cfg(target_arch = "wasm32")]
        let base = BASE_URL;
        url::Url::parse(&format!("{base}{path}")).expect("base_url + path is a valid URL")
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn get_raw(&self, url: url::Url) -> Result<Option<String>, ApiError> {
        let key = url.to_string();
        if let Ok(cache) = self.cache.lock() {
            if let Some(e) = cache.get(&key) {
                if e.expires > Instant::now() {
                    return Ok(Some(e.body.clone()));
                }
            }
        }
        let resp = self
            .http
            .get(url)
            .header("X-YVP-App-Key", &self.app_key)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        match status {
            204 => return Ok(None),
            429 => {
                let retry_after = resp
                    .headers()
                    .get(reqwest::header::RETRY_AFTER)
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.trim().parse::<u64>().ok());
                let _ = resp.text().await;
                return Err(ApiError::RateLimited { retry_after });
            }
            200..=299 => {}
            _ => {
                let body = resp.text().await.unwrap_or_default();
                return Err(error_from_response(status, &body, None));
            }
        }
        let ttl = {
            let cc = resp
                .headers()
                .get(reqwest::header::CACHE_CONTROL)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.to_owned());
            let age = resp
                .headers()
                .get(reqwest::header::AGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.trim().parse::<u64>().ok());
            cache_ttl(cc.as_deref(), age)
        };
        let body = resp
            .text()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        if let Some(ttl) = ttl {
            if let Ok(mut cache) = self.cache.lock() {
                cache.insert(
                    key,
                    CachedEntry { body: body.clone(), expires: Instant::now() + ttl },
                );
            }
        }
        Ok(Some(body))
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn get_json<T: serde::de::DeserializeOwned>(
        &self,
        url: url::Url,
    ) -> Result<Option<T>, ApiError> {
        match self.get_raw(url).await? {
            None => Ok(None),
            Some(body) => serde_json::from_str(&body)
                .map(Some)
                .map_err(|e| ApiError::Parse(e.to_string())),
        }
    }

    #[cfg(target_arch = "wasm32")]
    async fn get_json<T>(&self, _url: url::Url) -> Result<Option<T>, ApiError> {
        Err(ApiError::UnsupportedPlatform)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_ttl_rules() {
        assert_eq!(
            cache_ttl(Some("public, max-age=86400"), None),
            Some(Duration::from_secs(86400))
        );
        assert_eq!(
            cache_ttl(Some("public, max-age=100"), Some(40)),
            Some(Duration::from_secs(60))
        );
        assert_eq!(cache_ttl(Some("public, max-age=10"), Some(99)), Some(Duration::ZERO));
        assert_eq!(cache_ttl(Some("no-store"), None), None);
        assert_eq!(cache_ttl(Some("no-cache, max-age=100"), None), None);
        assert_eq!(cache_ttl(Some("public"), None), None);
        assert_eq!(cache_ttl(None, None), None);
        // private is fine for our in-memory per-user cache.
        assert_eq!(
            cache_ttl(Some("private, max-age=30"), None),
            Some(Duration::from_secs(30))
        );
    }

    #[test]
    fn error_shapes() {
        let fault = r#"{"fault":{"faultstring":"Invalid ApiKey","detail":{"errorcode":"oauth.v2.InvalidApiKey"}}}"#;
        assert_eq!(
            error_from_response(401, fault, None),
            ApiError::Unauthorized("Invalid ApiKey".into())
        );
        assert_eq!(
            error_from_response(403, r#"{"message":"Forbidden"}"#, None),
            ApiError::Forbidden("Forbidden".into())
        );
        assert_eq!(
            error_from_response(404, r#"{"message":"Not Found"}"#, None),
            ApiError::NotFound("Not Found".into())
        );
        assert_eq!(
            error_from_response(404, r#"{"error":"not_found","error_description":"nope"}"#, None),
            ApiError::NotFound("nope".into())
        );
        assert_eq!(
            error_from_response(429, "Rate limit exceeded.", Some(7)),
            ApiError::RateLimited { retry_after: Some(7) }
        );
        assert_eq!(
            error_from_response(422, r#"{"message":"Request validation failed"}"#, None),
            ApiError::Validation("Request validation failed".into())
        );
        assert!(matches!(error_from_response(503, "x", None), ApiError::Server(503, _)));
    }

    #[test]
    fn attribution_fallbacks() {
        assert_eq!(clean_attribution(Some("\"Quoted text.\"")), Some("Quoted text.".into()));
        assert_eq!(clean_attribution(Some("  padded  ")), Some("padded".into()));
        assert_eq!(clean_attribution(Some("")), None);
        assert_eq!(clean_attribution(Some("\"  \"")), None);
        assert_eq!(clean_attribution(None), None);

        let m = BibleMeta {
            id: 3034,
            abbreviation: "BSB".into(),
            title: "Berean Standard Bible".into(),
            localized_abbreviation: None,
            localized_title: None,
            language_tag: Some("en".into()),
            copyright: Some("\"Public domain.\"".into()),
            promotional_content: Some("promo".into()),
            publisher_name: None,
            books: vec!["GEN".into()],
        };
        assert_eq!(m.attribution(), Some("Public domain.".into()));
        let m2 = BibleMeta { copyright: None, ..m.clone() };
        assert_eq!(m2.attribution(), Some("promo".into()));
    }

    #[test]
    fn fonts_url_encodes_key() {
        assert_eq!(
            fonts_stylesheet_url("ab+c/d="),
            "https://api.youversion.com/v1/fonts/1/stylesheet?app_key=ab%2Bc%2Fd%3D"
        );
        assert_eq!(
            fonts_stylesheet_url("plain-key_1.0"),
            "https://api.youversion.com/v1/fonts/1/stylesheet?app_key=plain-key_1.0"
        );
    }

    #[test]
    fn wrap_html_container() {
        assert_eq!(
            wrap_passage_html("<p>hi</p>"),
            "<div data-yv-sdk=\"\" data-slot=\"yv-bible-renderer\"><p>hi</p></div>"
        );
    }

    #[tokio::test]
    async fn validation_happens_before_network() {
        let c = BibleClient::with_base_url("test-key", "http://127.0.0.1:9/v1");
        assert!(matches!(
            c.get_passage(3034, "../etc", PassageFormat::Text).await,
            Err(ApiError::Validation(_))
        ));
        assert!(matches!(
            c.search_verses("", 3034, None).await,
            Err(ApiError::Validation(_))
        ));
        assert!(matches!(
            c.list_bibles("en;drop").await,
            Err(ApiError::Validation(_))
        ));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod mock_tests {
    //! Tiny canned HTTP server: verifies request shape, Cache-Control
    //! reuse (2nd identical GET never hits the wire within max-age),
    //! and status mapping against the real client.
    use super::*;
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn start_server() -> (String, Arc<AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let hits2 = hits.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = [0u8; 8192];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                hits2.fetch_add(1, Ordering::SeqCst);
                let (code, reason, body) = if req.contains("/bibles/9999") {
                    (404, "Not Found", r#"{"message":"Not Found"}"#.to_string())
                } else if req.contains("/bibles/401") {
                    (
                        401,
                        "Unauthorized",
                        r#"{"fault":{"faultstring":"Invalid ApiKey"}}"#.to_string(),
                    )
                } else if req.contains("/passages/JHN.3.16") {
                    (
                        200,
                        "OK",
                        r#"{"id":"JHN.3.16","content":"For God so loved...","reference":"John 3:16"}"#
                            .to_string(),
                    )
                } else if req.contains("/search-verses") {
                    (
                        200,
                        "OK",
                        r#"{"verses":[{"reference":"JHN.3.16"}],"next_page_token":null}"#.to_string(),
                    )
                } else if req.contains("/bibles/3034") {
                    (
                        200,
                        "OK",
                        r#"{"id":3034,"abbreviation":"BSB","title":"Berean Standard Bible","language_tag":"en","copyright":"\"Public domain.\"","books":["GEN"]}"#
                            .to_string(),
                    )
                } else {
                    // GET /bibles?... collection
                    (
                        200,
                        "OK",
                        r#"{"data":[{"id":3034,"abbreviation":"BSB","title":"Berean Standard Bible","books":["GEN"]}],"next_page_token":null,"total_size":1}"#
                            .to_string(),
                    )
                };
                let resp = format!(
                    "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nCache-Control: public, max-age=60\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = s.write_all(resp.as_bytes());
            }
        });
        (format!("http://{addr}/v1"), hits)
    }

    #[tokio::test]
    async fn mock_round_trip_and_cache() {
        let (base, hits) = start_server();
        let c = BibleClient::with_base_url("test-key", base);

        let list = c.list_bibles("en").await.unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, 3034);
        let hits_after_first = hits.load(Ordering::SeqCst);
        assert_eq!(hits_after_first, 1);

        // Within max-age: served from in-memory cache, no second request.
        let list2 = c.list_bibles("en").await.unwrap();
        assert_eq!(list2.len(), 1);
        assert_eq!(hits.load(Ordering::SeqCst), hits_after_first);

        let meta = c.get_bible(3034).await.unwrap();
        assert_eq!(meta.attribution(), Some("Public domain.".into()));

        let p = c
            .get_passage(3034, "JHN.3.16", PassageFormat::Html)
            .await
            .unwrap();
        assert_eq!(p.reference, "John 3:16");
        assert!(wrap_passage_html(&p.content).contains("data-yv-sdk"));

        let page = c.search_verses("love", 3034, None).await.unwrap();
        assert_eq!(page.verses[0].reference, "JHN.3.16");

        assert!(matches!(c.get_bible(9999).await, Err(ApiError::NotFound(_))));
        assert!(matches!(
            c.get_bible(401).await,
            Err(ApiError::Unauthorized(_))
        ));
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod user_data_mock_tests {
    //! Canned server for the sign-in/user-data surface: token exchange and
    //! refresh, JWKS, highlights CRUD, notes pagination + CRUD. Records the
    //! last Authorization/App-Key headers so tests can prove both are sent.
    use super::*;
    use std::io::{Read, Write};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Seen {
        auth: Vec<String>,
        app_key: Vec<String>,
        token_bodies: Vec<String>,
    }

    fn start_server() -> (String, Arc<Mutex<Seen>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Seen::default()));
        let seen2 = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut s) = stream else { break };
                let mut buf = vec![0u8; 16384];
                let n = s.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                {
                    let mut g = seen2.lock().unwrap();
                    for line in req.lines() {
                        let lower = line.to_ascii_lowercase();
                        if let Some(v) = lower.strip_prefix("authorization:") {
                            g.auth.push(v.trim().to_owned());
                        }
                        if let Some(v) = lower.strip_prefix("x-yvp-app-key:") {
                            g.app_key.push(v.trim().to_owned());
                        }
                    }
                }
                let note1 = r#"{"id":"401","title":"One","content":"first","color":"44aa44","passage":{"bible_id":3034,"passage_id":"JHN.3.16"},"language_tag":"en","tags":["faith"],"status":"private","created_dt":"2026-10-23T17:00:00Z","updated_dt":null}"#;
                let note2 = r#"{"id":"402","title":null,"content":"second","color":null,"passage":null,"language_tag":null,"tags":[],"status":"private","created_dt":"2026-10-23T18:00:00Z","updated_dt":"2026-10-23T18:05:00Z"}"#;
                let (code, reason, body): (u16, &str, String) =
                    if req.starts_with("POST /auth/token") {
                        seen2.lock().unwrap().token_bodies.push(req.clone());
                        if req.contains("grant_type=refresh_token") {
                            (200, "OK", r#"{"access_token":"a2","token_type":"Bearer","expires_in":3599,"refresh_token":"r2","scope":"openid profile"}"#.to_string())
                        } else {
                            (200, "OK", r#"{"access_token":"a1","token_type":"Bearer","expires_in":"3599","refresh_token":"r1","scope":"openid profile email read_notes write_notes"}"#.to_string())
                        }
                    } else if req.contains("/.well-known/jwks.json") {
                        (200, "OK", r#"{"keys":[]}"#.to_string())
                    } else if req.starts_with("GET /v1/highlights") && req.contains("passage_id=GEN.1") {
                        (204, "No Content", String::new())
                    } else if req.starts_with("GET /v1/highlights") {
                        (200, "OK", r#"{"data":[{"bible_id":3034,"passage_id":"MAT.1.1","color":"44aa44"}]}"#.to_string())
                    } else if req.starts_with("POST /v1/highlights") {
                        (201, "Created", r#"{"bible_id":3034,"passage_id":"MAT.1.1","color":"ffcc00"}"#.to_string())
                    } else if req.starts_with("DELETE /v1/highlights/") {
                        (204, "No Content", String::new())
                    } else if req.starts_with("GET /v1/notes") && req.contains("page_token=tok2") {
                        (200, "OK", format!(r#"{{"data":[{note2}],"next_page_token":null}}"#))
                    } else if req.starts_with("GET /v1/notes") {
                        (200, "OK", format!(r#"{{"data":[{note1}],"next_page_token":"tok2"}}"#))
                    } else if req.starts_with("POST /v1/notes") {
                        (201, "Created", r#"{"id":"777","title":null,"content":"new note","color":null,"passage":{"bible_id":3034,"passage_id":"JHN.3.16"},"language_tag":null,"tags":[],"status":"private","created_dt":"2026-10-23T17:00:00Z","updated_dt":null}"#.to_string())
                    } else if req.starts_with("PATCH /v1/notes/777") {
                        (200, "OK", r#"{"id":"777","title":null,"content":"edited","color":null,"passage":null,"language_tag":null,"tags":[],"status":"private","created_dt":"2026-10-23T17:00:00Z","updated_dt":"2026-10-23T17:05:00Z"}"#.to_string())
                    } else if req.starts_with("DELETE /v1/notes/") {
                        (204, "No Content", String::new())
                    } else {
                        (404, "Not Found", r#"{"error":"not_found","error_description":"nope"}"#.to_string())
                    };
                let resp = format!(
                    "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = s.write_all(resp.as_bytes());
            }
        });
        (format!("http://{addr}/v1"), seen)
    }

    #[tokio::test]
    async fn token_exchange_and_refresh_shapes() {
        let (base, seen) = start_server();
        let c = BibleClient::with_base_url("test-key", base);
        let tokens = c
            .exchange_code("CODE123", "verifier-x", "http://localhost:8765/callback")
            .await
            .unwrap();
        assert_eq!(tokens.access_token, "a1");
        assert_eq!(tokens.expires_in, 3599); // string form tolerated
        assert_eq!(tokens.refresh_token.as_deref(), Some("r1"));
        let bodies = seen.lock().unwrap().token_bodies.clone();
        assert!(bodies[0].contains("grant_type=authorization_code"), "{}", bodies[0]);
        assert!(bodies[0].contains("code=CODE123"));
        assert!(bodies[0].contains("code_verifier=verifier-x"));
        assert!(bodies[0].contains("client_id=test-key"));

        let rotated = c.refresh_tokens("r1").await.unwrap();
        assert_eq!(rotated.access_token, "a2");
        assert_eq!(rotated.refresh_token.as_deref(), Some("r2"));
        let bodies = seen.lock().unwrap().token_bodies.clone();
        assert!(bodies[1].contains("grant_type=refresh_token"));
        assert!(bodies[1].contains("refresh_token=r1"));
    }

    #[tokio::test]
    async fn highlights_and_notes_round_trip() {
        let (base, seen) = start_server();
        let c = BibleClient::with_base_url("test-key", base);

        let hs = c.list_highlights("tok", 3034, "MAT.1").await.unwrap();
        assert_eq!(hs.len(), 1);
        assert_eq!(hs[0].color, "44aa44");
        assert!(c.list_highlights("tok", 3034, "GEN.1").await.unwrap().is_empty());

        let created = c.upsert_highlight("tok", 3034, "MAT.1.1", "FFCC00").await.unwrap();
        assert_eq!(created.color, "ffcc00");
        c.delete_highlight("tok", 3034, "MAT.1.1").await.unwrap();

        let all = c.list_all_notes("tok", Some("JHN.3"), Some(3034)).await.unwrap();
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].id, "402");

        let create = NoteCreate {
            request_id: "2f8c5d2e-6f6c-4b4f-9b36-8c1b5a17d3f9".into(),
            content: "new note".into(),
            status: "private".into(),
            title: None,
            color: None,
            passage: Some(NotePassage { bible_id: 3034, passage_id: "JHN.3.16".into() }),
            language_tag: None,
            tags: vec![],
        };
        let note = c.create_note("tok", &create).await.unwrap();
        assert_eq!(note.id, "777");

        let patch = NotePatch { content: Some("edited".into()), ..Default::default() };
        let updated = c.update_note("tok", "777", &patch).await.unwrap();
        assert_eq!(updated.content, "edited");
        c.delete_note("tok", "777").await.unwrap();

        let g = seen.lock().unwrap();
        assert!(g.auth.iter().all(|h| h.eq_ignore_ascii_case("Bearer tok")), "{:?}", g.auth);
        assert!(g.app_key.iter().all(|h| h == "test-key"), "{:?}", g.app_key);
        assert!(!g.auth.is_empty());
    }

    #[tokio::test]
    async fn user_data_validation_before_network() {
        let c = BibleClient::with_base_url("test-key", "http://127.0.0.1:9/v1");
        assert!(matches!(c.list_highlights("", 3034, "MAT.1").await, Err(ApiError::Validation(_))));
        assert!(matches!(c.list_highlights("tok", 0, "MAT.1").await, Err(ApiError::Validation(_))));
        assert!(matches!(c.upsert_highlight("tok", 3034, "MAT.1.1", "red").await, Err(ApiError::Validation(_))));
        assert!(matches!(c.upsert_highlight("tok", 3034, "../x", "aabbcc").await, Err(ApiError::Validation(_))));
        let bad = NoteCreate {
            request_id: "".into(),
            content: "x".into(),
            status: "private".into(),
            title: None, color: None, passage: None, language_tag: None, tags: vec![],
        };
        assert!(matches!(c.create_note("tok", &bad).await, Err(ApiError::Validation(_))));
    }
}
