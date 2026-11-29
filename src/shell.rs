//! The persistent app shell: left rail + top bar.
//!
//! Class strings are copied verbatim from the captured DOM. They are the
//! contract with the vendored stylesheet: change them and the pixel diff
//! will fail, which is exactly what we want.

use std::cell::Cell;

use dioxus::prelude::*;

use crate::icons;
use crate::search_panel::SearchPanel;
use crate::Screen;

const NAV_ACTIVE: &str = "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 px-3 py-2 text-13 font-medium no-underline bg-utility-active-selected text-primary rail-collapsed:flex-col rail-collapsed:justify-center rail-collapsed:gap-1 rail-collapsed:px-0 rail-collapsed:text-11";
const NAV_IDLE: &str = "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 px-3 py-2 text-13 font-medium no-underline text-secondary hover:bg-utility-active-selected hover:text-primary rail-collapsed:flex-col rail-collapsed:justify-center rail-collapsed:gap-1 rail-collapsed:px-0 rail-collapsed:text-11";

/// App icon used by the account menu's "get the app" card (live site: en.png).
const APP_ICON: Asset = asset!("/assets/img/en.62403716.png");

/// Matches the live Headless UI popover: 150ms ease-out opacity + scale.
const ACCOUNT_CLOSE_TIMER: &str =
    "await new Promise(function(resolve){ setTimeout(resolve, 150); }); return true;";

#[component]
pub fn Shell(
    screen: Signal<Screen>,
    dark: Signal<bool>,
    fixture: Signal<bool>,
    book: Signal<String>,
    number: Signal<u16>,
    books_open: Signal<bool>,
    search: Signal<Option<String>>,
    results_query: Signal<String>,
    rail_collapsed: Signal<bool>,
    account_open: Signal<bool>,
    account_closing: Signal<bool>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "grid min-h-screen grid-cols-1 motion-reduce:transition-none lg:grid-cols-[var(--rail-w)_minmax(0,1fr)] lg:transition-[grid-template-columns] lg:duration-200 reader-focus-mode:grid-cols-1",
            Rail { screen, rail_collapsed }
            div { class: "group/shell flex min-w-0 flex-col pbe-[calc(var(--tabbar-h)+var(--audio-bar-h))]",
                TopBar { screen, fixture, book, number, books_open, search, results_query, dark, account_open, account_closing }
                main { class: "flex-1 outline-hidden", id: "main", tabindex: "-1",
                    {children}
                }
            }
        }
    }
}

#[component]
fn Rail(screen: Signal<Screen>, rail_collapsed: Signal<bool>) -> Element {
    let current = *screen.read();
    let collapsed = *rail_collapsed.read();
    rsx! {
        aside {
            class: "sticky top-0 z-banner hidden h-screen flex-col bg-surface-primary lg:flex rail-collapsed:border-e-small rail-collapsed:border-solid rail-collapsed:border-subtle rail-collapsed:bg-canvas reader-focus-mode:hidden",
            div { class: "flex h-topbar shrink-0 items-center ps-[14px] pe-4 rail-collapsed:h-auto rail-collapsed:flex-col rail-collapsed:items-center rail-collapsed:gap-4 rail-collapsed:px-0 rail-collapsed:pbs-[20px] rail-collapsed:pbe-4",
                div { class: "min-w-0 flex-1 overflow-x-hidden rail-collapsed:contents",
                    a { class: "shrink-0", href: "#",
                        onclick: move |evt| {
                            evt.prevent_default();
                            screen.set(Screen::Home);
                        },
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
                    aria_expanded: if collapsed { "false" } else { "true" },
                    aria_label: if collapsed { "Expand navigation" } else { "Collapse navigation" },
                    onclick: move |_| {
                        let next = !*rail_collapsed.read();
                        rail_collapsed.set(next);
                    },
                    span { dangerous_inner_html: icons::COLLAPSE }
                }
            }
            nav { class: "flex min-h-0 flex-1 flex-col overflow-x-hidden overflow-y-auto px-2 pbe-2 rail-collapsed:gap-1",
                aria_label: "Main navigation",
                NavItem {
                    active: current == Screen::Home || current == Screen::SearchResults,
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
    let class = format!("{} rail-item", if active { NAV_ACTIVE } else { NAV_IDLE });
    // The collapsed rail shows a short label and a hover tooltip, both taken
    // from the same captured names as the expanded item.
    let tooltip = short.unwrap_or(label);
    rsx! {
        a {
            class,
            href: "#",
            aria_current: if active { "page" } else { "false" },
            onclick: move |evt| {
                evt.prevent_default();
                onselect.call(evt);
            },
            span { dangerous_inner_html: icon }
            span { class: "min-w-0", "{label}" }
            if let Some(short) = short {
                span { class: "hidden min-w-0 rail-collapsed:block", "{short}" }
            }
            span { class: "rail-tooltip", "{tooltip}" }
        }
    }
}

#[component]
fn TopBar(
    screen: Signal<Screen>,
    fixture: Signal<bool>,
    book: Signal<String>,
    number: Signal<u16>,
    books_open: Signal<bool>,
    search: Signal<Option<String>>,
    results_query: Signal<String>,
    dark: Signal<bool>,
    account_open: Signal<bool>,
    account_closing: Signal<bool>,
) -> Element {
    let _ = (book, number);

    // `account_closing` is set by whichever handler closes the menu (avatar,
    // click-outside or Escape) *before* `account_open` flips, so the panel is
    // still in the DOM when this effect swaps in the exit animation.
    let last_open = use_hook(|| Cell::new(false));
    use_effect(move || {
        let is_open = *account_open.read();
        if is_open != last_open.get() {
            last_open.set(is_open);
            if is_open {
                account_closing.set(false);
            } else if *account_closing.read() {
                let mut eval = document::eval(ACCOUNT_CLOSE_TIMER);
                spawn(async move {
                    let _ = eval.join::<bool>().await;
                    account_closing.set(false);
                });
            }
        }
    });

    let toggle_account = move |_| {
        if *account_open.read() {
            account_closing.set(true);
            account_open.set(false);
        } else {
            account_closing.set(false);
            account_open.set(true);
        }
    };
    let close_account = move |_| {
        if *account_open.read() {
            account_closing.set(true);
            account_open.set(false);
        }
    };
    let panel_class = if *account_closing.read() {
        "yv-account-panel yv-account-panel-closing"
    } else {
        "yv-account-panel"
    };
    let account_expanded = if *account_open.read() { "true" } else { "false" };

    rsx! {
        header { class: "relative z-sticky flex h-topbar w-full items-center gap-4 overflow-visible px-6 md:px-10 lg:sticky lg:top-0 over-dark:text-everwhite over-light:text-everblack",
            div {
                class: "pointer-events-none absolute inset-0 z-hide bg-canvas/[0.97] backdrop-blur-[2px] dark:bg-canvas/[0.95] over-dark:bg-transparent over-light:bg-transparent",
                aria_hidden: "true",
            }
            div { class: "relative hidden min-w-0 flex-1 items-center justify-center gap-2 md:flex lg:justify-start",
                div { class: "relative min-h-10 w-[320px] max-w-[320px] overflow-visible min-w-0 flex-1",
                    if search.read().is_some() {
                        SearchPanel { search, results_query, screen, book, number, fixture }
                    } else {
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
                                        value: "",
                                        onfocus: move |_| search.set(Some(String::new())),
                                        oninput: move |evt| search.set(Some(evt.value())),
                                    }
                                }
                            }
                        }
                    }
                }
                if *screen.read() == Screen::Home || *screen.read() == Screen::SearchResults {
                    div { class: "flex shrink-0 peer-not-empty:hidden",
                        span { class: "relative inline-flex shrink-0",
                            a {
                                class: "flex min-w-0 rounded-[16px] no-underline border-small border-solid border-gray-15 bg-transparent text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40 size-8 shrink-0 items-center justify-center over-dark:border-grayscale-white/30 over-dark:text-everwhite over-dark:hover:bg-grayscale-white/5",
                                href: "#",
                                aria_expanded: if *books_open.read() { "true" } else { "false" },
                                aria_haspopup: "dialog",
                                aria_label: "Bible Books",
                                onclick: move |evt| {
                                    evt.prevent_default();
                                    books_open.set(true);
                                },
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
                    onclick: move |evt| evt.prevent_default(),
                    span { "Get the app" }
                }
                div { class: "reader-focus-mode:hidden",
                    div { class: "relative",
                        button {
                            class: "flex size-10 items-center justify-center rounded-[9999px] bg-transparent p-0",
                            r#type: "button",
                            aria_label: "Account menu",
                            aria_expanded: account_expanded,
                            onclick: toggle_account,
                            div {
                                class: "flex shrink-0 items-center justify-center rounded-full bg-button-filled-on-canvas-fill text-primary",
                                "data-testid": "blankAvatar",
                                style: "height:40px;width:40px",
                                span { dangerous_inner_html: icons::AVATAR }
                            }
                        }
                        if *account_open.read() || *account_closing.read() {
                            // Transparent click-outside target, behind the panel.
                            div { class: "fixed inset-0 z-overlay", aria_hidden: "true",
                                onclick: close_account,
                            }
                            div {
                                class: panel_class,
                                tabindex: "-1",
                                "data-anchor": "bottom end",
                                div { class: "yv-promo",
                                    div { class: "yv-promo-card",
                                        div { class: "yv-promo-row",
                                            img {
                                                class: "yv-promo-icon",
                                                alt: "",
                                                width: "48",
                                                height: "48",
                                                src: APP_ICON,
                                            }
                                            p { class: "yv-promo-text",
                                                "Read the Bible, discover plans, and seek God every day."
                                            }
                                        }
                                        a { class: "yv-get-app", href: "#",
                                            onclick: move |evt| evt.prevent_default(),
                                            "Get the App"
                                        }
                                    }
                                }
                                div { class: "yv-menu-actions",
                                    button { class: "yv-menu-btn", r#type: "button", "Sign In" }
                                    button { class: "yv-menu-btn", r#type: "button", "Create Account" }
                                }
                                div { class: "yv-appearance-wrap",
                                    fieldset { class: "yv-appearance",
                                        legend { class: "sr-only", "Appearance" }
                                        label {
                                            input {
                                                r#type: "radio",
                                                name: "yv-appearance",
                                                value: "light",
                                                checked: !*dark.read(),
                                                onchange: move |_| dark.set(false),
                                            }
                                            span { dangerous_inner_html: icons::VOTD }
                                            "Light"
                                        }
                                        label {
                                            input {
                                                r#type: "radio",
                                                name: "yv-appearance",
                                                value: "dark",
                                                checked: *dark.read(),
                                                onchange: move |_| dark.set(true),
                                            }
                                            span { dangerous_inner_html: icons::MOON }
                                            "Dark"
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
