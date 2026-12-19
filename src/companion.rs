//! Reader companion panel, re-based on the live reader DOM (2026-12-19).
//!
//! The Explore tab is the exact captured markup (`companion_explore.html`,
//! generated from `reference/fixtures/reader-gen1.html` by hand/tooling);
//! the close button and the Notes tab are interactive Rust.

use dioxus::prelude::*;

const EXPLORE_HTML: &str = include_str!("companion_explore.html");

const ASIDE: &str = "sticky top-[calc(theme(spacing.topbar)+theme(spacing.1))] me-10 mbs-1 hidden h-[calc(100dvh-theme(spacing.topbar)-theme(spacing.1)-theme(spacing.6)-var(--audio-bar-h))] w-[282px] shrink-0 flex-col self-start overflow-hidden rounded-12 bg-surface-elevated-primary shadow-light-4 dark:shadow-dark-4 companion-closed:hidden full-screen:hidden lg:flex";
const CLOSE_BTN: &str = "relative inline-flex items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default rounded-full size-8 text-primary hover:bg-button-ghost-hovered-fill active:bg-button-ghost-pressed-fill aria-disabled:bg-transparent aria-disabled:text-button-ghost-disabled-text mt-2.5";
const CLOSE_SVG: &str = r##"<svg aria-hidden="true" fill="none" height="24" viewbox="0 0 24 24" width="24" xmlns="http://www.w3.org/2000/svg"><path clip-rule="evenodd" d="M16.9493 5.63588C17.3398 5.24543 17.9729 5.24558 18.3634 5.63588C18.7539 6.0264 18.7539 6.65942 18.3634 7.04994L13.4142 12.0001L18.3634 16.9494C18.7539 17.3399 18.7539 17.9729 18.3634 18.3634C17.9729 18.7539 17.3399 18.7539 16.9493 18.3634L12.0001 13.4142L7.04993 18.3634C6.65941 18.7539 6.0264 18.7539 5.63587 18.3634C5.24558 17.9729 5.24542 17.3398 5.63587 16.9494L10.5861 12.0001L5.63587 7.04994C5.24546 6.65941 5.24538 6.02636 5.63587 5.63588C6.02636 5.2454 6.6594 5.24547 7.04993 5.63588L12.0001 10.5861L16.9493 5.63588Z" fill="currentColor" fill-rule="evenodd"></path></svg>"##;

#[component]
pub fn CompanionPanel(
    companion_open: Signal<bool>,
    book: Signal<String>,
    number: Signal<u16>,
) -> Element {
    let mut notes_tab = use_signal(|| false);
    let show_notes = *notes_tab.read();
    let chapter_notes = if show_notes {
        crate::account::user_store()
            .map(|s| s.notes_for_chapter(&book.read(), *number.read()))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    rsx! {
        aside {
            class: ASIDE,
            "data-companion-panel": "true",
            id: "reader-companion-panel",
            h2 { class: "sr-only", "Companion" }
            div { class: "flex h-14.5 shrink-0 items-start ps-2 pe-2",
                div {
                    class: "flex h-full min-w-0 flex-1 items-end border-b-small border-solid border-subtle",
                    role: "tablist",
                    button {
                        class: if show_notes {
                            "relative flex h-full items-end px-2 pb-2.5 text-16 font-regular text-secondary"
                        } else {
                            "relative flex h-full items-end px-2 pb-2.5 text-16 font-bold text-primary"
                        },
                        aria_selected: if show_notes { "false" } else { "true" },
                        r#type: "button", role: "tab",
                        onclick: move |_| notes_tab.set(false),
                        "Explore"
                        if !show_notes {
                            span { class: "absolute inset-x-0 -bottom-px h-0.5 bg-button-contrast-fill", aria_hidden: "true" }
                        }
                    }
                    button {
                        class: if show_notes {
                            "relative flex h-full items-end px-2 pb-2.5 text-16 font-bold text-primary"
                        } else {
                            "relative flex h-full items-end px-2 pb-2.5 text-16 font-regular text-secondary"
                        },
                        aria_selected: if show_notes { "true" } else { "false" },
                        r#type: "button", role: "tab",
                        onclick: move |_| notes_tab.set(true),
                        "Notes"
                        if show_notes {
                            span { class: "absolute inset-x-0 -bottom-px h-0.5 bg-button-contrast-fill", aria_hidden: "true" }
                        }
                    }
                }
                button {
                    class: CLOSE_BTN,
                    r#type: "button",
                    aria_label: "Close companion panel",
                    onclick: move |_| companion_open.set(false),
                    span { class: "flex shrink-0 *:size-full size-4.5", aria_hidden: "true",
                        dangerous_inner_html: CLOSE_SVG
                    }
                }
            }
            if show_notes {
                div {
                    class: "@container-size min-h-0 flex-1 overflow-y-auto",
                    role: "tabpanel", tabindex: "0",
                    div { class: "p-5",
                        p { class: "text-11 leading-default font-medium tracking-[0.04em] text-tertiary uppercase", "Notes in this chapter" }
                        if chapter_notes.is_empty() {
                            p { class: "mbs-2 text-13 leading-default text-secondary",
                                "No notes yet. Tap a verse, then tap Note to write one."
                            }
                        }
                        for note in chapter_notes.iter() {
                            div { class: "yv-note-item",
                                span { class: "text-12 font-bold text-primary",
                                    "{note.passage_id.clone().unwrap_or_default()}"
                                }
                                p { class: "mbe-0 text-14 text-primary", "{note.content}" }
                            }
                        }
                    }
                }
            } else {
                div {
                    class: "@container-size min-h-0 flex-1 overflow-y-auto",
                    role: "tabpanel", tabindex: "0",
                    dangerous_inner_html: EXPLORE_HTML
                }
            }
        }
    }
}
