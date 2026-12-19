mod account;
mod book_picker;
mod companion;
mod icons;
mod icons_home;
mod screens;
mod search_panel;
mod shell;

use dioxus::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use screens::{home::Home, reader::Reader, search::SearchResults};

// The vendored Tailwind sheets must not be re-minified: the built-in
// lightningcss pass rewrites `@media (min-width: 640px)` to the range syntax
// `@media (width>=640px)`, which WebKitGTK 4.1 does not understand (every
// responsive `md:`/`lg:` utility would silently stop applying).
const HOME_CSS: Asset = asset!("/assets/css/site.css", AssetOptions::css().with_minify(false));
const READER_PAGE_CSS: Asset = asset!("/assets/css/reader-page.css", AssetOptions::css().with_minify(false));
const READER_MODULE_CSS: Asset = asset!("/assets/css/reader-module.css", AssetOptions::css().with_minify(false));
const FONTS_CSS: Asset = asset!("/assets/css/fonts-local.css", AssetOptions::css().with_minify(false));
const APP_UI_CSS: Asset = asset!("/assets/css/app-ui.css", AssetOptions::css().with_minify(false));

/// Top-level screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Home,
    Reader,
    SearchResults,
}

/// Backstop for every `href="#"` control: a stray navigation must never
/// replace the desktop webview's document. Individual handlers also call
/// `prevent_default()`.
const ANCHOR_GUARD: &str = r##"
document.addEventListener('click', function (e) {
  var a = e.target && e.target.closest ? e.target.closest('a[href="#"]') : null;
  if (a) e.preventDefault();
}, true);
"##;

/// Escape closes whichever overlay is open, even when focus is on <body>.
const ESCAPE_LISTENER: &str = r##"
document.addEventListener('keydown', function (e) {
  if (e.key === 'Escape') dioxus.send(['escape']);
});
"##;

/// Reader shortcuts observed in the live site's Keyboard shortcuts dialog.
/// Keys typed into inputs are left alone so search keeps working normally.
const SHORTCUT_LISTENER: &str = r##"
document.addEventListener('keydown', function (e) {
  var t = e.target && e.target.tagName;
  if (t === 'INPUT' || t === 'TEXTAREA' || (e.target && e.target.isContentEditable)) return;
  var k = e.key;
  var known = k === '/' || k === '?' || k === 'b' || k === 'c' || k === 'f' ||
              k === ' ' || k === 'ArrowLeft' || k === 'ArrowRight';
  if (!known || e.metaKey || e.ctrlKey || e.altKey) return;
  e.preventDefault();
  dioxus.send(['key', k]);
});
"##;

fn main() {
    #[cfg(all(feature = "desktop", not(target_arch = "wasm32")))]
    {
        use dioxus::desktop::{Config, LogicalSize, WindowBuilder};
        dioxus::LaunchBuilder::desktop()
            .with_cfg(Config::new().with_window(
                WindowBuilder::new()
                    .with_title("Bible")
                    .with_inner_size(LogicalSize::new(1440.0, 900.0))
                    .with_decorations(false),
            ))
            .launch(App);
    }
    #[cfg(any(not(feature = "desktop"), target_arch = "wasm32"))]
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    // Build-time hooks for deterministic screenshot harnesses:
    //   BIBLE_SCREEN=reader BIBLE_DARK=1 dx build --platform web
    let mut screen = use_signal(|| match option_env!("BIBLE_SCREEN") {
        Some("reader") => Screen::Reader,
        _ => Screen::Home,
    });
    let mut dark = use_signal(initial_dark);
    // Harness-forced themes (BIBLE_DARK build or ?dark=1) apply to the
    // session only and must never overwrite the saved appearance.
    let mut theme_harness = use_signal(|| option_env!("BIBLE_DARK").is_some());
    // The pixel harness compares against the captured NIV chapter; real users
    // always get the bundled WEB text unless this is explicitly requested.
    let mut fixture = use_signal(|| option_env!("BIBLE_FIXTURE").is_some());

    // YouVersion Platform (Bible.com API) selection. `None` is the bundled
    // offline WEB translation (the default, and what the fixture harness
    // always uses). `Some(id)` is a numeric Platform bible id discovered via
    // `bible_api::BibleClient::list_bibles` — never hardcoded, because each
    // App Key is only licensed for a subset of versions.
    let mut yv_version = use_signal(|| None::<u32>);
    let yv_label = use_signal(|| "WEB".to_string());
    let yv_key_ready = use_signal(|| bible_api::has_app_key());

    // Navigation state lives here so the picker, search suggestions and
    // results page can all set it without a cross-screen effect hop.
    let mut book = use_signal(|| "GEN".to_owned());
    let mut number = use_signal(|| 1u16);
    let mut books_open = use_signal(|| false);
    let mut search = use_signal(|| None::<String>);
    let mut results_query = use_signal(|| String::new());
    let rail_collapsed = use_signal(|| false);
    let mut account_open = use_signal(|| false);
    // Shared with TopBar so Escape and click-outside can start the exit
    // animation in the same update that closes the menu.
    let mut account_closing = use_signal(|| false);

    // Reader top-bar state. `*_closing` mirrors `account_closing`: it keeps the
    // panel mounted for one exit animation before the signal unmounts it.
    let mut version_open = use_signal(|| false);
    let mut version_closing = use_signal(|| false);
    let mut more_open = use_signal(|| false);
    let mut more_closing = use_signal(|| false);
    let mut audio_open = use_signal(|| false);
    let mut companion_open = use_signal(|| true);
    let mut focus_mode = use_signal(|| false);
    let mut shortcuts_open = use_signal(|| false);
    let reader_settings_open = use_signal(|| false);
    let version_query = use_signal(|| String::new());

    // YouVersion account sign-in + sync state (see `account` module).
    // Fixture frames never restore a session or touch the network.
    let account_state = use_signal(|| {
        account::AccountState::signed_out(bible_api::has_app_key())
    });
    let mut position_restored = use_signal(|| false);

    let chapter_scope = move |book: &Signal<String>,
                              number: &Signal<u16>,
                              yv_version: &Signal<Option<u32>>|
     -> Option<(u32, String)> {
        (*yv_version.read()).map(|id| (id, format!("{}.{}", book.read(), number.read())))
    };

    // Restore reading position + any saved sign-in session once at startup.
    // Position persistence below waits for `position_restored` so the
    // mount-time defaults cannot overwrite the saved position first.
    use_future(move || async move {
        if *fixture.read() {
            position_restored.set(true);
            return;
        }
        if let Some(store) = account::user_store() {
            if let Some((saved_book, saved_chapter, saved_bible)) = store.position() {
                book.set(saved_book);
                number.set(saved_chapter);
                if let Some(id) = saved_bible {
                    if bible_api::has_app_key() {
                        yv_version.set(Some(id));
                    }
                }
            }
        }
        position_restored.set(true);
        let scope = chapter_scope(&book, &number, &yv_version);
        account::restore(account_state, scope);
    });

    use_effect(move || {
        if *fixture.read() || !*position_restored.read() {
            return;
        }
        let b = book.read().clone();
        let n = *number.read();
        let v = *yv_version.read();
        if let Some(store) = account::user_store() {
            store.set_position(&b, n, v);
        }
    });

    let on_sign_in = move |_| {
        let scope = chapter_scope(&book, &number, &yv_version);
        account::sign_in(account_state, scope);
    };
    let on_sign_out = move |_| account::sign_out(account_state);
    let on_sync = move |_| {
        let scope = chapter_scope(&book, &number, &yv_version);
        account::sync_now(account_state, scope);
    };
    let on_highlight_changed =
        move |(bid, passage, color): (u32, String, Option<String>)| {
            account::push_highlight(account_state, bid, passage, color);
        };
    let on_note_saved = move |local_id: String| {
        account::push_note(account_state, local_id);
    };

    // Global listeners are installed once, for the lifetime of the document.
    let escape_eval = use_hook(|| {
        let _ = document::eval(ANCHOR_GUARD);
        document::eval(ESCAPE_LISTENER)
    });
    let key_eval = use_hook(|| document::eval(SHORTCUT_LISTENER));
    use_future(move || async move {
        let mut receiver = escape_eval;
        while let Ok(parts) = receiver.recv::<Vec<String>>().await {
            if parts.first().map(String::as_str) == Some("escape") {
                search.set(None);
                books_open.set(false);
                shortcuts_open.set(false);
                if *focus_mode.read() {
                    focus_mode.set(false);
                } else {
                    if *version_open.read() {
                        version_closing.set(true);
                        version_open.set(false);
                    }
                    if *more_open.read() {
                        more_closing.set(true);
                        more_open.set(false);
                    }
                    if *account_open.read() {
                        account_closing.set(true);
                        account_open.set(false);
                    }
                }
            }
        }
    });
    use_future(move || async move {
        let mut receiver = key_eval;
        while let Ok(parts) = receiver.recv::<Vec<String>>().await {
            let key = match parts.get(1).map(String::as_str) {
                Some(k) => k.to_owned(),
                None => continue,
            };
            if *screen.read() != Screen::Reader {
                if key == "/" {
                    search.set(Some(String::new()));
                } else if key == "?" {
                    shortcuts_open.set(true);
                }
                continue;
            }
            match key.as_str() {
                "/" => search.set(Some(String::new())),
                "?" => shortcuts_open.set(true),
                "b" => books_open.set(true),
                "c" => {
                    let next = !*companion_open.read();
                    companion_open.set(next);
                }
                "f" => {
                    let next = !*focus_mode.read();
                    focus_mode.set(next);
                }
                " " => {
                    let next = !*audio_open.read();
                    audio_open.set(next);
                }
                "ArrowLeft" | "ArrowRight" => {
                    let b = book.read().clone();
                    let n = *number.read();
                    let (prev, next) = bible_store::adjacent(&b, n);
                    if let Some((nb, nn)) = if key == "ArrowLeft" { prev } else { next } {
                        book.set(nb);
                        number.set(nn);
                    }
                }
                _ => {}
            }
        }
    });

    // Screenshot harness hooks. No query params in normal use, so this is a
    // no-op for shipped builds.
    use_effect(move || {
        spawn(async move {
            let query: String = document::eval("return window.location.search;")
                .join::<String>()
                .await
                .unwrap_or_default();
            if query.contains("dark=1") {
                theme_harness.set(true);
                dark.set(true);
            }
            if query.contains("screen=reader") {
                screen.set(Screen::Reader);
            }
            if query.contains("fixture=1") {
                fixture.set(true);
            }
            if query.contains("picker=1") {
                books_open.set(true);
            }
            if let Some(value) = query_param(&query, "search") {
                search.set(Some(value));
            }
            if let Some(value) = query_param(&query, "results") {
                results_query.set(value);
                screen.set(Screen::SearchResults);
            }
            if query.contains("version=1") { version_open.set(true); }
            if query.contains("more=1") { more_open.set(true); }
            if query.contains("audio=1") { audio_open.set(true); }
            if query.contains("companion=1") { companion_open.set(true); }
            if query.contains("focus=1") { focus_mode.set(true); }
            if query.contains("shortcuts=1") { shortcuts_open.set(true); }
        });
    });

    // The reference captures set `.dark` and `data-mode` on <html>; mirror
    // that here so root-level token overrides match exactly.
    use_effect(move || {
        let is_dark = *dark.read();
        let value = if is_dark { "dark" } else { "light" };
        document::eval(&format!(
            "document.documentElement.classList.toggle('dark', {is_dark}); \
             document.documentElement.dataset.mode = '{value}';"
        ));
    });

    // Persist the appearance choice so it survives restarts. Harness-forced
    // themes stay session-only (see `theme_harness` above).
    use_effect(move || {
        let is_dark = *dark.read();
        if !*theme_harness.read() {
            persist_dark(is_dark);
        }
    });

    // The rail's collapsed layout is driven by `html[data-rail-collapsed]` in
    // the vendored stylesheet (it flips --rail-w from 220px to 64px). The shell
    // grid already transitions grid-template-columns over 200ms.
    use_effect(move || {
        let collapsed = *rail_collapsed.read();
        document::eval(&format!(
            "document.documentElement.toggleAttribute('data-rail-collapsed', {collapsed});"
        ));
    });

    // The vendored stylesheet activates `reader-focus-mode:*` and the
    // companion-width variables through `:root:has([data-…])`, so the flags go
    // on a descendant of <html> rather than on <html> itself.
    use_effect(move || {
        let focus = *focus_mode.read();
        let companion = *companion_open.read();
        document::eval(&format!(
            "var r=document.querySelector('.yv-root'); if(r){{ \
             r.toggleAttribute('data-reader-focus-mode', {focus}); \
             r.toggleAttribute('data-companion-panel', {companion}); \
             }}"
        ));
    });

    // The live site ships a separate Tailwind bundle per route. Both bundles
    // define the same base utilities (`.flex`, `.hidden`, …) with different
    // subsets of responsive variants; linking them together lets the later
    // sheet's base rule override the earlier sheet's `md:`/`lg:` variant.
    // Home keeps its own sheet; the reader adds its route + module sheets.
    // Both are preloaded so switching screens never flashes unstyled content.
    rsx! {
        document::Stylesheet { href: FONTS_CSS }
        document::Stylesheet { href: HOME_CSS }
        if *screen.read() == Screen::Reader {
            document::Stylesheet { href: READER_PAGE_CSS }
            document::Stylesheet { href: READER_MODULE_CSS }
        }
        document::Stylesheet { href: APP_UI_CSS }
        div {
            class: if *dark.read() { "dark" } else { "" },
            "data-mode": if *dark.read() { "dark" } else { "light" },
            div { class: "yv-root bg-canvas text-primary min-h-screen",
                shell::Shell {
                    screen,
                    dark,
                    fixture,
                    yv_version,
                    yv_label,
                    yv_key_ready,
                    book,
                    number,
                    books_open,
                    search,
                    results_query,
                    rail_collapsed,
                    account_open,
                    account_closing,
                    version_open,
                    version_closing,
                    version_query,
                    more_open,
                    more_closing,
                    audio_open,
                    companion_open,
                    focus_mode,
                    shortcuts_open,
                    reader_settings_open,
                    account: account_state,
                    on_sign_in,
                    on_sign_out,
                    on_sync,
                    match *screen.read() {
                        Screen::Home => rsx! { Home { screen } },
                        Screen::Reader => rsx! {
                            Reader { screen, fixture, yv_version, yv_label, book, number, books_open, reader_settings_open, companion_open, account: account_state, on_highlight_changed, on_note_saved }
                        },
                        Screen::SearchResults => rsx! {
                            SearchResults { results_query, screen, book, number, fixture, yv_version, yv_label }
                        },
                    }
                }
            }
            book_picker::BookPicker { open: books_open, book, number, screen }
        }
    }
}

/// Tiny query-string reader for the harness hook (no external dependency).
fn query_param(query: &str, key: &str) -> Option<String> {
    let query = query.trim_start_matches('?');
    for pair in query.split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some(key) {
            return it.next().map(|v| v.replace('+', " ").to_owned());
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Appearance persistence
//
// The chosen theme ("dark"/"light") is stored in the user config dir
// (`$XDG_CONFIG_HOME/bible-app/appearance`, else
// `~/.config/bible-app/appearance`) — the same resolution the YouVersion
// App Key lookup uses in `bible-api`. Desktop only: the web build is the
// screenshot harness, so persistence there is a no-op. Synchronous file
// access keeps the first frame in the saved theme (no flash of light).
// ---------------------------------------------------------------------------

/// Startup theme: harness build flag wins, then the saved value, then light.
fn resolve_initial_dark(build_time_dark: bool, saved: Option<bool>) -> bool {
    if build_time_dark {
        return true;
    }
    saved.unwrap_or(false)
}

fn initial_dark() -> bool {
    let build_time_dark = option_env!("BIBLE_DARK").is_some();
    #[cfg(target_arch = "wasm32")]
    let saved = None;
    #[cfg(not(target_arch = "wasm32"))]
    let saved = load_saved_dark();
    resolve_initial_dark(build_time_dark, saved)
}

/// Best-effort save; failures (unwritable config dir, no HOME) are ignored.
fn persist_dark(is_dark: bool) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(path) = appearance_file() {
            let _ = save_dark_to(&path, is_dark);
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = is_dark;
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn appearance_file() -> Option<PathBuf> {
    appearance_file_in(
        std::env::var("XDG_CONFIG_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn appearance_file_in(xdg_config_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    if let Some(xdg) = xdg_config_home.filter(|v| !v.trim().is_empty()) {
        return Some(PathBuf::from(xdg).join("bible-app").join("appearance"));
    }
    let home = home.filter(|v| !v.trim().is_empty())?;
    Some(
        PathBuf::from(home)
            .join(".config")
            .join("bible-app")
            .join("appearance"),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn parse_saved_dark(text: &str) -> Option<bool> {
    match text.trim() {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn load_saved_dark() -> Option<bool> {
    load_dark_from(&appearance_file()?)
}

#[cfg(not(target_arch = "wasm32"))]
fn load_dark_from(path: &std::path::Path) -> Option<bool> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| parse_saved_dark(&text))
}

#[cfg(not(target_arch = "wasm32"))]
fn save_dark_to(path: &std::path::Path, is_dark: bool) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    // Write-then-rename so a crash mid-write never truncates the old value.
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, if is_dark { "dark\n" } else { "light\n" })?;
    std::fs::rename(&tmp, path)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn parse_saved_dark_values() {
        assert_eq!(parse_saved_dark("dark\n"), Some(true));
        assert_eq!(parse_saved_dark(" light "), Some(false));
        assert_eq!(parse_saved_dark(""), None);
        assert_eq!(parse_saved_dark("system"), None);
        assert_eq!(parse_saved_dark("garbage"), None);
    }

    #[test]
    fn initial_dark_precedence() {
        // Harness build flag beats everything; saved value next; light last.
        assert_eq!(resolve_initial_dark(true, Some(false)), true);
        assert_eq!(resolve_initial_dark(true, None), true);
        assert_eq!(resolve_initial_dark(false, Some(true)), true);
        assert_eq!(resolve_initial_dark(false, Some(false)), false);
        assert_eq!(resolve_initial_dark(false, None), false);
    }

    #[test]
    fn appearance_file_resolution() {
        assert_eq!(
            appearance_file_in(Some("/xdg"), Some("/home/u")),
            Some(PathBuf::from("/xdg/bible-app/appearance"))
        );
        assert_eq!(
            appearance_file_in(Some("  "), Some("/home/u")),
            Some(PathBuf::from("/home/u/.config/bible-app/appearance"))
        );
        assert_eq!(
            appearance_file_in(None, Some("/home/u")),
            Some(PathBuf::from("/home/u/.config/bible-app/appearance"))
        );
        assert_eq!(appearance_file_in(None, None), None);
        assert_eq!(appearance_file_in(None, Some("")), None);
    }

    #[test]
    fn save_load_round_trip() {
        let dir = std::env::temp_dir().join(format!(
            "bible-app-appearance-test-{}",
            std::process::id()
        ));
        let path = dir.join("bible-app").join("appearance");

        assert_eq!(load_dark_from(&path), None);
        save_dark_to(&path, true).unwrap();
        assert_eq!(load_dark_from(&path), Some(true));
        save_dark_to(&path, false).unwrap();
        assert_eq!(load_dark_from(&path), Some(false));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
