# Fling

The missing share sheet for desktop Linux (GNOME / Wayland), written in Rust with GTK4 and libadwaita.

Press one shortcut (`Ctrl+Alt+S`) inside any PDF viewer, image viewer, or media player, or run `fling <file>` from a terminal, to send the open file to Telegram, Slack, WhatsApp, or any app across Flatpak sandboxes.

![Fling share sheet](docs/assets/fling-ui.png)

## Features

- **Active window file detection:** Queries the focused window via a lightweight GNOME Shell extension (`fling@perkelelabs.com`) and `/proc/<pid>`, automatically grabbing the document open in GNOME Papers, Loupe, VLC, mpv, LibreOffice, and more.
- **Direct Telegram send:** Uses `flatpak run --file-forwarding org.telegram.desktop -- -sendpath @@ <file> @@` to open Telegram straight into the chat picker with the file attached.
- **Flatpak-safe Slack & WhatsApp (Karere) sharing:** Exports files via `org.freedesktop.portal.Documents`, grants read access to installed Flatpak chat apps, sets multi-MIME clipboard providers (`x-special/gnome-copied-files`, `text/uri-list`, and `GdkFileList`), holds Wayland clipboard ownership silently in the background until replaced, and focuses the target app ready for paste.
- **Wayland drag-and-drop card:** Grab the file card at the top of the share sheet and drag it straight into any browser tab or application window.
- **Keyboard-first UI:** Type immediately to filter targets, navigate with arrows or `Ctrl+N`/`Ctrl+P`, or hit `1`-`9` for single-key dispatch.
- **CLI & Nautilus integration:** Run `fling <file> [file...]` from a shell or right-click files in GNOME Files (`Scripts -> Share (Fling)`).

## Pitch Deck

See [docs/fling-pitch-deck.pdf](docs/fling-pitch-deck.pdf) ([HTML source](docs/fling-pitch-deck.html)).

## Build & Install (Podman)

```bash
./scripts/podman-build.sh test
./scripts/podman-build.sh install
./scripts/install-desktop.sh
```
