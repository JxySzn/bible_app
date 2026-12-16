# Agent instructions — bible_app

## Always update the locally installed app after code changes

This PC runs a **user-local** install, not the AUR package. Canonical layout:

- `~/.local/share/bible-app/bible-app` — release binary (Dioxus bundle)
- `~/.local/share/bible-app/assets/` — bundled web assets
- `~/.local/bin/bible-app` — symlink to the binary (the `bible-app` command)
- `~/.local/share/applications/bible-app.desktop`, `~/.local/share/icons/hicolor/scalable/apps/bible-app.svg`

After any change that affects the shipped app (code, assets, packaging
metadata), update the installed copy before finishing:

```sh
cargo test --workspace          # gates first; fix failures before installing
./scripts/install-local.sh      # = `just update-local`
```

`scripts/install-local.sh` runs `dx build --platform desktop --release`,
backs up the previous binary+assets to
`~/.local/share/bible-app/.backup-<timestamp>/`, atomically swaps in the new
binary, syncs `assets/`, and refreshes the symlink, desktop entry, and icon.

Rules:

- **Never** delete or overwrite the WebKit app-data dirs next to the binary
  (`storage/`, `mediakeys/`, `hsts-storage.sqlite`) — the script only ever
  replaces `bible-app` and `assets/`.
- Do **not** use `makepkg -si` for day-to-day updates: `packaging/PKGBUILD`
  is the AUR path (system `/usr` install, needs a release tag + real
  checksum). The script above is the local-update path.
- `BIBLE_APP_SKIP_BUILD=1 ./scripts/install-local.sh` reinstalls the last
  release build without rebuilding (e.g. after verifying a build already).
- Verify the result: `test -x ~/.local/bin/bible-app` and the `.desktop`
  file's `Exec=` line points at it. Do not launch the GUI unless asked.

## Dev loop and verification gates

- Dev server: `dx serve --platform desktop` (or `just run`).
- Tests: `cargo test --workspace` must pass before installing.
- Pixel harness (`just shots`, `scripts/capture_app.sh`, ≤0.05% diff) is
  hermetic: fixture frames must never touch the network. Keep the
  `BIBLE_FIXTURE`/fixture short-circuits in `src/main.rs`, `src/screens/`,
  and `src/shell.rs` intact when touching live/API code paths.

## Secrets (YouVersion Platform API)

- The App Key comes from the `YVP_APP_KEY` environment variable or
  `~/.config/bible-app/youversion-app-key`. **Never** commit it, print it,
  embed it in the binary/package, or add it to `packaging/PKGBUILD`.
- Licensed Bible text is cached in-memory only, per `Cache-Control` —
  never persist it to disk or bundle it (see `crates/bible-api`).

## Repo layout (short version)

See `README.md` for the full layout. Offline WEB SQLite lives in
`crates/bible-store` (embedded `data/bibles.sqlite`); the optional online
source is `crates/bible-api`; shared types are in `crates/bible-core`.
