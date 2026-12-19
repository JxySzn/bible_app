//! The landing home, re-based on the live bible.com DOM (captured 2026-12-19
//! by `tools/live_capture.py`). Every class string is copied from that DOM so
//! the vendored Tailwind stylesheet applies byte-for-byte.

use dioxus::prelude::*;

use crate::icons_home::{BOOK, CHEVRON_RIGHT, COMMENT, HEART, SHARE, SUN};
use crate::Screen;

const VOTD_BG: Asset = asset!("/assets/live/507cecb5625d8490.jpg");
const VERSE_BG: Asset = asset!("/assets/images/home/bg-verseAbout.svg");

const BTN_BRAND: &str = "relative inline-flex items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-12 gap-1 text-16 rounded-full ps-5 pe-6 bg-button-brand-fill text-everwhite hover:bg-button-brand-hovered-fill active:bg-button-brand-pressed-fill aria-disabled:bg-button-brand-disabled-fill aria-disabled:text-button-brand-disabled-text";
const BTN_STROKED: &str = "relative inline-flex items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-12 gap-1 text-16 rounded-full px-6 border-small border-solid border-button-stroked-contrast-stroke text-primary hover:bg-button-stroked-contrast-hovered-fill hover:text-inverted active:bg-button-stroked-contrast-pressed-fill active:text-inverted aria-disabled:border-button-stroked-contrast-disabled-stroke aria-disabled:bg-transparent aria-disabled:text-button-stroked-contrast-disabled-text";
const CHIP: &str = "relative items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-12 gap-1 text-16 rounded-full px-6 border-small border-solid active:bg-button-stroked-contrast-pressed-fill active:text-inverted aria-disabled:border-button-stroked-contrast-disabled-stroke aria-disabled:bg-transparent aria-disabled:text-button-stroked-contrast-disabled-text flex w-max border-grayscale-white text-everwhite hover:bg-grayscale-white/5 hover:text-everwhite md:flex md:h-12 md:px-6";
const STAT_ITEM: &str = "flex flex-col items-center gap-1 text-center whitespace-nowrap text-everwhite/73";
const STAT_VALUE: &str = "font-regular leading-default text-13 md:text-16";

const TOPICS: &[&str] = &[
    "Love", "Strength", "Healing", "Anxiety", "Hard Times", "Anger", "Life", "Faith",
    "Jesus", "God", "The Bible", "The Ten Commandments", "Loving God", "Friendship",
    "Death", "Family", "Marriage",
];

#[component]
pub fn Home(screen: Signal<Screen>) -> Element {
    rsx! {
        div { class: "px-6 md:px-10",
            div { class: "relative mx-auto mbe-20 flex w-full max-w-container-xl flex-col gap-4",
                section { class: "w-full",
                    div { class: "flex flex-col gap-4 md:grid md:grid-cols-12 md:items-end md:gap-x-6 md:py-10",
                        div { class: "flex min-w-0 flex-col justify-end gap-6 py-10 md:col-span-6 md:py-0 lg:col-span-7",
                            div { class: "flex flex-col gap-3",
                                h1 { class: "flex flex-col font-ivypresto-headline leading-comfy font-regular tracking-[-0.03em] wrap-break-word hyphens-auto",
                                    span { class: "text-39 italic", "The Holy" }
                                    span { class: "text-119", "Bible" }
                                }
                                h2 { class: "font-regular leading-default text-25 tracking-[-0.005em] md:text-25",
                                    "Read the Bible Online"
                                }
                            }
                            div { class: "flex flex-wrap gap-4",
                                a {
                                    class: BTN_BRAND,
                                    href: "#",
                                    onclick: move |evt| {
                                        evt.prevent_default();
                                        screen.set(Screen::Reader);
                                    },
                                    span {
                                        class: "flex shrink-0 *:size-full size-6",
                                        aria_hidden: "true",
                                        dangerous_inner_html: BOOK,
                                    }
                                    span { class: "", "Start Reading" }
                                }
                                a {
                                    class: BTN_STROKED,
                                    href: "#",
                                    onclick: move |evt| evt.prevent_default(),
                                    span { class: "", "Listen" }
                                }
                            }
                        }
                        div { class: "md:col-span-6 lg:col-span-5",
                            a {
                                class: "group/votd relative isolate flex flex-col overflow-hidden rounded-16 bg-surface-everblack text-everwhite no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast",
                                href: "#",
                                onclick: move |evt| evt.prevent_default(),
                                img {
                                    alt: "",
                                    fetchpriority: "high",
                                    loading: "eager",
                                    decoding: "async",
                                    "data-nimg": "fill",
                                    class: "-z-10 object-cover",
                                    style: "position:absolute;height:100%;width:100%;left:0;top:0;right:0;bottom:0;color:transparent",
                                    sizes: "(min-width: 62rem) 500px, (min-width: 40rem) 50vw, 100vw",
                                    src: VOTD_BG,
                                }
                                div {
                                    class: "absolute inset-0 -z-10 bg-[rgb(10_10_10/0.54)]",
                                    aria_hidden: "true",
                                }
                                div { class: "flex flex-col gap-12 p-6",
                                    div { class: "flex items-start gap-3",
                                        h2 { class: "font-bold text-16 md:text-20 leading-default flex-1 text-everwhite/73",
                                            "Verse of the Day"
                                        }
                                        span { dangerous_inner_html: SUN }
                                    }
                                    p { class: "font-bold text-31 leading-[1.15] tracking-[-0.004em] text-center text-shadow-(--shadow-light-2) md:text-31",
                                        "Isaiah 7:14"
                                    }
                                }
                                div { class: "flex min-h-24 items-center justify-between bg-linear-to-b from-surface-everblack/0 to-surface-everblack/80 p-6",
                                    span { class: "inline-flex min-h-12 items-center rounded-full bg-adaptive-gray-10-on-dark px-6 text-16 leading-default font-bold text-everwhite backdrop-blur-[25px] group-hover/votd:bg-surface-everwhite/20 group-active/votd:bg-adaptive-gray-5-on-dark",
                                        "Read"
                                    }
                                    ul { class: "contents", role: "list",
                                        li { class: STAT_ITEM,
                                            span { dangerous_inner_html: HEART }
                                            span { class: STAT_VALUE, aria_hidden: "true", "632K" }
                                            span { class: "sr-only", "Likes: 632K" }
                                        }
                                        li { class: STAT_ITEM,
                                            span { dangerous_inner_html: COMMENT }
                                            span { class: STAT_VALUE, aria_hidden: "true", "14.6K" }
                                            span { class: "sr-only", "Comments: 14.6K" }
                                        }
                                        li { class: STAT_ITEM,
                                            span { dangerous_inner_html: SHARE }
                                            span { class: STAT_VALUE, aria_hidden: "true", "186.9K" }
                                            span { class: "sr-only", "Shares: 186.9K" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div {
                    class: "min-h-[368px] w-full rounded-16 bg-canvas-dark bg-cover bg-right-top bg-no-repeat px-6 pbs-12 pbe-12 md:pbs-20 md:pbe-20",
                    style: format!("background-image:url({VERSE_BG})"),
                    h2 { class: "font-bold text-25 md:text-31 leading-[1.2] text-center text-everwhite",
                        "Bible Verses About..."
                    }
                    ul { class: "mx-auto mbs-8 flex max-w-container-md flex-wrap justify-center gap-2",
                        for topic in TOPICS {
                            li {
                                a { class: CHIP, href: "#",
                                    onclick: move |evt| evt.prevent_default(),
                                    span { class: "", "{topic}" }
                                }
                            }
                        }
                    }
                }
                // Top edge of the Videos card; only its first pixels are above the fold.
                div { class: "w-full rounded-16 bg-surface-primary",
                    div { class: "mx-auto w-full max-w-[1090px] px-6 pbs-16 pbe-16",
                        div { class: "mbe-4 flex items-center gap-3 pe-6",
                            h2 { class: "font-bold text-16 md:text-20 leading-default", "Videos" }
                        }
                    }
                }
            }
        }
    }
}
