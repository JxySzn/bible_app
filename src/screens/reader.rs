//! Chapter reader. The chapter body is pre-rendered from USFM at build time
//! into the exact `cat7xG_*` markup shape used by bible.com.
//!
//! The interactive chrome (verse sheet, reader settings, book picker) is
//! rendered only for real users. The pixel harness uses the fixture path,
//! which must stay byte-for-byte identical to the captured chapter screen.

use dioxus::prelude::*;

use crate::icons;
use crate::Screen;

const READER_STYLE: &str = "font-family:\"Source Serif 4\", Georgia, \"Times New Roman\", serif;font-size:20px";
const NAV_WRAP: &str = "pointer-events-none sticky bottom-[calc(var(--tabbar-h)+var(--audio-bar-h)+16px)] z-docked mx-auto flex w-full justify-between md:bottom-[calc(var(--tabbar-h)+var(--audio-bar-h)+80px)] full-screen:invisible max-w-[calc(100%-32px)] md:max-w-[min(776px,calc(100%-48px))]";
const NAV_BTN: &str = "relative inline-flex items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default size-12 bg-button-filled-on-canvas-fill text-primary hover:bg-button-filled-on-canvas-hovered-fill active:bg-button-filled-on-canvas-pressed-fill aria-disabled:bg-button-filled-on-canvas-disabled-fill aria-disabled:text-button-filled-on-canvas-disabled-text rounded-12";
const CHEVRON: &str = r##"<svg aria-hidden="true" fill="none" height="24" viewbox="0 0 24 24" width="24" xmlns="http://www.w3.org/2000/svg"><path clip-rule="evenodd" d="M9.65704 3.54297C9.26652 3.15244 8.63351 3.15244 8.24298 4.95703L15.286 12L8.24298 19.043C7.85246 19.4335 7.85246 20.0665 8.24298 20.457C8.63351 20.8476 9.65704 20.8476 9.65704 20.457L17.0535 13.0605C17.6393 12.4748 17.6393 11.5252 17.0535 10.9395L9.65704 3.54297Z" fill="currentColor" fill-rule="evenodd"></path></svg>"##;

// Interactive chrome. Class strings are copied from the live reader DOM
// captured via REA (see reference/interactions/*.html).
const TOOLBAR: &str = "flex w-full items-start gap-2";
const CHAPTER_BTN: &str = "flex min-w-0 rounded-[16px] no-underline border-small border-solid border-gray-15 bg-transparent text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40 min-h-8 items-center gap-1 py-1 ps-4 pe-3 text-12 font-bold";
const ICON_BTN: &str = "flex size-8 shrink-0 items-center justify-center rounded-[9999px] no-underline border-small border-solid border-gray-15 text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40";
const VERSION_BTN: &str = "flex h-8 items-center justify-center whitespace-nowrap rounded-[9999px] border-small border-solid border-gray-15 px-4 text-12 font-bold text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40";
const SHEET_WRAP: &str = "pointer-events-none fixed start-0 end-0 bottom-[var(--audio-bar-h)] z-sticky flex justify-center lg:start-[var(--rail-w)]";
const SHEET: &str = "pointer-events-auto flex w-full flex-col gap-2 rounded-t-32 bg-surface-elevated-primary pbe-6 shadow-light-2 md:w-[478px] dark:shadow-dark-2";
const ACTION_BTN: &str = "flex min-w-14 flex-1 flex-col items-center justify-center gap-1 overflow-hidden rounded-12 bg-button-filled-on-elevated-primary-fill px-3 py-2 text-13 leading-default font-medium text-primary hover:bg-button-filled-on-elevated-primary-hovered-fill active:bg-button-filled-on-elevated-primary-pressed-fill";
const HL_BTN: &str = "flex h-14 min-w-14 flex-1 items-center justify-center rounded-8 focus-visible:outline-2 focus-visible:outline-offset-[-4px] focus-visible:outline-contrast";
const POPOVER: &str = "z-popover flex w-[90vw] flex-col overflow-hidden rounded-24 bg-surface-elevated-primary shadow-light-4 md:w-[360px] dark:shadow-dark-4";
const SEG_BTN: &str = "flex h-12 flex-1 items-center justify-center rounded-4 font-medium";
const SWITCH_ROW: &str = "cursor-pointer select-none flex w-full flex-row items-center gap-4 rounded-4 bg-surface-elevated-secondary py-3 px-4";
const HIGHLIGHTS: [(&str, &str); 5] = [
    ("fffe00", "rgb(255, 254, 0)"),
    ("5dff79", "rgb(93, 255, 121)"),
    ("00d6ff", "rgb(0, 214, 255)"),
    ("ffc66f", "rgb(255, 198, 111)"),
    ("ff95ef", "rgb(255, 149, 239)"),
];

/// Tap listener installed once for the lifetime of the reader. `dioxus.send`
/// delivers [usfm, text] into the Rust-side future below.
const VERSE_LISTENER: &str = r#"
document.addEventListener('click', (e) => {
  const v = e.target && e.target.closest ? e.target.closest('.cat7xG_verse') : null;
  if (!v) return;
  const text = (v.querySelector('.cat7xG_content')?.textContent || v.innerText || '').trim();
  dioxus.send([v.getAttribute('data-usfm') || '', text]);
});
"#;

fn js_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[component]
pub fn Reader(
    screen: Signal<Screen>,
    fixture: Signal<bool>,
    yv_version: Signal<Option<u32>>,
    yv_label: Signal<String>,
    book: Signal<String>,
    number: Signal<u16>,
    books_open: Signal<bool>,
    reader_settings_open: Signal<bool>,
    companion_open: Signal<bool>,
    account: Signal<crate::account::AccountState>,
    on_highlight_changed: EventHandler<(u32, String, Option<String>)>,
    on_note_saved: EventHandler<String>,
) -> Element {
    let _ = screen;
    let mut settings_open = reader_settings_open;
    let mut selected = use_signal(|| None::<(String, String)>);
    let mut note_open = use_signal(|| false);
    let mut note_text = use_signal(String::new);
    let mut last_pull = use_signal(|| None::<(u32, String)>);
    let mut font_size = use_signal(|| 18u16);
    let mut serif = use_signal(|| true);
    let mut footnotes = use_signal(|| true);
    let mut numbers = use_signal(|| true);

    let eval = use_hook(|| document::eval(VERSE_LISTENER));
    use_future(move || async move {
        let mut receiver = eval;
        while let Ok(parts) = receiver.recv::<Vec<String>>().await {
            if parts.len() == 2 {
                selected.set(Some((parts[0].clone(), parts[1].clone())));
            }
        }
    });

    // YouVersion Platform chapter (live mode only). Fixture frames and the
    // offline WEB selection short-circuit to `Ok(None)` without any network
    // activity, keeping screenshot verification hermetic. Verse-tap and the
    // `cat7xG_*` settings transforms apply to the offline markup only; the
    // API HTML is rendered in its documented container instead.
    let mut yv_chapter = use_resource::<Result<Option<bible_api::YvChapter>, String>, _>(move || async move {
        if *fixture.read() {
            return Ok(None);
        }
        let Some(version_id) = *yv_version.read() else {
            return Ok(None);
        };
        let current_book = book.read().clone();
        let current_number = *number.read();
        let Some(client) = bible_api::shared_client() else {
            return Err("No YouVersion App Key configured (set YVP_APP_KEY or ~/.config/bible-app/youversion-app-key).".to_string());
        };
        let passage = client
            .get_chapter_html(version_id, &current_book, current_number)
            .await
            .map_err(|e| e.to_string())?;
        let attribution = client
            .get_bible(version_id)
            .await
            .ok()
            .and_then(|m| m.attribution())
            .unwrap_or_default();
        Ok(Some(bible_api::YvChapter {
            html: bible_api::wrap_passage_html(&passage.content),
            reference: passage.reference,
            attribution,
        }))
    });

    // Reader display settings are applied through inline style/JS so the
    // vendored stylesheet stays untouched.
    use_effect(move || {
        if *fixture.read() {
            return;
        }
        let size = *font_size.read();
        let family = if *serif.read() {
            "\"Source Serif 4\", Georgia, \"Times New Roman\", serif"
        } else {
            "var(--font-aktiv-grotesk), Inter, sans-serif"
        };
        let show_notes = if *footnotes.read() { "inline" } else { "none" };
        let show_nums = if *numbers.read() { "inline" } else { "none" };
        document::eval(&format!(
            "document.querySelectorAll('.cat7xG_reader').forEach(e=>e.style.fontSize='{size}px'); \
             document.querySelectorAll('.cat7xG_reader').forEach(e=>e.style.fontFamily={f}); \
             document.querySelectorAll('.cat7xG_note').forEach(e=>e.style.display='{show_notes}'); \
             document.querySelectorAll('.cat7xG_label').forEach(e=>e.style.display='{show_nums}');",
            f = js_string(family)
        ));
    });

    // Re-apply stored highlights whenever the chapter, version, or sync
    // state changes. Offline markup carries data-usfm per verse; the
    // Platform HTML path records/pulls the same rows (best-effort paint).
    use_effect(move || {
        if *fixture.read() {
            return;
        }
        let _tick = account.read().sync_tick;
        let bid = yv_version.read().unwrap_or(0);
        let prefix = format!("{}.{}", book.read(), number.read());
        let Some(store) = crate::account::user_store() else { return };
        let rows = store.highlights_with_prefix(bid, &prefix);
        let mut script = String::new();
        for (usfm, color) in rows {
            script.push_str(&format!(
                "document.querySelectorAll('[data-usfm=\"{usfm}\"]').forEach(e=>e.style.backgroundColor='#{color}');"
            ));
        }
        if !script.is_empty() {
            document::eval(&script);
        }
    });

    // Signed in on a Platform version: pull this chapter's server
    // highlights once per (version, chapter). Completion bumps sync_tick,
    // which re-runs the paint effect above.
    use_effect(move || {
        if *fixture.read() {
            return;
        }
        if account.read().status != crate::account::AccountStatus::SignedIn {
            return;
        }
        let Some(bid) = *yv_version.read() else { return };
        let chapter = format!("{}.{}", book.read(), number.read());
        let key = (bid, chapter.clone());
        if *last_pull.read() == Some(key.clone()) {
            return;
        }
        last_pull.set(Some(key));
        crate::account::pull_chapter_highlights(account, bid, chapter);
    });

    let use_fixture = *fixture.read();
    let current_book = if use_fixture { "GEN".to_owned() } else { book.read().clone() };
    let current_number = if use_fixture { 1 } else { *number.read() };
    let translation = if use_fixture { "fixture" } else { "web" };
    let html = bible_store::chapter_html(translation, &current_book, current_number)
        .unwrap_or_default();
    let title = if use_fixture {
        "Genesis".to_owned()
    } else {
        bible_store::book_title(&current_book).unwrap_or("Bible").to_owned()
    };

    let (prev, next) = if use_fixture {
        (None, None)
    } else {
        bible_store::adjacent(&current_book, current_number)
    };
    let go_prev = prev.clone();
    let go_next = next.clone();

    let style = if use_fixture {
        READER_STYLE.to_owned()
    } else {
        let family = if *serif.read() {
            "\"Source Serif 4\", Georgia, serif"
        } else {
            "var(--font-aktiv-grotesk), Inter, sans-serif"
        };
        format!("font-family:{family};font-size:{}px", *font_size.read())
    };

    let selected_ref = selected.read().clone();
    let bid_now = yv_version.read().unwrap_or(0);
    let sel_color: Option<String> = selected_ref.as_ref().and_then(|(usfm, _)| {
        crate::account::user_store().and_then(|s| s.highlight_color(bid_now, usfm))
    });
    let verse_title = selected_ref.as_ref().map(|(usfm, _)| {
        let label = usfm.rsplit('.').next().unwrap_or("1");
        format!("{title} {current_number}:{label}")
    }).unwrap_or_default();

    // Platform snapshot, cloned out before rsx! so the markup block only
    // deals in owned values. `use_yv` is false for every fixture frame.
    let use_yv = !use_fixture && yv_version.read().is_some();
    let yv_snapshot: Option<Result<Option<bible_api::YvChapter>, String>> = match &*yv_chapter.read_unchecked() {
        Some(v) => Some(v.clone()),
        None => None,
    };
    let _ = &mut yv_chapter;
    let (yv_html, yv_attribution, yv_error, yv_loading) = match &yv_snapshot {
        Some(Ok(Some(ch))) => (Some(ch.html.clone()), ch.attribution.clone(), None, false),
        Some(Ok(None)) => (None, String::new(), None, true),
        Some(Err(e)) => (None, String::new(), Some(e.clone()), false),
        None => (None, String::new(), None, true),
    };
    let yv_fonts_href = if use_yv {
        bible_api::app_key().map(|k| bible_api::fonts_stylesheet_url(&k))
    } else {
        None
    };
    let toolbar_label = yv_label.read().clone();

    rsx! {
        if use_yv {
            link { rel: "stylesheet", href: bible_api::BIBLE_CSS_URL }
            if let Some(href) = yv_fonts_href.clone() {
                link { rel: "stylesheet", href }
            }
        }
        if !use_fixture {
            div { class: "relative px-6 md:px-10",
                div { class: "mx-auto w-full max-w-[600px] pt-4",
                    div { class: TOOLBAR,
                        a { class: CHAPTER_BTN, href: "#",
                            onclick: move |evt| {
                                evt.prevent_default();
                                books_open.set(true);
                            },
                            "{title} {current_number}"
                            span { dangerous_inner_html: icons::CARET }
                        }
                        div { class: "flex shrink-0 items-start gap-2 ms-auto",
                            button { class: VERSION_BTN, r#type: "button", "{toolbar_label}" }
                            button {
                                class: ICON_BTN, r#type: "button",
                                aria_label: "Settings",
                                onclick: move |_| {
                                    let next = !*settings_open.read();
                                    settings_open.set(next);
                                },
                                span { dangerous_inner_html: icons::MENU }
                            }
                        }
                    }
                    if *settings_open.read() {
                        div { class: "{POPOVER} mt-2",
                            div { class: "flex w-full flex-col gap-4 px-4 pbs-4 pbe-6",
                                div { class: "flex items-center gap-2 ps-2",
                                    h2 { class: "font-bold text-20 md:text-25 leading-[1.2] min-w-0 flex-1 text-primary", "Settings" }
                                    button {
                                        class: "flex size-10 shrink-0 items-center justify-center rounded-32 bg-transparent text-primary p-0 hover:bg-gray-50/5",
                                        r#type: "button", aria_label: "Close",
                                        onclick: move |_| settings_open.set(false),
                                        span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::CLOSE }
                                    }
                                }
                                div { class: "flex flex-col gap-4 px-2",
                                    div { class: "flex w-full gap-[2px] overflow-hidden rounded-16",
                                        for size in [14u16, 18u16, 22u16] {
                                            button {
                                                class: format!("{} {}", SEG_BTN, if *font_size.read() == size { "bg-surface-inverted text-inverted" } else { "bg-surface-elevated-secondary text-primary" }),
                                                r#type: "button", aria_label: "{size}px",
                                                onclick: move |_| font_size.set(size),
                                                "A"
                                            }
                                        }
                                    }
                                    div { class: "flex w-full gap-[2px] overflow-hidden rounded-16",
                                        button {
                                            class: format!("{} text-16 {}", SEG_BTN, if *serif.read() { "bg-surface-inverted text-inverted" } else { "bg-surface-elevated-secondary text-primary" }),
                                            r#type: "button", aria_label: "Source Serif",
                                            onclick: move |_| serif.set(true),
                                            "Source Serif"
                                        }
                                        button {
                                            class: format!("{} text-16 font-medium {}", SEG_BTN, if !*serif.read() { "bg-surface-inverted text-inverted" } else { "bg-surface-elevated-secondary text-primary" }),
                                            r#type: "button", aria_label: "Aktiv",
                                            onclick: move |_| serif.set(false),
                                            "Aktiv"
                                        }
                                    }
                                    div { class: "flex w-full flex-col gap-[2px] overflow-hidden rounded-16",
                                        label { class: SWITCH_ROW,
                                            span { class: "text-13 font-medium text-tertiary", "Footnotes" }
                                            input {
                                                class: "peer sr-only", r#type: "checkbox",
                                                checked: *footnotes.read(),
                                                onchange: move |e| footnotes.set(e.checked()),
                                            }
                                        }
                                        label { class: SWITCH_ROW,
                                            span { class: "text-13 font-medium text-tertiary", "Numbers and Titles" }
                                            input {
                                                class: "peer sr-only", r#type: "checkbox",
                                                checked: *numbers.read(),
                                                onchange: move |e| numbers.set(e.checked()),
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        div { class: "relative mbe-24 flex w-full items-stretch lg:justify-center",
            div { class: "min-w-0 flex-1 lg:max-w-[888px]",
                div { class: "relative w-full",
                    div { class: "px-6 md:px-10",
                        div { class: "mx-auto w-full max-w-[600px]",
                            div { class: "cat7xG_yv-bible-text", "data-testid": "chapter-content", lang: "en",
                                div { class: "cat7xG_bible-reader", dir: "ltr",
                                    div { class: "cat7xG_reader", style: style,
                                        h1 { class: "font-bold text-31 md:text-39 leading-[1.15] tracking-[-0.004em]",
                                            "{title} {current_number}"
                                        }
                                        if use_yv {
                                            if yv_loading {
                                                p { class: "text-tertiary", "Loading {title} {current_number}…" }
                                            }
                                            if let Some(err) = yv_error.clone() {
                                                div { role: "alert",
                                                    p { class: "text-primary", "{err}" }
                                                    p { class: "mbs-2 text-13 text-tertiary",
                                                        "Check your connection and App Key, or switch back to the offline WEB."
                                                    }
                                                    button {
                                                        class: VERSION_BTN, r#type: "button",
                                                        onclick: move |_| {
                                                            yv_version.set(None);
                                                            yv_label.set("WEB".to_string());
                                                        },
                                                        "Use offline WEB"
                                                    }
                                                }
                                            }
                                            if let Some(passage_html) = yv_html.clone() {
                                                div {
                                                    "data-yv-sdk": "",
                                                    "data-slot": "yv-bible-renderer",
                                                    style: format!("--yv-reader-font-size:{}px", *font_size.read()),
                                                    dangerous_inner_html: passage_html,
                                                }
                                                if !yv_attribution.is_empty() {
                                                    p { class: "mbs-4 text-12 text-tertiary", "{yv_attribution}" }
                                                }
                                            }
                                        } else {
                                            div { dangerous_inner_html: html }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    div { class: NAV_WRAP,
                        div { class: "pointer-events-auto",
                            a { class: NAV_BTN, href: "#", aria_label: "Previous Chapter",
                                aria_disabled: if prev.is_none() && !use_fixture { "true" } else { "false" },
                                onclick: move |evt| {
                                    evt.prevent_default();
                                    if let Some((b, n)) = go_prev.clone() {
                                        book.set(b);
                                        number.set(n);
                                    }
                                },
                                span { class: "flex shrink-0 *:size-full size-6", style: "transform:rotate(180deg)",
                                    dangerous_inner_html: CHEVRON
                                }
                            }
                        }
                        div { class: "pointer-events-auto",
                            a { class: NAV_BTN, href: "#", aria_label: "Next Chapter",
                                aria_disabled: if next.is_none() && !use_fixture { "true" } else { "false" },
                                onclick: move |evt| {
                                    evt.prevent_default();
                                    if let Some((b, n)) = go_next.clone() {
                                        book.set(b);
                                        number.set(n);
                                    }
                                },
                                span { class: "flex shrink-0 *:size-full size-6",
                                    dangerous_inner_html: CHEVRON
                                }
                            }
                        }
                    }
                }
            }
            if *companion_open.read() {
                crate::companion::CompanionPanel { companion_open, book, number }
            }
        }
        if !use_fixture {
            if selected_ref.is_some() {
                div { class: SHEET_WRAP,
                    div { class: SHEET,
                        div { class: "flex h-14 items-center ps-6 pe-3 pbs-2",
                            span { class: "truncate text-20 leading-default font-bold tracking-[-0.4px] text-primary", "{verse_title}" }
                            button {
                                class: "relative inline-flex items-center justify-center rounded-full size-12 text-primary hover:bg-button-ghost-hovered-fill",
                                r#type: "button", aria_label: "Cancel",
                                onclick: move |_| {
                                    selected.set(None);
                                    note_open.set(false);
                                },
                                span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::CLOSE }
                            }
                        }
                        div { class: "px-6",
                            fieldset { class: "no-scrollbar m-0 flex min-w-0 items-center overflow-x-auto rounded-12 border-0 bg-button-filled-on-elevated-primary-fill px-2 py-0",
                                legend { class: "sr-only", "Highlight" }
                                for (id, color) in HIGHLIGHTS {
                                    button {
                                        class: format!("{} {}", HL_BTN, if sel_color.as_deref() == Some(id) { "outline-2 outline-offset-[-4px] outline-contrast" } else { "" }),
                                        r#type: "button", aria_label: "Highlight {id}",
                                        onclick: move |_| {
                                            let current = selected.read().clone();
                                            if let Some((usfm, _)) = current {
                                                let bid = yv_version.read().unwrap_or(0);
                                                let existing = crate::account::user_store()
                                                    .and_then(|s| s.highlight_color(bid, &usfm));
                                                // Tapping the active color again clears
                                                // the highlight (official SDK behavior).
                                                let (new_color, css) = if existing.as_deref() == Some(id) {
                                                    (None, "transparent")
                                                } else {
                                                    (Some(id), color)
                                                };
                                                if let Some(store) = crate::account::user_store() {
                                                    store.upsert_highlight(
                                                        bid,
                                                        &usfm,
                                                        new_color,
                                                        bible_store::user_data::now_unix(),
                                                    );
                                                }
                                                let script = format!(
                                                    "document.querySelectorAll({sel}).forEach(e=>e.style.backgroundColor={c});",
                                                    sel = js_string(&format!("[data-usfm=\"{}\"]", usfm)),
                                                    c = js_string(css),
                                                );
                                                document::eval(&script);
                                                on_highlight_changed.call((
                                                    bid,
                                                    usfm.clone(),
                                                    new_color.map(str::to_owned),
                                                ));
                                            }
                                        },
                                        span { class: "size-8 rounded-full", "data-testid": id, style: "background-color:{color}" }
                                    }
                                }
                            }
                        }
                        if *note_open.read() {
                            div { class: "yv-note-editor",
                                textarea {
                                    placeholder: "Write a note…",
                                    value: note_text.read().clone(),
                                    oninput: move |e| note_text.set(e.value()),
                                }
                                div { class: "yv-note-editor-row",
                                    button { r#type: "button",
                                        onclick: move |_| {
                                            note_open.set(false);
                                            note_text.set(String::new());
                                        },
                                        "Cancel"
                                    }
                                    button { r#type: "button",
                                        onclick: move |_| {
                                            let text = note_text.read().trim().to_owned();
                                            let verse = selected.read().clone();
                                            if !text.is_empty() {
                                                if let (Some((usfm, _)), Some(store)) =
                                                    (verse, crate::account::user_store())
                                                {
                                                    let bid = yv_version.read().unwrap_or(0);
                                                    let now = bible_store::user_data::now_unix();
                                                    let note = bible_store::user_data::LocalNote {
                                                        local_id: bible_store::user_data::new_uuid(),
                                                        server_id: None,
                                                        request_id: bible_store::user_data::new_uuid(),
                                                        title: None,
                                                        content: text,
                                                        color: None,
                                                        bible_id: if bid == 0 { None } else { Some(bid) },
                                                        passage_id: Some(usfm),
                                                        language_tag: Some("en".into()),
                                                        tags: Vec::new(),
                                                        status: "private".into(),
                                                        created_at: now,
                                                        updated_at: now,
                                                        dirty: true,
                                                        deleted: false,
                                                    };
                                                    let local_id = note.local_id.clone();
                                                    if store.create_note(&note) && bid != 0 {
                                                        on_note_saved.call(local_id);
                                                    }
                                                }
                                            }
                                            note_open.set(false);
                                            note_text.set(String::new());
                                            selected.set(None);
                                        },
                                        "Save Note"
                                    }
                                }
                            }
                        }
                        div { class: "flex gap-2 px-6",
                            for label in ["Note", "Compare", "Copy", "Share"] {
                                button {
                                    class: ACTION_BTN, r#type: "button",
                                    onclick: move |_| {
                                        if label == "Note" {
                                            note_open.set(true);
                                            return;
                                        }
                                        if label == "Copy" {
                                            if let Some((_, text)) = selected.read().clone() {
                                                document::eval(&format!(
                                                    "navigator.clipboard?.writeText({});", js_string(&text)
                                                ));
                                            }
                                        }
                                        selected.set(None);
                                    },
                                    span { class: "max-w-full truncate", "{label}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
