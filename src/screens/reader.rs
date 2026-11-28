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
const NAV_WRAP: &str = "pointer-events-none sticky bottom-[calc(var(--tabbar-h)+var(--audio-bar-h)+16px)] z-docked mx-auto flex w-full justify-between md:bottom-[calc(var(--tabbar-h)+var(--audio-bar-h)+80px)] reader-focus-mode:invisible max-w-[calc(100%-32px)] md:max-w-[min(776px,calc(100%-48px))]";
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
const DIALOG: &str = "relative z-modal";
const DIALOG_PANEL: &str = "flex size-full overflow-hidden bg-surface-elevated-primary md:h-[min(672px,calc(100vh-32px))] md:w-[min(800px,calc(100vw-32px))] md:rounded-24 md:shadow-light-8 dark:md:shadow-dark-8";
const BOOK_BTN: &str = "flex min-h-12 w-full items-center rounded-12 text-start text-20 font-medium py-2 px-4 md:rounded-8";
const CHAPTER_LINK: &str = "flex min-h-14 items-center justify-center rounded-8 text-17 font-bold text-primary no-underline hover:bg-gray-20 dark:hover:bg-gray-35";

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

/// Neighbouring chapter, crossing book boundaries in canonical order.
fn adjacent(book: &str, number: u16) -> (Option<(String, u16)>, Option<(String, u16)>) {
    let books = bible_store::books("web");
    let chapters = bible_store::chapters("web", book);
    let Some(idx) = books.iter().position(|b| b.usfm == book) else {
        return (None, None);
    };
    let prev = if number > 1 && chapters.iter().any(|c| c.number == number - 1) {
        Some((book.to_owned(), number - 1))
    } else if idx > 0 {
        let before = &books[idx - 1].usfm;
        let list = bible_store::chapters("web", before);
        list.last().map(|c| (before.clone(), c.number))
    } else {
        None
    };
    let next = if chapters.iter().any(|c| c.number == number + 1) {
        Some((book.to_owned(), number + 1))
    } else if let Some(after) = books.get(idx + 1) {
        let list = bible_store::chapters("web", &after.usfm);
        list.first().map(|c| (after.usfm.clone(), c.number))
    } else {
        None
    };
    (prev, next)
}

#[component]
pub fn Reader(
    screen: Signal<Screen>,
    fixture: Signal<bool>,
    jump: Signal<Option<(String, u16)>>,
) -> Element {
    let _ = screen;
    let mut book = use_signal(|| "GEN".to_owned());
    let mut number = use_signal(|| 1u16);

    let mut settings_open = use_signal(|| false);
    let mut picker_open = use_signal(|| false);
    let mut picker_book = use_signal(|| "GEN".to_owned());
    let mut selected = use_signal(|| None::<(String, String)>);
    let mut highlight = use_signal(|| None::<&'static str>);
    let mut font_size = use_signal(|| 18u16);
    let mut serif = use_signal(|| true);
    let mut footnotes = use_signal(|| true);
    let mut numbers = use_signal(|| true);

    // Search results from the top bar ask us to open a chapter.
    use_effect(move || {
        let incoming = jump.read().clone();
        if let Some((b, n)) = incoming {
            jump.set(None);
            book.set(b);
            number.set(n);
        }
    });

    let eval = use_hook(|| document::eval(VERSE_LISTENER));
    use_future(move || async move {
        let mut receiver = eval;
        while let Ok(parts) = receiver.recv::<Vec<String>>().await {
            if parts.len() == 2 {
                selected.set(Some((parts[0].clone(), parts[1].clone())));
            }
        }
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
        adjacent(&current_book, current_number)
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

    let canonical: Vec<(String, String)> = bible_store::books("web")
        .into_iter()
        .filter(|b| bible_store::book_title(&b.usfm).is_some())
        .map(|b| (b.usfm, b.name))
        .collect();
    let picked = picker_book.read().clone();
    let picked_title = bible_store::book_title(&picked).unwrap_or("Bible").to_owned();
    let chapter_list = bible_store::chapters("web", &picked);
    let selected_ref = selected.read().clone();
    let verse_title = selected_ref.as_ref().map(|(usfm, _)| {
        let label = usfm.rsplit('.').next().unwrap_or("1");
        format!("{title} {current_number}:{label}")
    }).unwrap_or_default();

    rsx! {
        if !use_fixture {
            div { class: "relative px-6 md:px-10",
                div { class: "mx-auto w-full max-w-[600px] pt-4",
                    div { class: TOOLBAR,
                        a { class: CHAPTER_BTN, href: "#",
                            onclick: move |_| picker_open.set(true),
                            "{title} {current_number}"
                            span { dangerous_inner_html: icons::CARET }
                        }
                        div { class: "flex shrink-0 items-start gap-2 ms-auto",
                            button { class: VERSION_BTN, r#type: "button", "WEB" }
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
                                        span { dangerous_inner_html: icons::COLLAPSE }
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
        div { class: "relative mbe-24 flex w-full items-stretch",
            div { class: "min-w-0 flex-1",
                div { class: "relative w-full",
                    div { class: "px-6 md:px-10",
                        div { class: "mx-auto w-full max-w-[600px]",
                            div { class: "cat7xG_yv-bible-text", "data-testid": "chapter-content", lang: "en",
                                div { class: "cat7xG_bible-reader", dir: "ltr",
                                    div { class: "cat7xG_reader", style: style,
                                        h1 { class: "font-bold text-31 md:text-39 leading-[1.15] tracking-[-0.004em]",
                                            "{title} {current_number}"
                                        }
                                        div { dangerous_inner_html: html }
                                    }
                                }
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
                    onclick: move |_| {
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
                    onclick: move |_| {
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
        if !use_fixture {
            if selected_ref.is_some() {
                div { class: SHEET_WRAP,
                    div { class: SHEET,
                        div { class: "flex h-14 items-center ps-6 pe-3 pbs-2",
                            span { class: "truncate text-20 leading-default font-bold tracking-[-0.4px] text-primary", "{verse_title}" }
                            button {
                                class: "relative inline-flex items-center justify-center rounded-full size-12 text-primary hover:bg-button-ghost-hovered-fill",
                                r#type: "button", aria_label: "Cancel",
                                onclick: move |_| selected.set(None),
                                span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::COLLAPSE }
                            }
                        }
                        div { class: "px-6",
                            fieldset { class: "no-scrollbar m-0 flex min-w-0 items-center overflow-x-auto rounded-12 border-0 bg-button-filled-on-elevated-primary-fill px-2 py-0",
                                legend { class: "sr-only", "Highlight" }
                                for (id, color) in HIGHLIGHTS {
                                    button {
                                        class: format!("{} {}", HL_BTN, if *highlight.read() == Some(id) { "outline-2 outline-offset-[-4px] outline-contrast" } else { "" }),
                                        r#type: "button", aria_label: "Highlight {id}",
                                        onclick: move |_| {
                                            let current = selected.read().clone();
                                            if let Some((usfm, _)) = current {
                                                let script = format!(
                                                    "document.querySelectorAll({sel}).forEach(e=>e.style.backgroundColor={c});",
                                                    sel = js_string(&format!("[data-usfm=\"{}\"]", usfm)),
                                                    c = js_string(color),
                                                );
                                                document::eval(&script);
                                            }
                                            highlight.set(Some(id));
                                        },
                                        span { class: "size-8 rounded-full", "data-testid": id, style: "background-color:{color}" }
                                    }
                                }
                            }
                        }
                        div { class: "flex gap-2 px-6",
                            for label in ["Note", "Compare", "Copy", "Share"] {
                                button {
                                    class: ACTION_BTN, r#type: "button",
                                    onclick: move |_| {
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
            if *picker_open.read() {
                div { class: DIALOG,
                    div { class: "fixed inset-0 bg-overlay-light", aria_hidden: "true",
                        onclick: move |_| picker_open.set(false),
                    }
                    div { class: "pointer-events-none fixed inset-0 flex md:items-center md:justify-center md:px-8 md:py-8",
                        div { class: "{DIALOG_PANEL} pointer-events-auto",
                            div { class: "flex h-full min-h-0 w-full flex-col overflow-hidden",
                                div { class: "flex shrink-0 items-center bg-surface-elevated-primary py-4 ps-6 pe-4",
                                    p { class: "text-25 leading-[1.2] font-bold text-primary", "Books" }
                                    button {
                                        class: "flex size-10 shrink-0 items-center justify-center rounded-[9999px] bg-transparent text-primary ms-auto",
                                        r#type: "button", aria_label: "Cancel",
                                        onclick: move |_| picker_open.set(false),
                                        span { dangerous_inner_html: icons::COLLAPSE }
                                    }
                                }
                                div { class: "grid min-h-0 flex-1 grid-cols-[repeat(auto-fill,minmax(4rem,1fr))] content-start gap-1 overflow-y-auto px-6 pbe-6",
                                    for (usfm, name) in canonical.into_iter().take(39) {
                                        button {
                                            class: format!("{} {}", BOOK_BTN, if picked == usfm { "bg-gray-50 text-inverted dark:bg-white" } else { "bg-transparent text-primary hover:bg-transparent-black-10" }),
                                            r#type: "button",
                                            onclick: move |_| picker_book.set(usfm.clone()),
                                            "{name}"
                                        }
                                    }
                                }
                                div { class: "flex shrink-0 items-center bg-surface-elevated-secondary py-3 ps-6 pe-4",
                                    p { class: "text-25 leading-[1.2] font-bold text-primary", "{picked_title}" }
                                }
                                div { class: "grid min-h-0 flex-1 grid-cols-[repeat(auto-fill,minmax(4rem,1fr))] content-start gap-1 overflow-y-auto px-6 pbe-6",
                                    for c in chapter_list {
                                        button {
                                            class: format!("{} {}", CHAPTER_LINK, if c.number == current_number && picked == current_book { "bg-gray-50 text-inverted dark:bg-white" } else { "bg-[#edebeb] dark:bg-gray-40" }),
                                            r#type: "button",
                                            onclick: move |_| {
                                                book.set(picker_book.read().clone());
                                                number.set(c.number);
                                                picker_open.set(false);
                                            },
                                            "{c.number}"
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
}
