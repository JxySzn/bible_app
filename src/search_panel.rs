//! Top-bar search panel. Class strings are copied verbatim from
//! `reference/interactions/search-suggestions.html`.

use dioxus::prelude::*;

use crate::icons;
use crate::Screen;

const PANEL: &str = "absolute start-[calc(50%-300px)] -top-2 z-popover w-[600px] max-w-[calc(100vw-24px)] overflow-clip rounded-t-[28px] rounded-b-24 bg-surface-elevated-primary p-2 shadow-elevated lg:-start-2";
const FIELD: &str = "flex h-10 min-w-0 flex-1 items-center gap-2 rounded-[9999px] border-standard border-solid ps-3 border-contrast bg-canvas pe-0";
const INPUT: &str = "min-w-0 flex-1 bg-transparent text-16 text-primary outline-hidden placeholder:text-14 placeholder:text-tertiary [&::-webkit-search-cancel-button]:hidden";
const ICON_BTN: &str = "relative inline-flex items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default rounded-full size-10 text-primary hover:bg-button-ghost-hovered-fill active:bg-button-ghost-pressed-fill aria-disabled:bg-transparent aria-disabled:text-button-ghost-disabled-text shrink-0";
const ROW: &str = "flex w-full items-center gap-3 rounded-16 border-none bg-transparent py-3 text-start hover:bg-utility-active-selected focus:bg-utility-active-selected md:px-4 outline-hidden";
const PILL: &str = "flex h-10 items-center gap-1 self-start rounded-[9999px] border-small border-solid border-button-stroked-stroke bg-transparent ps-3 pe-4 text-16 font-bold text-primary hover:bg-button-stroked-hovered-fill focus:border-transparent focus:bg-button-stroked-hovered-fill outline-hidden";

#[component]
pub fn SearchPanel(
    search: Signal<Option<String>>,
    results_query: Signal<String>,
    screen: Signal<Screen>,
    book: Signal<String>,
    number: Signal<u16>,
    fixture: Signal<bool>,
) -> Element {
    let translation = if *fixture.read() { "fixture" } else { "web" };
    let query = search.read().clone().unwrap_or_default();
    let results: Vec<(String, String)> = if query.is_empty() {
        Vec::new()
    } else if bible_store::parse_reference(&query).is_some() {
        bible_store::reference_suggestions(&query, 5)
            .into_iter()
            .map(|h| (h.usfm, h.text))
            .collect()
    } else {
        bible_store::search(translation, &query, 5)
            .into_iter()
            .map(|h| (h.usfm, h.text))
            .collect()
    };

    // A pure reference query renders the chapter chip grid seen on the live
    // site, while free-text queries keep the verse-result rows.
    let reference = bible_store::parse_reference(&query).map(|(b, n, _)| (b, n));
    let reference_title = reference
        .as_ref()
        .and_then(|(b, _)| bible_store::book_title(b))
        .unwrap_or("Bible")
        .to_owned();
    let close = move |_| search.set(None);
    let submit_query = query.clone();
    let show_results = {
        let q = query.clone();
        move |_| {
            results_query.set(q.clone());
            search.set(None);
            screen.set(Screen::SearchResults);
        }
    };

    rsx! {
        // Transparent click-outside target, behind the panel but above the page.
        div { class: "fixed inset-0 z-overlay", aria_hidden: "true", onclick: close }
        div { class: PANEL, "data-rail-search-panel": "true",
            form {
                onsubmit: move |evt| {
                    evt.prevent_default();
                    results_query.set(submit_query.clone());
                    search.set(None);
                    screen.set(Screen::SearchResults);
                },
                onkeydown: move |evt| {
                    if evt.key() == Key::Escape {
                        search.set(None);
                    }
                },
                div { class: "flex items-center gap-2",
                    label { class: FIELD,
                        span { dangerous_inner_html: icons::SEARCH_PANEL }
                        input {
                            class: INPUT,
                            r#type: "search",
                            aria_label: "Search",
                            aria_keyshortcuts: "/",
                            maxlength: "100",
                            placeholder: "Search verses, topics, and questions...",
                            value: query.clone(),
                            oninput: move |evt| search.set(Some(evt.value())),
                        }
                        button {
                            class: ICON_BTN,
                            r#type: "submit",
                            aria_label: "Search",
                            span { class: "flex shrink-0 *:size-full size-5", dangerous_inner_html: icons::ARROW_RIGHT }
                        }
                    }
                    button {
                        class: "{ICON_BTN} over-dark:text-everwhite",
                        r#type: "button",
                        aria_label: "Close search",
                        onclick: close,
                        span { class: "flex shrink-0 *:size-full size-5", dangerous_inner_html: icons::CLOSE }
                    }
                }
                div { class: "mbs-4 max-h-[60vh] overflow-y-auto",
                    if let Some((ref_book, ref_chapter)) = reference.clone() {
                        section { class: "flex flex-col px-2", aria_label: "Search results",
                            h2 { class: "pbs-1 text-20 font-bold text-primary", "{reference_title}" }
                            div { class: "flex flex-wrap gap-2 pbs-4",
                                for n in 1..=bible_store::chapter_count(&ref_book).unwrap_or(50) {
                                    button {
                                        class: "flex size-10 items-center justify-center rounded-8 text-16 font-bold hover:bg-utility-active-selected",
                                        class: if n == ref_chapter { "size-10 rounded-8 bg-surface-elevated-primary text-primary" } else { "size-10 rounded-8 bg-surface-elevated-secondary text-primary" },
                                        r#type: "button",
                                        onclick: {
                                            let b = ref_book.clone();
                                            move |_| {
                                                book.set(b.clone());
                                                number.set(n);
                                                search.set(None);
                                                screen.set(Screen::Reader);
                                            }
                                        },
                                        "{n}"
                                    }
                                }
                            }
                            div { class: "pbs-4 pbe-10 md:px-2",
                                button {
                                    class: PILL,
                                    "data-rail-search-item": "true",
                                    r#type: "button",
                                    onclick: show_results,
                                    span { dangerous_inner_html: icons::SEARCH_FOOTER }
                                    "View all results for “{query}”"
                                }
                            }
                        }
                    } else {
                        section { class: "flex flex-col", aria_label: "Search results",
                            for (usfm, text) in results {
                                button {
                                    class: ROW,
                                    "data-rail-search-item": "true",
                                    r#type: "button",
                                    onclick: {
                                        let usfm = usfm.clone();
                                        move |_| {
                                            let mut parts = usfm.split('.');
                                            let b = parts.next().unwrap_or("GEN").to_owned();
                                            let n = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1);
                                            book.set(b);
                                            number.set(n);
                                            search.set(None);
                                            screen.set(Screen::Reader);
                                        }
                                    },
                                    span { class: "flex size-8 shrink-0 items-center justify-center rounded-[9999px] bg-surface-elevated-secondary",
                                        span { dangerous_inner_html: icons::SEARCH_CHIP }
                                    }
                                    span { class: "truncate text-16 leading-[1.5] text-primary", "{text}" }
                                }
                            }
                            div { class: "pbs-4 pbe-10 md:px-4",
                                button {
                                    class: PILL,
                                    "data-rail-search-item": "true",
                                    r#type: "button",
                                    onclick: show_results,
                                    span { dangerous_inner_html: icons::SEARCH_FOOTER }
                                    "View all results for “{query}”"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
