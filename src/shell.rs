//! The persistent app shell: left rail + top bar.
//!
//! Class strings are copied verbatim from the captured DOM. They are the
//! contract with the vendored stylesheet: change them and the pixel diff
//! will fail, which is exactly what we want.

use dioxus::prelude::*;

use crate::icons;
use crate::search_panel::SearchPanel;
use crate::Screen;

const NAV_ACTIVE: &str = "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 px-3 py-2 text-13 font-medium no-underline bg-utility-active-selected text-primary rail-collapsed:flex-col rail-collapsed:justify-center rail-collapsed:gap-1 rail-collapsed:px-0 rail-collapsed:text-11";
const NAV_IDLE: &str = "flex min-h-10 w-full shrink-0 items-center gap-3 rounded-12 px-3 py-2 text-13 font-medium no-underline text-secondary hover:bg-utility-active-selected hover:text-primary rail-collapsed:flex-col rail-collapsed:justify-center rail-collapsed:gap-1 rail-collapsed:px-0 rail-collapsed:text-11";

// Reader top-bar controls, copied verbatim from the live reader header.
const VERSION_BTN: &str = "flex h-8 items-center justify-center whitespace-nowrap rounded-[9999px] border-small border-solid border-gray-15 px-4 text-12 font-bold text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40";
const TOP_ICON_BTN: &str = "flex size-8 shrink-0 items-center justify-center rounded-[9999px] no-underline border-small border-solid border-gray-15 text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40";
const POPOVER: &str = "z-popover flex flex-col overflow-hidden rounded-8 bg-surface-elevated-primary shadow-light-4 transition duration-100 ease-out data-[closed]:scale-95 data-[closed]:opacity-0 motion-reduce:transition-none dark:shadow-dark-4";
const MENU_LINK: &str = "flex w-full items-center gap-4 rounded-16 px-4 py-3 text-start text-16 text-primary no-underline hover:bg-surface-elevated-secondary focus-visible:bg-surface-elevated-secondary";

/// App icon used by the account menu's "get the app" card (live site: en.png).
const APP_ICON: Asset = asset!("/assets/img/en.62403716.png");

#[component]
pub fn Shell(
    screen: Signal<Screen>,
    dark: Signal<bool>,
    fixture: Signal<bool>,
    yv_version: Signal<Option<u32>>,
    yv_label: Signal<String>,
    yv_key_ready: Signal<bool>,
    book: Signal<String>,
    number: Signal<u16>,
    books_open: Signal<bool>,
    search: Signal<Option<String>>,
    results_query: Signal<String>,
    rail_collapsed: Signal<bool>,
    account_open: Signal<bool>,
    account_closing: Signal<bool>,
    version_open: Signal<bool>,
    version_closing: Signal<bool>,
    version_query: Signal<String>,
    more_open: Signal<bool>,
    more_closing: Signal<bool>,
    audio_open: Signal<bool>,
    companion_open: Signal<bool>,
    focus_mode: Signal<bool>,
    shortcuts_open: Signal<bool>,
    reader_settings_open: Signal<bool>,
    account: Signal<crate::account::AccountState>,
    on_sign_in: EventHandler<()>,
    on_sign_out: EventHandler<()>,
    on_sync: EventHandler<()>,
    children: Element,
) -> Element {
    rsx! {
        div { class: "grid min-h-screen grid-cols-1 motion-reduce:transition-none lg:grid-cols-[var(--rail-w)_minmax(0,1fr)] lg:transition-[grid-template-columns] lg:duration-200 reader-focus-mode:grid-cols-1",
            Rail { screen, rail_collapsed }
            div { class: "group/shell flex min-w-0 flex-col pbe-[calc(var(--tabbar-h)+var(--audio-bar-h))]",
                TopBar {
                    screen, fixture, yv_label, book, number, books_open, search, results_query, dark,
                    account_open, account_closing, version_open, version_closing, version_query,
                    more_open, more_closing, audio_open, companion_open, focus_mode,
                    reader_settings_open, shortcuts_open, account,
                    on_sign_in, on_sign_out, on_sync,
                }
                main { class: "flex-1 outline-hidden", id: "main", tabindex: "-1",
                    {children}
                }
                if *screen.read() == Screen::Reader {
                    if *version_open.read() || *version_closing.read() {
                        VersionPanel { version_open, version_closing, version_query, fixture, yv_version, yv_label, yv_key_ready }
                    }
                    if *more_open.read() || *more_closing.read() {
                        MoreMenu {
                            more_open, more_closing, focus_mode, reader_settings_open,
                            shortcuts_open,
                        }
                    }
                    if *companion_open.read() {
                        CompanionPanel { companion_open, book, number }
                    }
                    if *audio_open.read() {
                        AudioBar { audio_open }
                    }
                }
                if *shortcuts_open.read() {
                    ShortcutsDialog { shortcuts_open }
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

/// Start the exit animation, then unmount on `animationend` in the panel.
fn close_panel(mut open: Signal<bool>, mut closing: Signal<bool>) {
    if *open.read() {
        closing.set(true);
        open.set(false);
    }
}

#[component]
fn TopBar(
    screen: Signal<Screen>,
    fixture: Signal<bool>,
    yv_label: Signal<String>,
    book: Signal<String>,
    number: Signal<u16>,
    books_open: Signal<bool>,
    search: Signal<Option<String>>,
    results_query: Signal<String>,
    dark: Signal<bool>,
    account_open: Signal<bool>,
    account_closing: Signal<bool>,
    version_open: Signal<bool>,
    version_closing: Signal<bool>,
    version_query: Signal<String>,
    more_open: Signal<bool>,
    more_closing: Signal<bool>,
    audio_open: Signal<bool>,
    companion_open: Signal<bool>,
    focus_mode: Signal<bool>,
    reader_settings_open: Signal<bool>,
    shortcuts_open: Signal<bool>,
    account: Signal<crate::account::AccountState>,
    on_sign_in: EventHandler<()>,
    on_sign_out: EventHandler<()>,
    on_sync: EventHandler<()>,
) -> Element {

    // `account_closing` is set by whichever handler closes the menu (avatar,
    // click-outside or Escape) *before* `account_open` flips, so the panel is
    // still in the DOM to play the exit animation. `onanimationend` unmounts it.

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

    // Sign-in/sync state for the account menu. Fixture frames render the
    // captured static buttons below, byte-identical to the live DOM.
    let acct = account.read().clone();
    let is_fixture = *fixture.read();
    let acct_name = acct
        .user_name
        .clone()
        .or_else(|| acct.user_email.clone())
        .unwrap_or_else(|| "Signed in".to_string());
    let synced_label = acct
        .last_synced_at
        .map(|ts| crate::account::fmt_hhmm_utc(ts));

    // Fixture frames show the captured "NIV" label; live frames show the
    // currently selected translation ("WEB" offline, else the Platform
    // abbreviation stored in `yv_label`).
    let version_label = if *fixture.read() {
        "NIV".to_string()
    } else {
        yv_label.read().clone()
    };

    // Live reader: the idle search field holds the current reference. Fixture
    // shots must stay byte-identical to the captured (empty) field.
    let reference = if *fixture.read() || *screen.read() != Screen::Reader {
        String::new()
    } else {
        let title = bible_store::book_title(&book.read()).unwrap_or("Bible");
        format!("{title} {}", number.read())
    };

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
                                        value: reference,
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
                if *screen.read() == Screen::Reader {
                    // Version, audio and the focus-mode exit button survive focus mode;
                    // companion and More are hidden by the `reader-focus-mode:hidden` rule.
                    div { class: "flex items-center gap-2 empty:hidden",
                        div { class: "relative",
                            button {
                                class: VERSION_BTN,
                                r#type: "button",
                                "aria-description": "Bible Versions",
                                aria_expanded: if *version_open.read() { "true" } else { "false" },
                                onclick: move |_| {
                                    if *version_open.read() { close_panel(version_open, version_closing); }
                                    else { version_closing.set(false); version_open.set(true); }
                                },
                                div { "{version_label}" }
                            }
                        }
                        button {
                            class: if *audio_open.read() {
                                format!("{TOP_ICON_BTN} bg-button-filled-on-canvas-fill")
                            } else { TOP_ICON_BTN.to_owned() },
                            r#type: "button",
                            aria_label: "Audio player",
                            aria_pressed: if *audio_open.read() { "true" } else { "false" },
                            onclick: move |_| {
                                let next = !*audio_open.read();
                                audio_open.set(next);
                            },
                            span { class: "flex shrink-0 *:size-full size-[18px]", dangerous_inner_html: icons::AUDIO }
                        }
                        div { class: "reader-focus-mode:hidden",
                            button {
                                class: if *companion_open.read() {
                                    format!("{TOP_ICON_BTN} bg-button-filled-on-canvas-fill")
                                } else { TOP_ICON_BTN.to_owned() },
                                r#type: "button",
                                aria_label: "Companion",
                                aria_controls: "reader-companion-panel",
                                aria_expanded: if *companion_open.read() { "true" } else { "false" },
                                aria_keyshortcuts: "C",
                                onclick: move |_| {
                                    let next = !*companion_open.read();
                                    companion_open.set(next);
                                },
                                span { class: "flex shrink-0 *:size-full size-[18px]", dangerous_inner_html: icons::COMPANION }
                            }
                        }
                        div { class: "reader-focus-mode:hidden",
                            button {
                                class: TOP_ICON_BTN,
                                r#type: "button",
                                aria_label: "More",
                                aria_expanded: if *more_open.read() { "true" } else { "false" },
                                onclick: move |_| {
                                    if *more_open.read() { close_panel(more_open, more_closing); }
                                    else { more_closing.set(false); more_open.set(true); }
                                },
                                span { class: "flex shrink-0 *:size-full size-[18px]", dangerous_inner_html: icons::MORE }
                            }
                        }
                        if *focus_mode.read() {
                            button {
                                class: TOP_ICON_BTN,
                                r#type: "button",
                                aria_label: "Exit full screen",
                                aria_keyshortcuts: "f",
                                onclick: move |_| focus_mode.set(false),
                                span { class: "flex shrink-0 *:size-full size-[18px]", dangerous_inner_html: icons::FULLSCREEN }
                            }
                        }
                    }
                }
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
                                onanimationend: move |_| {
                                    if *account_closing.read() {
                                        account_closing.set(false);
                                    }
                                },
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
                                if is_fixture {
                                    div { class: "yv-menu-actions",
                                        button { class: "yv-menu-btn", r#type: "button", "Sign In" }
                                        button { class: "yv-menu-btn", r#type: "button", "Create Account" }
                                    }
                                } else if acct.status == crate::account::AccountStatus::SigningIn {
                                    div { class: "yv-menu-actions",
                                        button { class: "yv-menu-btn", r#type: "button", disabled: true, "Waiting for browser sign-in…" }
                                    }
                                    p { class: "yv-account-note",
                                        "Complete sign-in in your browser. It opens login.youversion.com and returns here automatically (times out after 5 minutes)."
                                    }
                                } else if acct.status == crate::account::AccountStatus::SignedIn {
                                    div { class: "yv-menu-actions",
                                        div { class: "yv-account-user", "{acct_name}" }
                                        button { class: "yv-menu-btn", r#type: "button",
                                            disabled: acct.busy,
                                            onclick: move |_| on_sync.call(()),
                                            if acct.busy { "Syncing…" } else { "Sync Now" }
                                        }
                                        button { class: "yv-menu-btn", r#type: "button",
                                            onclick: move |_| on_sign_out.call(()),
                                            "Sign Out"
                                        }
                                    }
                                    if let Some(t) = synced_label.clone() {
                                        p { class: "yv-account-note", "Last synced {t} UTC. Highlights and notes sync with your YouVersion account." }
                                    }
                                    p { class: "yv-account-note",
                                        "Bookmarks and reading plans can't sync: YouVersion's API doesn't support them."
                                    }
                                } else {
                                    div { class: "yv-menu-actions",
                                        button { class: "yv-menu-btn", r#type: "button",
                                            onclick: move |_| on_sign_in.call(()),
                                            "Sign In"
                                        }
                                        button { class: "yv-menu-btn", r#type: "button",
                                            onclick: move |_| on_sign_in.call(()),
                                            "Create Account"
                                        }
                                    }
                                    if !acct.has_app_key {
                                        p { class: "yv-account-note",
                                            "Sign-in needs a YouVersion Platform app: register at platform.youversion.com, add callback http://localhost:8765/callback, then put your App Key in ~/.config/bible-app/youversion-app-key."
                                        }
                                    }
                                }
                                if !is_fixture {
                                    if let Some(err) = acct.error.clone() {
                                        p { class: "yv-account-error", "{err}" }
                                    }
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

// ---------------------------------------------------------------------------
// Reader top-bar panels. Class strings and copy follow the live DOM captured
// on 2026-11-29; only the offline translation list is shortened.
// ---------------------------------------------------------------------------

#[component]
fn VersionPanel(
    version_open: Signal<bool>,
    version_closing: Signal<bool>,
    version_query: Signal<String>,
    fixture: Signal<bool>,
    yv_version: Signal<Option<u32>>,
    yv_label: Signal<String>,
    yv_key_ready: Signal<bool>,
) -> Element {
    let closing = *version_closing.read();
    let class = if closing {
        format!("{POPOVER} yv-panel-closing fixed end-6 top-[60px] w-[90vw] max-h-[70vh] md:w-container-sm")
    } else {
        format!("{POPOVER} yv-panel-in fixed end-6 top-[60px] w-[90vw] max-h-[70vh] md:w-container-sm")
    };
    let query = version_query.read().clone();
    let is_fixture = *fixture.read();

    // Fixture frames render the captured static list and never touch the
    // network, so pixel verification stays byte-identical. Live frames list
    // exactly the versions this App Key is licensed for.
    let mut live_versions = use_resource::<Result<Vec<bible_api::BibleMeta>, String>, _>(move || async move {
        if *fixture.read() {
            return Ok(Vec::new());
        }
        if !*yv_key_ready.read() {
            return Err("No YouVersion App Key configured.".to_string());
        }
        let Some(client) = bible_api::shared_client() else {
            return Err("No YouVersion App Key configured.".to_string());
        };
        client.list_bibles("en").await.map_err(|e| e.to_string())
    });
    let live_snapshot: Option<Result<Vec<bible_api::BibleMeta>, String>> =
        match &*live_versions.read_unchecked() {
            Some(v) => Some(v.clone()),
            None => None,
        };
    let versions_loading = live_snapshot.is_none() && !is_fixture;
    let versions_error: Option<String> = match &live_snapshot {
        Some(Err(e)) if !is_fixture => Some(e.clone()),
        _ => None,
    };
    let live_filtered: Vec<bible_api::BibleMeta> = match &live_snapshot {
        Some(Ok(list)) => list
            .iter()
            .filter(|m| {
                query.is_empty()
                    || m.abbreviation.to_lowercase().contains(&query.to_lowercase())
                    || m.title.to_lowercase().contains(&query.to_lowercase())
            })
            .cloned()
            .collect(),
        _ => Vec::new(),
    };
    let selected_version = *yv_version.read();
    let _ = &mut live_versions;

    // Captured list, fixture frames only (unchanged from the live-site DOM).
    let versions = [
        ("NIV", "New International Version"),
        ("WEB", "World English Bible"),
        ("ESV", "English Standard Version"),
        ("KJV", "King James Version"),
    ];
    let filtered: Vec<_> = versions
        .iter()
        .filter(|(abbr, name)| {
            query.is_empty()
                || abbr.to_lowercase().contains(&query.to_lowercase())
                || name.to_lowercase().contains(&query.to_lowercase())
        })
        .copied()
        .collect();

    rsx! {
        div { class: "fixed inset-0 z-overlay", aria_hidden: "true",
            onclick: move |_| close_panel(version_open, version_closing),
        }
        div {
            class,
            style: "position:fixed;top:60px;right:24px;width:600px;max-width:calc(100vw - 48px);max-height:70vh;overflow:auto;",
            tabindex: "-1",
            "data-anchor": "bottom start",
            onanimationend: move |_| {
                if *version_closing.read() { version_closing.set(false); }
            },
            div { class: "bg-surface-elevated-primary px-2 py-2",
                div { class: "grid grid-cols-[1fr_auto_1fr] justify-center",
                    p { class: "col-start-2 text-tertiary dark:text-secondary", "Version" }
                    div { class: "ms-auto cursor-pointer text-13 text-tertiary uppercase dark:text-secondary",
                        onclick: move |_| close_panel(version_open, version_closing),
                        "Cancel"
                    }
                }
                input {
                    class: "mbs-2 w-full px-1 dark:bg-canvas-dark dark:text-primary dark:placeholder:text-secondary",
                    r#type: "text",
                    autofocus: true,
                    placeholder: "Filter Versions...",
                    value: query.clone(),
                    oninput: move |e| version_query.set(e.value()),
                }
            }
            div { class: "overflow-y-auto",
                div { class: "flex items-center justify-between px-4 py-2",
                    div {
                        p { class: "mbe-0 text-13 text-tertiary dark:text-secondary", "Bible Language" }
                        p { class: "text-13 text-primary", "English" }
                    }
                    button { class: "text-13 text-expressive-blue-30", r#type: "button", "Change Language" }
                }
                hr { class: "text-grayscale-gray-10 dark:text-grayscale-gray-40" }
                ul {
                    if is_fixture {
                        for (abbr, name) in filtered {
                            li {
                                button {
                                    class: "flex w-full hover:bg-blue-10 dark:hover:bg-gray-40 hover:text-expressive-blue-30 dark:hover:text-primary text-primary items-center justify-between mx-0.5 p-4 text-start",
                                    r#type: "button",
                                    onclick: move |_| close_panel(version_open, version_closing),
                                    span { "{name}" }
                                    span { class: "text-12 font-bold text-tertiary", "{abbr}" }
                                }
                            }
                        }
                    } else {
                        li {
                            button {
                                class: "flex w-full hover:bg-blue-10 dark:hover:bg-gray-40 hover:text-expressive-blue-30 dark:hover:text-primary text-primary items-center justify-between mx-0.5 p-4 text-start",
                                r#type: "button",
                                onclick: move |_| {
                                    yv_version.set(None);
                                    yv_label.set("WEB".to_string());
                                    close_panel(version_open, version_closing);
                                },
                                span { "World English Bible (offline)" }
                                span { class: "text-12 font-bold text-tertiary",
                                    if selected_version.is_none() { "WEB ✓" } else { "WEB" }
                                }
                            }
                        }
                        if versions_loading {
                            li {
                                p { class: "px-4 py-2 text-13 text-tertiary", "Loading versions…" }
                            }
                        }
                        if let Some(err) = versions_error.clone() {
                            li {
                                div { class: "px-4 py-2",
                                    p { class: "text-13 text-primary", "{err}" }
                                    p { class: "text-13 text-tertiary",
                                        "Register at platform.youversion.com, then set YVP_APP_KEY or ~/.config/bible-app/youversion-app-key and reopen this panel."
                                    }
                                }
                            }
                        }
                        for meta in live_filtered.iter() {
                            {
                                let meta_id = meta.id;
                                let name = if meta.title.trim().is_empty() {
                                    meta.localized_title.clone().unwrap_or_else(|| meta.abbreviation.clone())
                                } else {
                                    meta.title.clone()
                                };
                                let abbr = meta.display_abbreviation().to_string();
                                let label = if abbr.is_empty() { name.clone() } else { abbr.clone() };
                                let is_current = selected_version == Some(meta_id);
                                rsx! {
                                    li {
                                        button {
                                            class: "flex w-full hover:bg-blue-10 dark:hover:bg-gray-40 hover:text-expressive-blue-30 dark:hover:text-primary text-primary items-center justify-between mx-0.5 p-4 text-start",
                                            r#type: "button",
                                            onclick: move |_| {
                                                yv_version.set(Some(meta_id));
                                                yv_label.set(label.clone());
                                                close_panel(version_open, version_closing);
                                            },
                                            span { "{name}" }
                                            span { class: "text-12 font-bold text-tertiary",
                                                if is_current { "{abbr} ✓" } else { "{abbr}" }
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

#[component]
fn MoreMenu(
    more_open: Signal<bool>,
    more_closing: Signal<bool>,
    focus_mode: Signal<bool>,
    reader_settings_open: Signal<bool>,
    shortcuts_open: Signal<bool>,
) -> Element {
    let closing = *more_closing.read();
    let class = format!(
        "z-popover fixed end-48 top-[60px] w-72 overflow-hidden rounded-24 bg-surface-elevated-primary p-2 shadow-light-4 transition duration-100 ease-out data-[closed]:scale-95 data-[closed]:opacity-0 motion-reduce:transition-none dark:shadow-dark-4{}",
        if closing { " yv-panel-closing" } else { " yv-panel-in" }
    );
    rsx! {
        div { class: "fixed inset-0 z-overlay", aria_hidden: "true",
            onclick: move |_| close_panel(more_open, more_closing),
        }
        div {
            class,
            style: "position:fixed;top:60px;right:192px;width:288px;max-width:calc(100vw - 24px);",
            tabindex: "-1",
            "data-anchor": "bottom end",
            onanimationend: move |_| {
                if *more_closing.read() { more_closing.set(false); }
            },
            ul { class: "flex flex-col",
                li {
                    a { class: MENU_LINK, href: "#",
                        onclick: move |e| {
                            e.prevent_default();
                            close_panel(more_open, more_closing);
                        },
                        span { dangerous_inner_html: icons::PARALLEL }
                        "Parallel"
                    }
                }
                li {
                    button { class: MENU_LINK, r#type: "button", aria_keyshortcuts: "F",
                        onclick: move |_| {
                            close_panel(more_open, more_closing);
                            focus_mode.set(true);
                        },
                        span { dangerous_inner_html: icons::FULLSCREEN }
                        "Full screen"
                    }
                }
                li {
                    button { class: MENU_LINK, r#type: "button",
                        onclick: move |_| {
                            close_panel(more_open, more_closing);
                            reader_settings_open.set(true);
                        },
                        span { class: "flex shrink-0 items-center justify-center size-6 text-16 font-bold", "A" }
                        "Settings"
                    }
                }
                li {
                    button { class: MENU_LINK, r#type: "button", aria_keyshortcuts: "?",
                        onclick: move |_| {
                            close_panel(more_open, more_closing);
                            shortcuts_open.set(true);
                        },
                        span { dangerous_inner_html: icons::KEYBOARD }
                        "Keyboard shortcuts"
                    }
                }
            }
        }
    }
}

#[component]
fn CompanionPanel(
    companion_open: Signal<bool>,
    book: Signal<String>,
    number: Signal<u16>,
) -> Element {
    // Explore is the captured default (fixture byte-identical); Notes lists
    // this chapter's locally stored notes (synced when signed in).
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
            class: "yv-companion-panel fixed end-10 top-[76px] bottom-[var(--audio-bar-h)] z-sticky flex w-[286px] flex-col rounded-16 bg-surface-elevated-primary p-4 shadow-light-2 dark:shadow-dark-4",
            id: "reader-companion-panel",
            style: "position:fixed;top:76px;right:40px;bottom:var(--audio-bar-h);width:286px;",
            tabindex: "-1",
            div { class: "flex h-10 shrink-0 items-center border-b-small border-solid border-subtle",
                button { class: if show_notes { "text-16 text-secondary" } else { "font-bold text-16 text-primary" },
                    r#type: "button",
                    onclick: move |_| notes_tab.set(false),
                    "Explore" }
                button { class: if show_notes { "ms-5 font-bold text-16 text-primary" } else { "ms-5 text-16 text-secondary" },
                    r#type: "button",
                    onclick: move |_| notes_tab.set(true),
                    "Notes" }
                button {
                    class: "ms-auto flex size-8 items-center justify-center rounded-full text-primary hover:bg-utility-active-selected",
                    r#type: "button", aria_label: "Close companion panel",
                    onclick: move |_| companion_open.set(false),
                    span { class: "flex shrink-0 *:size-full size-5", dangerous_inner_html: icons::CLOSE }
                }
            }
            div { class: "pbs-4",
                label { class: "flex h-10 items-center gap-2 rounded-[9999px] bg-surface-elevated-secondary px-4",
                    span { class: "flex shrink-0 *:size-full size-5 text-secondary", dangerous_inner_html: icons::SEARCH }
                    input { class: "min-w-0 flex-1 bg-transparent text-14 text-primary outline-hidden",
                        r#type: "search", placeholder: "Find verses containing..." }
                }
            }
            if show_notes {
                p { class: "pbs-2 text-11 font-medium uppercase text-tertiary", "Notes in this chapter" }
                if chapter_notes.is_empty() {
                    p { class: "pbs-2 text-14 text-secondary",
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
            } else {
                p { class: "pbs-2 text-11 font-medium uppercase text-tertiary", "Explanations, videos and more" }
                for label in ["About this Book", "About this Chapter", "Keep Exploring"] {
                    button { class: "flex w-full items-center justify-between rounded-8 px-1 py-3 text-start text-14 text-primary hover:bg-utility-active-selected",
                        r#type: "button", "{label}" }
                }
                p { class: "pbs-2 pt-4 text-11 font-medium uppercase text-tertiary", "Related passages" }
            }
        }
    }
}

#[component]
fn AudioBar(audio_open: Signal<bool>) -> Element {
    let mut playing = use_signal(|| true);
    rsx! {
        section {
            class: "yv-audio-bar fixed inset-x-0 bottom-0 z-sticky hidden border-t-small border-solid border-subtle bg-canvas md:block lg:ms-[var(--rail-w)]",
            aria_label: "Audio player",
            id: "reader-audio-bar",
            style: "position:fixed;left:0;right:0;bottom:0;",
            div { class: "mx-auto flex h-20 max-w-container-xl items-center justify-between gap-4 px-10 py-3",
                div { class: "flex w-46 shrink-0 items-center gap-2", dir: "ltr",
                    button { class: "relative inline-flex size-12 items-center justify-center rounded-full text-primary hover:bg-button-ghost-hovered-fill",
                        r#type: "button", aria_label: "Back 10 seconds",
                        span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::BACK_10 }
                    }
                    button { class: "relative inline-flex size-12 items-center justify-center rounded-full text-primary hover:bg-button-ghost-hovered-fill",
                        r#type: "button",
                        aria_label: if *playing.read() { "Pause" } else { "Play" },
                        onclick: move |_| {
                            let next = !*playing.read();
                            playing.set(next);
                        },
                        span { class: "flex shrink-0 *:size-full size-6",
                            dangerous_inner_html: if *playing.read() { icons::PAUSE } else { icons::PLAY }
                        }
                    }
                    button { class: "relative inline-flex size-12 items-center justify-center rounded-full text-primary hover:bg-button-ghost-hovered-fill",
                        r#type: "button", aria_label: "Forward 10 seconds",
                        span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::FORWARD_10 }
                    }
                }
                div { class: "flex min-w-0 flex-1 flex-col items-center gap-2",
                    div { class: "text-center text-13 font-bold text-primary", "The Listener's Bible®: NIV Edition" }
                    div { class: "text-center text-11 text-secondary", "Biblica" }
                    div { class: "flex w-full max-w-[600px] items-center gap-3",
                        span { class: "text-11 text-tertiary", "0:00" }
                        div { class: "h-1 min-w-0 flex-1 rounded-full bg-surface-elevated-secondary" }
                        span { class: "text-11 text-tertiary", "0:00" }
                    }
                }
                div { class: "flex w-46 shrink-0 items-center justify-end gap-2", dir: "ltr",
                    button { class: "rounded-full px-3 py-2 text-13 font-bold text-primary hover:bg-button-ghost-hovered-fill",
                        r#type: "button", aria_label: "Playback speed 1x", "1x" }
                    button { class: "relative inline-flex size-12 items-center justify-center rounded-full text-primary hover:bg-button-ghost-hovered-fill",
                        r#type: "button", aria_label: "Close audio player",
                        onclick: move |_| audio_open.set(false),
                        span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::CLOSE }
                    }
                }
            }
        }
    }
}

#[component]
fn ShortcutsDialog(shortcuts_open: Signal<bool>) -> Element {
    let rows_reader = [
        ("Next chapter", "→"),
        ("Previous chapter", "←"),
        ("Open book list", "b"),
        ("Enter or exit full screen", "f"),
        ("Open or close companion panel", "c"),
        ("Play or pause audio", "Space"),
    ];
    let rows_general = [
        ("Open search", "/"),
        ("Show keyboard shortcuts", "?"),
        ("Close search, book list, or full screen", "ESC"),
    ];
    rsx! {
        div { class: "fixed inset-0 z-overlay bg-[#121212bf] dark:bg-[#000000bf]", aria_hidden: "true",
            onclick: move |_| shortcuts_open.set(false),
        }
        dialog {
            class: "yv-shortcuts-dialog m-auto rounded-16 border-0 bg-surface-elevated-primary p-0 w-[min(800px,calc(100%-32px))] max-w-none",
            open: true,
            div { class: "relative p-6",
                button { class: "absolute end-4 top-4 inline-flex size-12 items-center justify-center rounded-full text-primary hover:bg-button-ghost-hovered-fill",
                    r#type: "button", aria_label: "Close",
                    onclick: move |_| shortcuts_open.set(false),
                    span { class: "flex shrink-0 *:size-full size-6", dangerous_inner_html: icons::CLOSE }
                }
                h2 { class: "font-bold text-20 md:text-25 leading-[1.2] pe-12 pbe-2 text-primary", "Keyboard shortcuts" }
                div { class: "pbs-4",
                    label { class: "flex w-full cursor-pointer flex-row items-center gap-4 rounded-16 bg-surface-elevated-secondary py-3 px-4",
                        span { class: "flex-1 text-13 font-medium text-tertiary", "Use keyboard shortcuts" }
                        input { class: "peer sr-only", r#type: "checkbox", checked: true }
                        span { class: "block h-8 w-16 rounded-[9999px] bg-switch-surface-active" }
                    }
                }
                div { class: "grid gap-6 pbs-6 md:grid-cols-2",
                    section { class: "flex flex-col gap-2",
                        h3 { class: "font-bold text-13 md:text-16 leading-default text-secondary", "Bible reader" }
                        dl { class: "flex flex-col",
                            for (label, key) in rows_reader {
                                div { class: "grid grid-cols-[minmax(0,1fr)_8rem] items-center gap-4 border-t-small border-solid border-subtle py-2",
                                    dt { class: "text-14 text-primary", "{label}" }
                                    dd { class: "font-mono text-14 whitespace-nowrap text-primary", "{key}" }
                                }
                            }
                        }
                    }
                    section { class: "flex flex-col gap-2",
                        h3 { class: "font-bold text-13 md:text-16 leading-default text-secondary", "General" }
                        dl { class: "flex flex-col",
                            for (label, key) in rows_general {
                                div { class: "grid grid-cols-[minmax(0,1fr)_8rem] items-center gap-4 border-t-small border-solid border-subtle py-2",
                                    dt { class: "text-14 text-primary", "{label}" }
                                    dd { class: "font-mono text-14 whitespace-nowrap text-primary", "{key}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
