//! The persistent app shell: left rail + top bar.
//!
//! Class strings are copied verbatim from the captured DOM. They are the
//! contract with the vendored stylesheet: change them and the pixel diff
//! will fail, which is exactly what we want.

use dioxus::prelude::*;

use crate::icons;
use crate::Screen;

const NAV_ACTIVE: &str = "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 px-3 py-2 text-13 font-medium no-underline bg-utility-active-selected text-primary rail-collapsed:flex-col rail-collapsed:justify-center rail-collapsed:gap-1 rail-collapsed:px-0 rail-collapsed:text-11";
const NAV_IDLE: &str = "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 px-3 py-2 text-13 font-medium no-underline text-secondary hover:bg-utility-active-selected hover:text-primary rail-collapsed:flex-col rail-collapsed:justify-center rail-collapsed:gap-1 rail-collapsed:px-0 rail-collapsed:text-11";

#[component]
pub fn Shell(
    screen: Signal<Screen>,
    dark: Signal<bool>,
    jump: Signal<Option<(String, u16)>>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "grid min-h-screen grid-cols-1 motion-reduce:transition-none lg:grid-cols-[var(--rail-w)_minmax(0,1fr)] lg:transition-[grid-template-columns] lg:duration-200 reader-focus-mode:grid-cols-1",
            Rail { screen, dark }
            div { class: "group/shell flex min-w-0 flex-col pbe-[calc(var(--tabbar-h)+var(--audio-bar-h))]",
                TopBar { screen, dark, jump }
                main { class: "flex-1 outline-hidden", id: "main", tabindex: "-1",
                    {children}
                }
            }
        }
    }
}

#[component]
fn Rail(screen: Signal<Screen>, dark: Signal<bool>) -> Element {
    let _ = dark;
    let current = *screen.read();
    rsx! {
        aside {
            class: "sticky top-0 z-banner hidden h-screen flex-col bg-surface-primary lg:flex rail-collapsed:border-e-small rail-collapsed:border-solid rail-collapsed:border-subtle rail-collapsed:bg-canvas reader-focus-mode:hidden",
            div { class: "flex h-topbar shrink-0 items-center ps-[14px] pe-4 rail-collapsed:h-auto rail-collapsed:flex-col rail-collapsed:items-center rail-collapsed:gap-4 rail-collapsed:px-0 rail-collapsed:pbs-[20px] rail-collapsed:pbe-4",
                div { class: "min-w-0 flex-1 overflow-x-hidden rail-collapsed:contents",
                    a { class: "shrink-0", href: "#",
                        span { dangerous_inner_html: icons::LOGO }
                        img {
                            alt: "Bible App logo",
                            loading: "lazy",
                            width: "32",
                            height: "32",
                            decoding: "async",
                            class: "hidden rail-collapsed:block",
                            style: "color:transparent",
                            src: asset!("/assets/img/image.bfd9c178.png"),
                        }
                    }
                }
                button {
                    class: "box-border flex size-6 shrink-0 items-center justify-center rounded-8 border-small border-solid border-subtle bg-transparent text-tertiary hover:border-transparent hover:bg-utility-active-selected hover:text-primary",
                    r#type: "button",
                    aria_expanded: "true",
                    aria_label: "Collapse navigation",
                    span { dangerous_inner_html: icons::COLLAPSE }
                }
            }
            nav { class: "flex min-h-0 flex-1 flex-col overflow-x-hidden overflow-y-auto px-2 pbe-2 rail-collapsed:gap-1",
                aria_label: "Main navigation",
                NavItem {
                    active: current == Screen::Home,
                    icon: icons::HOME,
                    label: "Home",
                    onselect: move |_| screen.set(Screen::Home),
                }
                NavItem {
                    active: current == Screen::Reader,
                    icon: icons::BIBLE,
                    label: "Bible",
                    onselect: move |_| screen.set(Screen::Reader),
                }
                NavItem { active: false, icon: icons::VOTD, label: "Verse of the Day", short: "Today" }
                div { class: "flex h-10 shrink-0 items-center px-3 rail-collapsed:h-auto rail-collapsed:px-2 rail-collapsed:py-2",
                    div { class: "w-full border-t-small border-solid border-subtle" }
                }
                NavItem { active: false, icon: icons::VIDEOS, label: "Videos" }
                NavItem { active: false, icon: icons::PLANS, label: "Plans" }
            }
            div { class: "shrink-0 p-2",
                button {
                    class: "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 bg-transparent px-3 py-2 text-13 text-secondary hover:bg-utility-active-selected hover:text-primary rail-collapsed:justify-center rail-collapsed:px-0",
                    r#type: "button",
                    aria_label: "Language Selector",
                    span { dangerous_inner_html: icons::GLOBE }
                    span { class: "flex min-w-0 items-center gap-1 rail-collapsed:hidden",
                        "English (US)"
                        span { dangerous_inner_html: icons::CARET }
                    }
                }
            }
        }
    }
}

#[component]
fn NavItem(
    active: bool,
    icon: &'static str,
    label: &'static str,
    #[props(default)] short: Option<&'static str>,
    #[props(default)] onselect: EventHandler<MouseEvent>,
) -> Element {
    let class = if active { NAV_ACTIVE } else { NAV_IDLE };
    rsx! {
        a {
            class,
            href: "#",
            aria_current: if active { "page" } else { "false" },
            onclick: move |evt| onselect.call(evt),
            span { dangerous_inner_html: icon }
            span { class: "min-w-0", "{label}" }
            if let Some(short) = short {
                span { class: "hidden min-w-0 rail-collapsed:block", "{short}" }
            }
        }
    }
}

#[component]
fn TopBar(
    screen: Signal<Screen>,
    dark: Signal<bool>,
    jump: Signal<Option<(String, u16)>>,
) -> Element {
    let _ = dark;
    let mut query = use_signal(String::new);
    let results: Vec<(String, String)> = if query.read().is_empty() {
        Vec::new()
    } else {
        bible_store::search("web", &query.read(), 6)
            .into_iter()
            .map(|hit| (hit.usfm, hit.text))
            .collect()
    };
    rsx! {
        header { class: "relative z-sticky flex h-topbar w-full items-center gap-4 overflow-visible px-6 md:px-10 lg:sticky lg:top-0 over-dark:text-everwhite over-light:text-everblack",
            div {
                class: "pointer-events-none absolute inset-0 z-hide bg-canvas/[0.97] backdrop-blur-[2px] dark:bg-canvas/[0.95] over-dark:bg-transparent over-light:bg-transparent",
                aria_hidden: "true",
            }
            div { class: "relative hidden min-w-0 flex-1 items-center justify-center gap-2 md:flex lg:justify-start",
                div { class: "relative min-h-10 w-[320px] max-w-[320px] overflow-visible min-w-0 flex-1",
                    form {
                        onsubmit: move |evt| evt.prevent_default(),
                        div {
                            label { class: "flex h-10 min-w-0 flex-1 items-center gap-2 rounded-[9999px] border-standard border-solid border-transparent ps-3 bg-surface-primary over-dark:bg-transparent-white-10 over-dark:text-everwhite over-dark:placeholder:text-everwhite/60 over-light:bg-transparent-black-05 pe-3",
                                span { dangerous_inner_html: icons::SEARCH }
                                input {
                                    class: "min-w-0 flex-1 bg-transparent text-16 text-primary outline-hidden placeholder:text-14 placeholder:text-tertiary [&::-webkit-search-cancel-button]:hidden",
                                    r#type: "search",
                                    aria_label: "Search",
                                    aria_keyshortcuts: "/",
                                    maxlength: "100",
                                    placeholder: "Search verses, topics, and questions...",
                                    value: query.read().clone(),
                                    oninput: move |evt| query.set(evt.value()),
                                }
                            }
                        }
                        if !results.is_empty() {
                            div { class: "absolute start-[calc(50%-300px)] -top-2 z-popover w-[600px] max-w-[calc(100vw-24px)] overflow-clip rounded-t-[28px] rounded-b-24 bg-surface-elevated-primary p-2 shadow-elevated lg:-start-2",
                                "data-rail-search-panel": "true",
                                div { class: "mbs-4 max-h-[60vh] overflow-y-auto",
                                    section { class: "flex flex-col", aria_label: "Search results",
                                        for (usfm, text) in results {
                                            button {
                                                class: "flex w-full items-center gap-3 rounded-16 border-none bg-transparent py-3 text-start hover:bg-utility-active-selected focus:bg-utility-active-selected md:px-4 outline-hidden",
                                                "data-rail-search-item": "true",
                                                r#type: "button",
                                                onclick: move |_| {
                                                    let mut parts = usfm.split('.');
                                                    let book = parts.next().unwrap_or("GEN").to_owned();
                                                    let chapter = parts.next().and_then(|n| n.parse().ok()).unwrap_or(1);
                                                    jump.set(Some((book, chapter)));
                                                    screen.set(Screen::Reader);
                                                    query.set(String::new());
                                                },
                                                span { class: "flex size-8 shrink-0 items-center justify-center rounded-[9999px] bg-surface-elevated-secondary",
                                                    span { dangerous_inner_html: icons::SEARCH }
                                                }
                                                span { class: "truncate text-16 leading-[1.5] text-primary", "{text}" }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if *screen.read() == Screen::Home {
                    div { class: "flex shrink-0 peer-not-empty:hidden",
                        span { class: "relative inline-flex shrink-0",
                            a {
                                class: "flex min-w-0 rounded-[16px] no-underline border-small border-solid border-gray-15 bg-transparent text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40 size-8 shrink-0 items-center justify-center over-dark:border-grayscale-white/30 over-dark:text-everwhite over-dark:hover:bg-grayscale-white/5",
                                href: "#",
                                aria_expanded: "false",
                                aria_haspopup: "dialog",
                                aria_label: "Bible Books",
                                span { dangerous_inner_html: icons::BOOKS }
                            }
                        }
                    }
                }
            }
            div { class: "relative hidden shrink-0 items-center gap-2 lg:flex",
                a {
                    class: "relative items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-8 gap-0.5 px-4 text-primary hover:bg-button-ghost-hovered-fill active:bg-button-ghost-pressed-fill aria-disabled:bg-transparent aria-disabled:text-button-ghost-disabled-text flex w-full rounded-16 text-12 over-dark:text-everwhite over-dark:hover:bg-grayscale-white/5 over-dark:active:bg-grayscale-white/10 reader-focus-mode:hidden",
                    href: "#",
                    span { "Get the app" }
                }
                div { class: "reader-focus-mode:hidden",
                    div { class: "relative",
                        button {
                            class: "flex size-10 items-center justify-center rounded-[9999px] bg-transparent p-0",
                            r#type: "button",
                            aria_label: "Account menu",
                            aria_expanded: "false",
                            div {
                                class: "flex shrink-0 items-center justify-center rounded-full bg-button-filled-on-canvas-fill text-primary",
                                "data-testid": "blankAvatar",
                                style: "height:40px;width:40px",
                                span { dangerous_inner_html: icons::AVATAR }
                            }
                        }
                    }
                }
            }
        }
    }
}
