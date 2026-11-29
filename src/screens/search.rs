//! Full search results screen ("View all results"). Class strings are copied
//! from the captured bible.com `/search/bible?query=…` DOM.

use dioxus::prelude::*;

use crate::Screen;

#[component]
pub fn SearchResults(
    results_query: Signal<String>,
    screen: Signal<Screen>,
    book: Signal<String>,
    number: Signal<u16>,
    fixture: Signal<bool>,
) -> Element {
    let use_fixture = *fixture.read();
    let translation = if use_fixture { "fixture" } else { "web" };
    let version = if use_fixture { "WEBUS" } else { "WEB" };
    let q = results_query.read().clone();
    let results = bible_store::all_results(translation, &q);
    let href = format!("#search={}", q);

    rsx! {
        div { class: "mbs-4 w-full",
            div { class: "mx-4 flex justify-center",
                div { class: "flex max-w-container-xl flex-1 justify-center",
                    div { class: "flex w-full flex-col justify-start gap-4",
                        h1 { class: "text-25 md:text-31 leading-[1.2] font-regular", "Search results" }
                        div { class: "grid w-full grid-cols-1 gap-4 md:grid-cols-12 md:gap-8",
                            div { class: "col-span-1 md:col-span-3",
                                div { class: "hidden md:block",
                                    ul { class: "ms-0 list-none rounded-8 bg-surface-primary py-1",
                                        li { class: "relative mbe-1 box-border flex items-center border-b-small border-solid border-subtle pbe-1",
                                            div { class: "flex flex-1 items-center gap-x-4 py-4 ps-4 pe-4",
                                                a { class: "text-primary no-underline", href: "#",
                                                    onclick: move |evt| evt.prevent_default(),
                                                    span { class: "text-14 font-bold", "Bible" }
                                                }
                                            }
                                        }
                                        li { class: "relative mbe-1 box-border flex items-center border-b-small border-solid border-subtle pbe-1",
                                            div { class: "flex flex-1 items-center gap-x-4 py-4 ps-4 pe-4",
                                                a { class: "text-primary no-underline", href: "#",
                                                    onclick: move |evt| evt.prevent_default(),
                                                    span { class: "text-14", "Plans" }
                                                }
                                            }
                                        }
                                    }
                                }
                                div { class: "block md:hidden",
                                    div { class: "flex w-full",
                                        a { class: "bg-surface-inverted grow border-small border-solid border-contrast py-2 text-center text-14 no-underline first-of-type:rounded-l-8 first-of-type:rounded-r-none last-of-type:rounded-l-none last-of-type:rounded-r-8", href: "#",
                                            onclick: move |evt| evt.prevent_default(),
                                            span { class: "text-14 font-bold text-inverted", "Bible" }
                                        }
                                        a { class: "bg-canvas grow border-small border-solid border-contrast py-2 text-center text-14 no-underline first-of-type:rounded-l-8 first-of-type:rounded-r-none last-of-type:rounded-l-none last-of-type:rounded-r-8", href: "#",
                                            onclick: move |evt| evt.prevent_default(),
                                            span { class: "text-14 text-primary", "Plans" }
                                        }
                                    }
                                }
                            }
                            div { class: "col-span-1 md:col-span-9",
                                div { class: "flex flex-col items-stretch gap-4 pbe-8",
                                    for hit in results.iter() {
                                        {
                                            let mut parts = hit.usfm.split('.');
                                            let usfm = parts.next().unwrap_or("GEN").to_owned();
                                            let ch = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1);
                                            let v = parts.next().and_then(|v| v.parse().ok()).unwrap_or(1);
                                            let label = format!(
                                                "{} {}:{} ({})",
                                                bible_store::book_title(&usfm).unwrap_or("Bible"), ch, v, version
                                            );
                                            let target_book = usfm.clone();
                                            rsx! {
                                                div { class: "flex rounded-4 border-small border-subtle p-4",
                                                    div { class: "flex flex-col items-start gap-2",
                                                        h3 { class: "font-bold text-16 md:text-20 leading-default text-utility-info",
                                                            a { class: "mbs-2 no-underline", href: "#{href}",
                                                                onclick: move |evt| {
                                                                    evt.prevent_default();
                                                                    book.set(target_book.clone());
                                                                    number.set(ch);
                                                                    screen.set(Screen::Reader);
                                                                },
                                                                "{label}"
                                                            }
                                                        }
                                                        p { class: "[&>.highlighted:font-italic] mbe-2", "{hit.text}" }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                    div { class: "flex justify-end gap-2 pbs-4",
                                        div { class: "w-8 md:w-12 lg:w-16",
                                            a {
                                                aria_label: "Next Page",
                                                class: "bg-button-filled-on-primary-fill text-primary hover:bg-button-filled-on-primary-hovered-fill active:bg-button-filled-on-primary-pressed-fill aria-disabled:bg-button-filled-on-primary-disabled-fill aria-disabled:text-button-filled-on-primary-disabled-text inline-flex w-full items-center justify-center rounded-full p-1 text-16 no-underline md:px-4 md:py-3 md:text-23 h-8 md:h-12 lg:h-16",
                                                href: "#",
                                                onclick: move |evt| evt.prevent_default(),
                                                dangerous_inner_html: crate::icons::CHEVRON_RIGHT,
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
}
