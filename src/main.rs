mod book_picker;
mod icons;
mod screens;
mod search_panel;
mod shell;

use dioxus::prelude::*;
use screens::{home::Home, reader::Reader, search::SearchResults};

const HOME_CSS: Asset = asset!("/assets/css/site.css");
const READER_PAGE_CSS: Asset = asset!("/assets/css/reader-page.css");
const READER_MODULE_CSS: Asset = asset!("/assets/css/reader-module.css");
const FONTS_CSS: Asset = asset!("/assets/css/fonts-local.css");
const APP_UI_CSS: Asset = asset!("/assets/css/app-ui.css");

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
    let mut dark = use_signal(|| option_env!("BIBLE_DARK").is_some());
    // The pixel harness compares against the captured NIV chapter; real users
    // always get the bundled WEB text unless this is explicitly requested.
    let mut fixture = use_signal(|| option_env!("BIBLE_FIXTURE").is_some());

    // YouVersion Platform (Bible.com API) selection. `None` is the bundled
    // offline WEB translation (the default, and what the fixture harness
    // always uses). `Some(id)` is a numeric Platform bible id discovered via
    // `bible_api::BibleClient::list_bibles` — never hardcoded, because each
    // App Key is only licensed for a subset of versions.
    let yv_version = use_signal(|| None::<u32>);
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
    let mut companion_open = use_signal(|| false);
    let mut focus_mode = use_signal(|| false);
    let mut shortcuts_open = use_signal(|| false);
    let reader_settings_open = use_signal(|| false);
    let version_query = use_signal(|| String::new());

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

    // Every stylesheet is linked once, up front. Switching screens must never
    // add/remove a <link> or the webview renders the new screen unstyled while
    // it fetches and parses the replacement sheet.
    rsx! {
        document::Stylesheet { href: FONTS_CSS }
        document::Stylesheet { href: HOME_CSS }
        document::Stylesheet { href: READER_PAGE_CSS }
        document::Stylesheet { href: READER_MODULE_CSS }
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
                    match *screen.read() {
                        Screen::Home => rsx! { Home { screen } },
                        Screen::Reader => rsx! {
                            Reader { screen, fixture, yv_version, yv_label, book, number, books_open, reader_settings_open }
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
