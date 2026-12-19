# Teleport

Transfer files, text, links, and voice recordings between devices on the same Wi-Fi/LAN network using a web browser.
A single standalone executable (~1.7 MB), zero internet required, and no external fonts, CSS, or JS loaded.

## Run

```bash
teleport                                   # run immediately, open the printed address or scan the QR code
teleport --port 9000 --dir D:\Drop --pin auto --max-age 24
```

The terminal prints a QR code and the local address (e.g., `http://192.168.1.20:8080`). Simply scan the QR code with your phone to start using it.

| Argument | Description | Default |
|---|---|---|
| `-p, --port` | Preferred port (automatically tries the next port if busy) | `8080` |
| `-d, --dir` | Directory to store files | `./shared_files` |
| `--host` | Listening address | `0.0.0.0` |
| `--ip <IPv4>` | Force this IP for the URL and QR code (useful in Docker or multi-NIC setups) | auto-detect |
| `--pin <code\|auto>` | Enable PIN protection (4–64 characters). `auto` = auto-generate a 6-digit PIN. Also read from the `TELEPORT_PIN` environment variable | disabled |
| `--max-age <hours>` | Automatically delete files older than this number of hours (accepts decimals, e.g., `0.5`) | disabled |
| `--light-terminal` | Invert QR code colors for light-background terminals | disabled |
| `-V, --version` | Print version information | |

## Installation

Download the binary for your operating system from the repository's **Releases** page, extract it, and run.

| Operating System | File |
|---|---|
| Linux x86_64 / ARM64 (static binary, runs on any Linux distro) | `teleport-v…-x86_64-unknown-linux-musl.tar.gz`, `…-aarch64-unknown-linux-musl.tar.gz` |
| Windows 10/11 (64-bit) | `teleport-v…-x86_64-pc-windows-msvc.zip` |
| macOS Apple Silicon / Intel (11 or later) | `teleport-v…-aarch64-apple-darwin.tar.gz`, `…-x86_64-apple-darwin.tar.gz` |

Verify downloaded archives using the `SHA256SUMS` file attached to each Release.

> **First-run security warnings are normal:** the binaries are unsigned. Windows SmartScreen: select *More info → Run anyway*.
> macOS: run `xattr -d com.apple.quarantine ./teleport` (or download via `curl`, which avoids setting the quarantine flag).

### Docker

Multi-architecture images (amd64, arm64) are available in the repository's **Packages** section (`ghcr.io/<owner>/<repo>`):

```bash
docker run -d --name teleport -p 8080:8080 -v teleport-data:/data \
  ghcr.io/<owner>/<repo>:latest --dir /data --ip 192.168.1.20 --pin auto
docker logs teleport      # view the generated PIN and QR code
```

Inside a container, auto-detected IPs resolve to Docker's internal network, which produces an invalid QR code; pass your host machine's LAN IP via `--ip` (or use `--network host` on Linux). When passing arguments, remember to include `--dir /data`.

## Features

- **Telegram-style chat**: One full-screen timeline where text and files appear as compact bubbles in time order (newest at the bottom, grouped by day), on a gradient background with a doodle pattern that is recoloured for the light and dark themes. Files show only an icon, name, and size, and long texts are clamped to 3 lines, so the list stays short; open an item to see everything.
- **Send files**: Drag and drop onto the window, use the 📎 button to select multiple files, or paste images with `Ctrl+V`. Uploads files one by one with a progress bar and transfer speed, automatically retries up to 3 times on unstable connections, provides a **Retry** button, and shows overall batch progress ("Uploaded 12 / 33").
- **Send text/links**: Type in the composer at the bottom (`Enter` sends and `Shift+Enter` adds a new line on computers; on phones `Enter` adds a new line and the send button sends). Syncs automatically across all connected devices.
- **Options menu**: **Right-click** a bubble on a computer, or **press and hold** it on a phone, to open a menu (Preview, Download, Copy text, Open link, Pin, Select, Delete). A normal click or tap on the bubble still opens the preview; clicking the empty space beside it does nothing. The context-menu key / `Shift+F10` works too.
- **Pin**: Pin any file or text from the options menu. Pinned items show a pin next to their time and appear in a bar under the header (tap it to jump to the item; with several pins each tap goes to the next one). Pins are shared by all devices, are kept in memory only (cleared when Teleport stops), and **pinned files are not removed by `--max-age`**.
- **Camera**: The camera and video buttons next to the message box take a photo or record a video and send it straight away. On phones they open the device's own camera app (works over plain `http://`); on computers they open an in-page camera, which the browser only allows over **HTTPS or localhost** (otherwise a file picker filtered to images/videos opens instead).
- **Tap to preview** (files or text): Images, video, audio, PDF, and text/source code. Features previous/next buttons, `←` `→` arrow keys, horizontal swipe, `Esc` key, and the phone's Back button to close. Navigation follows the currently displayed list.
- **Image viewer**: Automatically **fits to screen** (never overflows), supports zoom via mouse wheel / pinch-to-zoom / `+−` buttons / `+ − 0 1` keys, double-tap to zoom, and pan with boundary clamping up to 800%. Small images are never upscaled beyond their native resolution.
- **Search, filter, and multi-select**: The 🔍 button searches file names and text, case- and accent-insensitively (`"bao cao"` matches `"Báo cáo"`), and filters by category (images, video, audio, documents, other, with item counts). Choose **Select** from the options menu to select several items, then use **Select all**, **Download ZIP** (files), or **Delete**.
- **Custom confirmation modal**: Replaces native browser `confirm()` dialogs (keyboard-accessible, focus-trapped, and works over the preview modal).
- **Voice recording**: Record directly in the browser and play back before sending (see "Note on voice recording" below).
- **Download ZIP**: Download all files or selected files only as a streamed archive (zero RAM overhead) with a pre-calculated total size so browsers can display download progress. Supports ZIP64 (over 4 GiB).
- **PIN protection** (`--pin`): Sessions secured via `HttpOnly` + `SameSite=Strict` cookies; each IP is limited to 5 failed attempts before a 60-second lockout. The terminal QR code embeds the PIN for instant access upon scanning.
- **Auto-cleanup** (`--max-age`): File age is measured from the moment it appears in the target directory.
- **UI**: Available in English, Tiếng Việt, and Русский; Light/Dark/Auto themes; full-window layout, responsive down to 320 px; minimum 44 px touch targets; thin theme-coloured scrollbars; all icons rendered via SVG paths.

## Development

Requires **Rust 1.88 or later** (the minimum version supported by dependencies; CI includes a dedicated check for this version).

```bash
cargo run --release
cargo test                                    # 16 tests: CRC32, ZIP/ZIP64, Range, PIN, cleanup, MIME, i18n
cargo fmt --all && cargo clippy --all-targets -- -D warnings
```

Fully offline build: run once on a machine with internet access `mkdir -p .cargo && cargo vendor vendor > .cargo/config.toml`, then build offline with `cargo build --release --offline`.

### Adding a new language

1. Copy `assets/i18n/en.json` to `assets/i18n/<code>.json` (e.g., `fr.json`), update `_name`, and translate the values.
2. Add a line to `LOCALES` in `src/i18n.rs`: `("fr", include_str!("../assets/i18n/fr.json")),`
3. Run `cargo test`: immediately reports any missing or extra keys compared to English.

Translation strings avoid pluralization rules (to prevent grammatical complexity in languages like Russian, Polish, etc.). Available placeholders: `{name}`, `{size}`, `{count}`, `{hours}`, `{seconds}`, etc.

### Adding icons / previewable file types

- **Icons**: Add an entry to `ICONS` in `assets/app.js` (a single path on a 24×24 grid), then use `<svg data-icon="name">` or `icon('name')`.
- **Previewable file types**: Add the file extension to both `src/mime.rs` **and** `KIND_EXT` in `assets/app.js` (both tables must match).

## Releases (GitHub Actions)

| Workflow | Trigger | Action |
|---|---|---|
| `ci.yml` | every push to `main`, every pull request | Runs `fmt`, `clippy`, tests on Linux/Windows/macOS, checks Rust 1.88 compatibility, then builds all 5 targets and uploads them to run **Artifacts** (retained for 14 days) |
| `release.yml` | pushing a `v*.*.*` tag | Verifies tag matches `Cargo.toml` → builds → creates a **GitHub Release** (archives + `SHA256SUMS`) → pushes Docker images to **GitHub Packages** |
| `build.yml` | called by the two workflows above; also manually runnable | Builds + runs smoke tests (starts server, loads page, uploads/downloads a file) + packages archives |

To release a new version:

```bash
# 1. update version in Cargo.toml (e.g., 0.3.0), commit
git tag v0.3.0
git push origin main v0.3.0
```

Tags with pre-release suffixes (e.g., `v0.3.0-rc1`) are marked as pre-releases and do not update the Docker `latest` tag.
To test a build without publishing: go to **Actions → Release → Run workflow** (builds and stores Artifacts only).

First-time setup note: newly pushed images on GitHub Packages default to private visibility; go to *Package settings → Change visibility* to make them public. The `ubuntu-24.04-arm` runner is only free for public repositories.

## Project Structure

```text
src/       main  config  state  handlers  serve  zip  mime  auth  cleanup  network  i18n
assets/    index.html  style.css  app.js  i18n/{en,vi,ru}.json
           logo.svg  favicon.png  apple-touch-icon.png  pattern.svg   (logo, icons, chat background pattern)
.github/   workflows/{ci,build,release}.yml  dependabot.yml
Dockerfile   (scratch image containing only a single static executable)
```

## API

| Method | Endpoint | Description |
|---|---|---|
| GET | `/api/init` | List of existing files and text entries |
| POST | `/api/upload` | Upload files (multipart, streamed directly to disk in chunks) |
| GET | `/api/download/:name` | Download file (streamed, supports `Range`) |
| GET | `/api/preview/:name` | Preview file (inline, supports `Range`, restricted to formats in `mime.rs`) |
| GET | `/api/download-all` | Download all files as a ZIP archive |
| POST | `/api/download-selected` | Download selected files as a ZIP archive (form data, multiple `name` fields) |
| DELETE | `/api/files/:name` | Delete a file |
| POST | `/api/text` | Send text/link (`{"content": "..."}`) |
| DELETE | `/api/text/:id` | Delete a text entry |
| PUT, DELETE | `/api/pins/:key` | Pin / unpin an item; `key` is `f:<file name>` or `t:<text id>` (URL-encoded), pins are listed in `/api/init` and broadcast as `Pinned` / `Unpinned` events |
| GET | `/api/events` | Real-time SSE synchronization stream |
| GET, POST | `/api/session`, `/api/login` | Session status and PIN login (public) |
| GET | `/api/locales`, `/i18n/:code` | Available languages and translation payloads (public) |

When PIN protection is enabled, all data routes return `401 {"code":"unauthorized"}` if unauthenticated. Error responses follow `{"code": "...", "error": "..."}`; the UI translates messages based on `code`.

## Troubleshooting: the phone cannot connect

Teleport is a small web server on your computer, so the phone has to reach the computer's address **directly**. Same-home Wi-Fi usually allows that; school, office, and café networks often do not. This is *not* a NAT problem (NAT only matters across the Internet, not between two devices on one network). The usual causes, most likely first:

1. **Client isolation** (also called AP isolation) on the Wi-Fi. The network deliberately stops devices from talking to each other, so nothing you do in Teleport can fix it. Use a network you control instead:
   - Turn on the **Mobile hotspot** on the computer (Windows: *Settings → Network & internet → Mobile hotspot*; macOS: *Internet Sharing*) and join the phone to it. This needs no Internet at all, and Teleport will print the new address (usually `192.168.137.1` on Windows).
   - Or turn on the phone's hotspot and join the computer to it.
   - Or, if you must stay on the school network, reach the computer through a tunnel such as [Tailscale](https://tailscale.com/) or `cloudflared tunnel --url http://localhost:8080`. A tunnel puts Teleport on the Internet, so **always start it with `--pin auto`**. (A tunnel that gives you an `https://` address also enables in-page recording and the in-page camera.)
2. **Windows Firewall treats the school Wi-Fi as a *Public* network.** When Teleport first started, Windows asked which networks to allow; if only *Private* was ticked (home), the same program is blocked on Public networks. Fix it either way:
   - *Windows Security → Firewall & network protection → Allow an app through firewall → Change settings →* tick **Public** next to `teleport.exe`; or
   - run once in an **administrator** PowerShell: `New-NetFirewallRule -DisplayName "Teleport" -Direction Inbound -Program "C:\path\to\teleport.exe" -Action Allow -Profile Any`
3. **Wrong address.** A computer with Wi-Fi + Ethernet + VPN/virtual adapters has several addresses. Teleport prints the best one and lists the others under *"Nếu địa chỉ trên không vào được, thử"*; try each one, or force one with `--ip`. Addresses that are not private ranges (public or `100.64.x.x`, common on campus networks) are now used when nothing better exists, with a warning in the banner.
4. **Computer and phone are on different networks**, e.g. the computer on the campus wired network and the phone on Wi-Fi (often separate VLANs), or the phone on mobile data. Put both on the same Wi-Fi.

Quick test: open the address Teleport printed **in the computer's own browser** (not `localhost`). If that works but the phone times out, it is cause 1 or 2.

## Preview Security

Uploaded files are never executed as web pages within this origin: HTML, JS, CSS, and XML are rendered strictly as plain text; SVGs are displayed exclusively via `<img>` tags with a `Content-Security-Policy: sandbox` header; all preview responses include `X-Content-Type-Options: nosniff`. All rendered text goes through `textContent` rather than `innerHTML`.

## Notes

- **Without a PIN, anyone on the same network can view, download, upload, and delete files.** Use `--pin auto` on shared networks. PINs and cookies are transmitted over plain HTTP, so this only deters casual users rather than network eavesdroppers.
- **Note on voice recording and the in-page camera:** Browsers only allow microphone and camera access over **HTTPS or localhost**. Opening `http://localhost:8080` directly on the host machine running Teleport enables in-browser recording. On mobile devices accessing via `http://192.168.x.x`, the microphone button opens the device's native voice recorder (Android) or file picker (iPhone), and the camera buttons open the device's camera app.
- Over plain `http://` (excluding `localhost`), the browser may refuse the **Copy text** menu item due to clipboard security restrictions; Teleport then falls back to the legacy copy method, and you can always open the item and select the text manually.
- Text entries and pins are stored in RAM and are cleared when the program stops; files are persisted in the storage directory.
- Files manually copied into the storage directory will appear after clicking the refresh button or when a device reconnects.
- **iPhone:** Locking the screen or switching apps mid-upload may cause Safari to suspend the tab. Any unfinished files will report an error and display a **Retry** button.
