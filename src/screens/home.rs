//! The landing home. Every class string is copied from the captured DOM so the
//! vendored Tailwind stylesheet applies byte-for-byte.

use dioxus::prelude::*;

use crate::Screen;

const HERO_256: Asset = asset!("/assets/img/image.b74ec57b.png");
const HERO_384: Asset = asset!("/assets/img/image.b1aa0987.png");
const HERO_640: Asset = asset!("/assets/img/image.6a4f3c41.png");
const HERO_750: Asset = asset!("/assets/img/image.9970e6c6.png");
const HERO_828: Asset = asset!("/assets/img/image.a10dd286.png");
const HERO_1080: Asset = asset!("/assets/img/image.fd24aa2f.png");
const HERO_1200: Asset = asset!("/assets/img/image.9907235e.png");
const HERO_1920: Asset = asset!("/assets/img/image.fe0813be.png");
const HERO_2048: Asset = asset!("/assets/img/image.b3487912.png");
const HERO_3840: Asset = asset!("/assets/img/image.7b666236.png");
const VERSE_BG: Asset = asset!("/assets/images/home/bg-verseAbout.png");

const BTN_FILLED: &str = "relative items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-12 gap-1 text-16 rounded-full px-6 bg-button-contrast-fill text-inverted hover:bg-button-contrast-hovered-fill active:bg-button-contrast-pressed-fill aria-disabled:bg-button-contrast-disabled-fill aria-disabled:text-button-contrast-disabled-text flex w-max";
const BTN_STROKED: &str = "relative items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-12 gap-1 text-16 rounded-full px-6 border-small border-solid border-button-stroked-contrast-stroke text-primary hover:bg-button-stroked-contrast-hovered-fill hover:text-inverted active:bg-button-stroked-contrast-pressed-fill active:text-inverted aria-disabled:border-button-stroked-contrast-disabled-stroke aria-disabled:bg-transparent aria-disabled:text-button-stroked-contrast-disabled-text flex w-max";
const CHIP: &str = "relative items-center justify-center text-center font-bold leading-default no-underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-contrast aria-disabled:cursor-default min-h-12 gap-1 text-16 rounded-full px-6 border-small border-solid active:bg-button-stroked-contrast-pressed-fill active:text-inverted aria-disabled:border-button-stroked-contrast-disabled-stroke aria-disabled:bg-transparent aria-disabled:text-button-stroked-contrast-disabled-text flex w-max border-grayscale-white text-everwhite hover:bg-grayscale-white/5 hover:text-everwhite md:flex md:h-12 md:px-6";

const TOPICS: &[&str] = &[
    "Love", "Strength", "Healing", "Anxiety", "Hard Times", "Anger", "Life", "Faith",
    "Jesus", "God", "The Bible", "The Ten Commandments", "Loving God", "Friendship",
    "Death", "Family", "Marriage",
];

fn hero_srcset() -> String {
    format!(
        "{s} 256w, {m} 384w, {l} 640w, {xl} 750w, {a} 828w, {b} 1080w, {c} 1200w, {d} 1920w, {e} 2048w, {f} 3840w",
        s = HERO_256, m = HERO_384, l = HERO_640, xl = HERO_750, a = HERO_828,
        b = HERO_1080, c = HERO_1200, d = HERO_1920, e = HERO_2048, f = HERO_3840,
    )
}

#[component]
pub fn Home(screen: Signal<Screen>) -> Element {
    rsx! {
        div { class: "px-6 md:px-10",
            div { class: "relative mx-auto mbe-20 flex w-full max-w-container-xl flex-col gap-4",
                section { class: "flex max-h-[325px] w-full flex-col items-center justify-start gap-4 overflow-visible md:max-h-[unset] md:flex-row md:items-center md:gap-0",
                    div { class: "md:my-32 md:flex-1 md:ps-[56px]",
                        h1 { class: "max-w-[298px] text-center font-ivypresto-headline text-48 leading-comfy font-regular md:max-w-[748px] md:text-start md:text-[72px]/[110%]",
                            "The "
                            span { class: "text-utility-brand-accent", "Holy Bible." }
                            " For "
                            i { class: "italic", "Everyone." }
                            " 100% Free."
                        }
                    }
                    img {
                        alt: "",
                        width: "434",
                        height: "424",
                        decoding: "async",
                        class: "h-auto max-h-[209px] min-h-[185px] w-auto max-w-full md:h-[clamp(209px,25.75vw_+_44px,415px)] md:max-h-[unset] md:w-auto md:object-contain",
                        style: "color:transparent",
                        sizes: "(max-width: 767px) 178px, 33vw",
                        srcset: hero_srcset(),
                        src: HERO_3840,
                    }
                }
                div { class: "flex w-full flex-col gap-4 bg-canvas text-center md:flex-row md:text-left",
                    div { class: "flex-1 flex-col rounded-24 bg-surface-primary px-6 py-12 md:rounded-16 md:px-16 md:py-16",
                        h2 { class: "font-bold text-25 md:text-31 leading-[1.2]", "Read the Bible Online" }
                        p { class: "font-regular leading-loose text-16 md:text-20 mbs-4 mbe-4",
                            "Trusted translations, in your language."
                        }
                        div { class: "flex justify-center gap-6 md:justify-start",
                            a { class: BTN_FILLED, href: "#",
                                onclick: move |evt| {
                                    evt.prevent_default();
                                    screen.set(Screen::Reader);
                                },
                                span { "Start Reading" }
                            }
                            a { class: BTN_STROKED, href: "#",
                                onclick: move |evt| evt.prevent_default(),
                                span { "Listen" }
                            }
                        }
                    }
                    div { class: "flex-1 flex-col rounded-24 bg-surface-primary px-6 py-12 md:rounded-16 md:px-16 md:py-16",
                        h2 { class: "font-bold text-25 md:text-31 leading-[1.2]", "Today's Bible Verse" }
                        p { class: "font-regular leading-loose text-16 md:text-20 mbs-4 mbe-4",
                            "Encouragement from Scripture. For you."
                        }
                        a { class: format!("mx-auto flex w-max font-aktiv-grotesk md:mx-0 {BTN_FILLED}"), href: "#",
                            onclick: move |evt| {
                                evt.prevent_default();
                                screen.set(Screen::Reader);
                            },
                            span { "Read Now" }
                        }
                    }
                }
                div { class: "min-h-[368px] w-full rounded-16 bg-cover bg-right-top bg-no-repeat px-6 pbs-12 pbe-12 md:pbs-20 md:pbe-20",
                    style: format!("background-image:url({VERSE_BG})"),
                    h2 { class: "font-bold text-25 md:text-31 leading-[1.2] text-center text-everwhite",
                        "Bible Verses About..."
                    }
                    ul { class: "mx-auto mbs-8 flex max-w-container-md flex-wrap justify-center gap-2",
                        for topic in TOPICS {
                            li {
                                a { class: CHIP, href: "#",
                                    onclick: move |evt| evt.prevent_default(),
                                    span { "{topic}" }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
