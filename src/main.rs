mod icons;
mod screens;
mod shell;

use dioxus::prelude::*;
use screens::{home::Home, reader::Reader};

const HOME_CSS: Asset = asset!("/assets/css/site.css");
const READER_PAGE_CSS: Asset = asset!("/assets/css/reader-page.css");
const READER_MODULE_CSS: Asset = asset!("/assets/css/reader-module.css");
const FONTS_CSS: Asset = asset!("/assets/css/fonts-local.css");

/// Top-level screens. v1 is deliberately small: the shell, the landing home
/// and the chapter reader.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Home,
    Reader,
}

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
    // A search result asks the reader to open a chapter.
    let jump = use_signal(|| None::<(String, u16)>);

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

    rsx! {
        document::Stylesheet { href: FONTS_CSS }
        {
            match *screen.read() {
                Screen::Home => rsx! {
                    link { rel: "stylesheet", href: HOME_CSS }
                },
                Screen::Reader => rsx! {
                    link { rel: "stylesheet", href: READER_PAGE_CSS }
                    link { rel: "stylesheet", href: READER_MODULE_CSS }
                },
            }
        }
        div {
            class: if *dark.read() { "dark" } else { "" },
            "data-mode": if *dark.read() { "dark" } else { "light" },
            div { class: "bg-canvas text-primary min-h-screen",
                shell::Shell { screen, dark, jump,
                    match *screen.read() {
                        Screen::Home => rsx! { Home { screen } },
                        Screen::Reader => rsx! { Reader { screen, fixture, jump } },
                    }
                }
            }
        }
    }
}
