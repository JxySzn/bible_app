# Packaging for Arch / AUR

## Before you publish

The repository vendors CSS, icons and artwork captured from bible.com, plus
Wayback HTML fixtures. Inter and Source Serif 4 are OFL-licensed and the WEB
scripture text is public domain, but **the site's own design assets are not
known to be freely redistributable**. Get permission or replace them before
submitting to the AUR, and set `license=` accordingly.

## Test the package locally

```sh
cd packaging
makepkg -si
```

`PKGBUILD` builds with `dx build --platform desktop --release`. The Dioxus CLI
is installed into `$srcdir/dx-root` during `prepare()` because manganis needs
it as the asset linker. Runtime dependencies are `gtk3`, `webkit2gtk-4.1`,
`xdotool` and `hicolor-icon-theme`.

## Publish to the AUR

1. Create an account at https://aur.archlinux.org and add your SSH key.
2. Confirm the inferred maintainer and repo URL in `PKGBUILD`. They currently
   point at `jxyszn` / `github.com/jxyszn/bible_app` and must be corrected if
   the package is published from a different account. `sha256sums` is still
   `SKIP`; replace it with the checksum of the release tarball before signing.
3. Push a git tag `v0.1.0` to the repository so the `source=` URL resolves.
4. Clone your AUR package repo:
   `git clone ssh://aur@aur.archlinux.org/bible-app.git`
5. Copy `PKGBUILD`, `bible-app.desktop` and `bible-app.svg` into it.
6. Generate metadata: `makepkg --printsrcinfo > .SRCINFO`
7. Verify: `makepkg -si` and launch `bible-app` from the app menu.
8. Commit and push: `git add PKGBUILD .SRCINFO *.desktop *.svg && git commit -m 'Initial release' && git push`

AUR does not host binaries — the package builds from the GitHub source tag on
each user's machine. If you prefer to ship a prebuilt binary, publish a tarball
as a GitHub Release and change `source=` to that URL with a real checksum, then
install the binary directly in `package()`.
