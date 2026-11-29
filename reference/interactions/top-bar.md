# Reader top bar — live observation (2026-11-29)

Observed in the user's Chrome at 1314×657, dark mode, `bible.com/bible/111/GEN.1.NIV`.
All class strings below are copied from the returned DOM; they are the contract
with the vendored Tailwind bundle used by `src/shell.rs`.

## Header

```html
<header class="relative z-sticky flex h-topbar w-full items-center gap-4 overflow-visible px-6 md:px-10 lg:sticky lg:top-0 over-dark:text-everwhite over-light:text-everblack">
```

Left, inside `div.relative.hidden.min-w-0.flex-1.items-center.justify-center.gap-2.md:flex.lg:justify-start`:

- `search` wrapping a form; idle input `value="Genesis 1"` on the reader,
  `aria-keyshortcuts="/"`, `maxlength="100"`, placeholder
  `Search verses, topics, and questions...`. Focusing opens a panel with a
  `Genesis` heading, chapter chips 1–50 (current chapter selected) and a
  `View all results for “Genesis 1”` pill.
- `a[aria-label="Bible Books"]`, `aria-haspopup="dialog"`, `aria-keyshortcuts="B"`,
  `size-8`, border `border-gray-15` / `dark:border-gray-40`.

Right, inside `div.relative.hidden.shrink-0.items-center.gap-2.lg:flex`:

| Control | Class / state |
|---|---|
| Version pill | `flex h-8 items-center justify-center whitespace-nowrap rounded-[9999px] border-small border-solid border-gray-15 px-4 text-12 font-bold text-primary hover:bg-gray-10 dark:border-gray-40 dark:hover:bg-gray-40`, `aria-description="Bible Versions"` (shows `NIV`) |
| Audio | `flex size-8 shrink-0 items-center justify-center rounded-[9999px] no-underline border-small border-solid border-gray-15 ...`, `aria-pressed`, `data-reader-audio-toggle`; toggling highlights the button and reveals `#reader-audio-bar` |
| Companion | Same icon-button class, `aria-label="Companion"`, `aria-keyshortcuts="C"`, `aria-controls=…panel`, `aria-expanded`; tooltip `Companion` |
| More | Same icon-button class, `aria-label="More"`, `aria-expanded`; menu items Parallel, Full screen (`f`), Settings, Keyboard shortcuts (`?`) |
| Get the app | `min-h-8 gap-0.5 px-4 text-12 ... rounded-16 reader-focus-mode:hidden` |
| Account | `flex size-10 ...` with `data-testid="blankAvatar"` |

## Version popover

```
z-popover flex max-h-[70vh] w-[90vw] flex-col overflow-hidden rounded-8
bg-surface-elevated-primary shadow-light-4 transition duration-100 ease-out
[--anchor-max-height:70vh] data-[closed]:scale-95 data-[closed]:opacity-0
motion-reduce:transition-none md:w-container-sm dark:shadow-dark-4
```

Anchored `data-anchor="bottom start"`. Header row: centred `Version`, right
`CANCEL`, then autofocused `Filter Versions...` input. Next row:
`Bible Language / English` and blue `Change Language`. `hr`, then a scrollable
list of `a` items `flex hover:bg-blue-10 dark:hover:bg-gray-40 ... mx-0.5 p-4`.

## More menu

```
z-popover overflow-hidden rounded-24 bg-surface-elevated-primary shadow-light-4
transition duration-100 ease-out data-[closed]:scale-95 data-[closed]:opacity-0
motion-reduce:transition-none dark:shadow-dark-4
```

Anchored `data-anchor="bottom end"`. Each row:
`flex w-full items-center gap-4 rounded-16 px-4 py-3 text-start text-16 text-primary no-underline hover:bg-surface-elevated-secondary`.

## Audio bar

`#reader-audio-bar`:
`hidden border-t-small border-solid border-subtle bg-canvas md:block lg:ms-[var(--rail-w)]`,
inner `mx-auto flex h-20 max-w-container-xl items-center justify-between gap-4 px-10 py-3`.
Controls: Back 10 seconds, Pause, Forward 10 seconds (all `size-12` ghost
buttons), centred program title and `0:00` scrubber, playback speed `1x`,
Close audio player.

## Companion panel

Right-side `aside` with Explore / Notes tabs, `Find verses containing...` search,
`EXPLANATIONS, VIDEOS AND MORE` and `RELATED PASSAGES` sections. Its width is
driven by `--companion-w`, set by `:root:has([data-companion-panel])` in the
vendored stylesheet. Closing reflows the chapter column back to centre.

## Full screen

`data-reader-focus-mode` activates `reader-focus-mode:*` variants: the rail is
hidden, the grid becomes one column, Get the app / account / companion / More
hide; Version, Audio and an exit-full-screen control remain.

## Keyboard shortcuts dialog

`<dialog open class="m-auto rounded-16 border-0 bg-surface-elevated-primary p-0 backdrop:bg-[#121212bf] dark:backdrop:bg-[#000000bf] w-[min(800px,calc(100%-32px))] max-w-none">`.
Title `Keyboard shortcuts`, a `Use keyboard shortcuts` switch, then two
columns:

- Bible reader: Next chapter `→`, Previous chapter `←`, Open book list `b`,
  Enter or exit full screen `f`, Open or close companion panel `c`,
  Play or pause audio `Space`.
- General: Open search `/`, Show keyboard shortcuts `?`,
  Close search, book list, or full screen `ESC`.
