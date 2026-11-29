//! canonical-order book picker. Class strings are copied verbatim from
//! `reference/interactions/book-picker.html`.

use std::cell::Cell;

use dioxus::prelude::*;

use crate::icons;
use crate::Screen;

const DIALOG: &str = "relative z-modal";
const BACKDROP: &str = "fixed inset-0 bg-overlay-light transition duration-200 ease-out data-[closed]:opacity-0 motion-reduce:transition-none";
const CENTER: &str = "pointer-events-none fixed inset-0 flex md:items-center md:justify-center md:px-8 md:py-8";
const PANEL: &str = "flex size-full overflow-hidden bg-surface-elevated-primary transition duration-200 ease-out data-[closed]:opacity-0 motion-reduce:transition-none md:h-[min(672px,calc(100vh-32px))] md:w-[min(800px,calc(100vw-32px))] md:rounded-24 md:shadow-light-8 data-[closed]:md:scale-95 dark:md:shadow-dark-8 pointer-events-auto";
const PANE_LEFT: &str = "h-full min-h-0 w-full flex-col overflow-hidden bg-surface-elevated-primary md:flex md:bg-surface-elevated-secondary";
const PANE_RIGHT: &str = "h-full min-h-0 w-full flex-col overflow-hidden bg-surface-elevated-primary md:flex";
const PANE_HEADER: &str = "flex shrink-0 items-center bg-surface-elevated-primary py-4 ps-6 pe-4";
const SECTION: &str = "sticky top-0 z-1 bg-surface-elevated-primary/[0.97] text-13 font-medium uppercase leading-default tracking-[0.39px] text-secondary pbe-[14px] pbs-6 px-4 md:bg-surface-elevated-secondary/[0.97]";
const BOOK_SEL: &str = "flex min-h-12 w-full items-center rounded-12 text-start text-20 font-medium py-2 px-4 md:rounded-8 bg-gray-50 text-inverted hover:bg-gray-50 focus-visible:bg-gray-50 dark:bg-white dark:hover:bg-white dark:focus-visible:bg-white";
const BOOK_IDLE: &str = "flex min-h-12 w-full items-center rounded-12 bg-transparent text-start text-20 font-medium text-primary py-2 px-4 hover:bg-transparent-black-10 focus-visible:bg-transparent-black-10 md:rounded-8 dark:hover:bg-transparent-white-10 dark:focus-visible:bg-transparent-white-10";
const CLOSE_BTN: &str = "flex size-10 shrink-0 items-center justify-center rounded-[9999px] bg-transparent text-primary hover:bg-transparent-black-10 dark:hover:bg-transparent-white-10 ms-auto";
const BACK_BTN: &str = "flex size-10 shrink-0 items-center justify-center rounded-[9999px] bg-transparent text-primary hover:bg-transparent-black-10 dark:hover:bg-transparent-white-10 md:hidden";
const GRID: &str = "grid min-h-0 flex-1 grid-cols-[repeat(auto-fill,minmax(4rem,1fr))] content-start gap-1 overflow-y-auto px-6 pbe-6";
const CHAPTER_IDLE: &str = "flex min-h-14 items-center justify-center rounded-8 bg-[#edebeb] text-17 font-bold text-primary no-underline hover:bg-gray-20 focus-visible:bg-gray-20 dark:bg-gray-40 dark:hover:bg-gray-35 dark:focus-visible:bg-gray-35";
const CHAPTER_SEL: &str = "flex min-h-14 items-center justify-center rounded-8 text-17 font-bold no-underline bg-gray-50 text-inverted hover:bg-gray-50 focus-visible:bg-gray-50 dark:bg-white dark:hover:bg-white dark:focus-visible:bg-white";

/// Scroll the selected book into view only when it is outside the pane. The
/// captured reference starts at Genesis, so avoid moving an already-visible
/// first item.
const SCROLL_SELECTED: &str = r#"
(() => {
  const el = document.querySelector('[data-selected-book="true"]');
  if (!el) return;
  const pane = el.closest('.overflow-y-auto');
  if (!pane) return;
  const r = el.getBoundingClientRect();
  const p = pane.getBoundingClientRect();
  if (r.top < p.top || r.bottom > p.bottom) {
    pane.scrollTop += r.top - p.top - 16;
  }
})()
"#;

#[component]
pub fn BookPicker(
    open: Signal<bool>,
    book: Signal<String>,
    number: Signal<u16>,
    screen: Signal<Screen>,
) -> Element {
    let mut picker_book = use_signal(|| "GEN".to_owned());
    let mut chapters_view = use_signal(|| false);

    // Reset to the current chapter each time the dialog opens. A plain Cell
    // avoids subscribing the effect to its own write (which would loop).
    let last_open = use_hook(|| Cell::new(false));
    use_effect(move || {
        let is_open = *open.read();
        if is_open != last_open.get() {
            last_open.set(is_open);
            if is_open {
                picker_book.set(book.read().clone());
                chapters_view.set(false);
                document::eval("document.querySelector('[role=dialog]')?.focus({preventScroll:true});");
            }
        }
    });

    // Scroll after the selected book has actually rendered.
    use_effect(move || {
        let is_open = *open.read();
        let _selected = picker_book.read();
        if is_open {
            document::eval(SCROLL_SELECTED);
        }
    });

    if !*open.read() {
        return VNode::empty();
    }

    let close = move |_| open.set(false);
    let ot: Vec<_> = bible_store::CANON
        .iter()
        .filter(|b| b.testament == bible_store::Testament::Old)
        .collect();
    let nt: Vec<_> = bible_store::CANON
        .iter()
        .filter(|b| b.testament == bible_store::Testament::New)
        .collect();
    let picked = picker_book.read().clone();
    let picked_title = bible_store::book_title(&picked).unwrap_or("Bible");
    let current_book = book.read().clone();
    let current_number = *number.read();

    rsx! {
        div {
            class: DIALOG,
            role: "dialog",
            aria_modal: "true",
            tabindex: "-1",
            onkeydown: move |evt| {
                if evt.key() == Key::Escape {
                    open.set(false);
                }
            },
            div { class: BACKDROP, aria_hidden: "true", onclick: close }
            div { class: CENTER,
                div { class: PANEL,
                    h2 { class: "sr-only", "Books" }
                    // Left pane: book list.
                    div {
                        class: format!("{} md:w-[320px] md:shrink-0 {}", PANE_LEFT,
                            if *chapters_view.read() { "hidden" } else { "flex" }),
                        div { class: "{PANE_HEADER} md:hidden",
                            p { class: "text-25 leading-[1.2] font-bold text-primary", "Books" }
                            button {
                                class: CLOSE_BTN, r#type: "button", aria_label: "Cancel",
                                onclick: close,
                                span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::CLOSE }
                            }
                        }
                        div { class: "min-h-0 flex-1 scroll-pt-[56px] overflow-y-auto px-2 pbe-6",
                            div {
                                p { class: SECTION, "Old Testament" }
                                ul {
                                    for b in ot.iter() {
                                        li {
                                            button {
                                                class: if picked == b.usfm { BOOK_SEL } else { BOOK_IDLE },
                                                r#type: "button",
                                                aria_current: if picked == b.usfm { "true" } else { "false" },
                                                "data-selected-book": if picked == b.usfm { "true" } else { "false" },
                                                onclick: {
                                                    let usfm = b.usfm.to_owned();
                                                    move |_| {
                                                        picker_book.set(usfm.clone());
                                                        chapters_view.set(true);
                                                    }
                                                },
                                                "{b.name}"
                                            }
                                        }
                                    }
                                }
                            }
                            div {
                                p { class: SECTION, "New Testament" }
                                ul {
                                    for b in nt.iter() {
                                        li {
                                            button {
                                                class: if picked == b.usfm { BOOK_SEL } else { BOOK_IDLE },
                                                r#type: "button",
                                                aria_current: if picked == b.usfm { "true" } else { "false" },
                                                "data-selected-book": if picked == b.usfm { "true" } else { "false" },
                                                onclick: {
                                                    let usfm = b.usfm.to_owned();
                                                    move |_| {
                                                        picker_book.set(usfm.clone());
                                                        chapters_view.set(true);
                                                    }
                                                },
                                                "{b.name}"
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                    // Right pane: chapters for the picked book.
                    div {
                        class: format!("{} md:flex-1 {}", PANE_RIGHT,
                            if *chapters_view.read() { "flex" } else { "hidden" }),
                        div { class: "{PANE_HEADER} md:min-h-[84px] md:p-6",
                            button {
                                class: BACK_BTN, r#type: "button", aria_label: "Back",
                                onclick: move |_| chapters_view.set(false),
                                span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::BACK }
                            }
                            p { class: "text-25 leading-[1.2] font-bold text-primary md:text-31 md:leading-[1.15]", "{picked_title}" }
                            button {
                                class: CLOSE_BTN, r#type: "button", aria_label: "Cancel",
                                onclick: close,
                                span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::CLOSE }
                            }
                        }
                        div { class: GRID,
                            for n in 1..=bible_store::chapter_count(&picked).unwrap_or(0) {
                                a {
                                    class: if picked == current_book && n == current_number { CHAPTER_SEL } else { CHAPTER_IDLE },
                                    href: "#",
                                    aria_current: if picked == current_book && n == current_number { "page" } else { "false" },
                                    onclick: {
                                        let chosen = picked.clone();
                                        move |evt| {
                                            evt.prevent_default();
                                            book.set(chosen.clone());
                                            number.set(n);
                                            screen.set(Screen::Reader);
                                            open.set(false);
                                        }
                                    },
                                    "{n}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
