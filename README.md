# Teleport

Transfer files, text, links, and voice recordings between devices on the same Wi-Fi/LAN network using a web browser.
A single standalone executable (~1.6 MB), zero internet required, and no external fonts, CSS, or JS loaded.

## Run

```bash
cargo run --release
# or
./target/release/teleport --port 9000 --dir D:\Drop --pin auto --max-age 24
```

The terminal prints a QR code and the local address (e.g., `http://192.168.1.20:8080`). Simply scan the QR code with your phone to start using it.

| Argument | Description | Default |
|---|---|---|
| `-p, --port` | Preferred port (automatically tries the next port if busy) | `8080` |
| `-d, --dir` | Directory to store files | `./shared_files` |
| `--host` | Listening address | `0.0.0.0` |
| `--pin <code\|auto>` | Enable PIN protection (4–64 characters). `auto` = auto-generate a 6-digit PIN. Also read from the `LANDROP_PIN` environment variable | disabled |
| `--max-age <hours>` | Automatically delete files older than this number of hours (accepts decimals, e.g., `0.5`) | disabled |
| `--light-terminal` | Invert QR code colors for light-background terminals | disabled |

## Features

- **Send files**: Drag and drop, tap to select multiple files, or paste images with `Ctrl+V`. Uploads files one by one with a progress bar and transfer speed, automatically retries up to 3 times on unstable connections, provides a **Retry** button for failed files, and shows overall batch progress ("Uploaded 12 / 33").
- **Send text/links**: Includes **Copy** and **Delete** buttons, syncing automatically across all connected devices.
- **Tap to preview** (files or text): Supports images (including HEIC on Safari), video, audio, PDF, and text/source code (loads the first 256 KB). Features previous/next buttons, `←` `→` arrow keys, horizontal swipe, `Esc` key, and the phone's Back button to close. Non-previewable files display a download button.
- **Voice recording**: Record directly in the browser and play back before sending (see "Note on voice recording" below).
- **Download all (ZIP)**: Bundles all files into a streamed ZIP archive (zero RAM overhead) with a pre-calculated total size so browsers can display download progress. Supports ZIP64 for individual files and total archives larger than 4 GiB.
- **PIN protection** (`--pin`): PIN entry screen with `HttpOnly` + `SameSite=Strict` session cookies. Each IP is limited to 5 failed attempts before a 60-second lockout. The QR code printed in the terminal embeds the PIN for instant access upon scanning.
- **Auto-cleanup** (`--max-age`): File age is measured from the moment it appears in the target directory, rather than its original modification date.
- **UI**: Available in English, Tiếng Việt, and Русский; Light/Dark/Auto themes; responsive down to 320 px; minimum 44 px touch targets; all icons rendered via SVG paths.

## Build

Requires Rust 1.79 or later.

```bash
cargo build --release          # executable: target/release/teleport
cargo test                     # 16 tests: CRC32, ZIP/ZIP64, Range, PIN, cleanup, MIME, i18n
```

### Fully offline build

Run once on a machine with internet access:

```bash
mkdir -p .cargo && cargo vendor vendor > .cargo/config.toml
```

From then on, build completely offline: `cargo build --release --offline`.

## Adding a new language

1. Copy `assets/i18n/en.json` to `assets/i18n/<code>.json` (e.g., `fr.json`), update `_name`, and translate the values.
2. Add a line to `LOCALES` in `src/i18n.rs`:
   ```rust
   ("fr", include_str!("../assets/i18n/fr.json")),
   ```
3. Run `cargo test`: it will immediately report any missing or extra keys compared to English.

Translation strings avoid pluralization rules (to prevent grammatical complexity in languages like Russian, Polish, etc.). Available placeholders: `{name}`, `{size}`, `{status}`, `{mode}`, `{seconds}`, `{hours}`, `{done}`, `{total}`, `{current}`, `{n}`, `{max}`.

## Adding icons / previewable file types

- **Icons**: Add an entry to `ICONS` in `assets/app.js` (a single path on a 24×24 grid), then use `<svg data-icon="name">` or `icon('name')`.
- **Previewable file types**: Add the file extension to both `src/mime.rs` **and** `KIND_EXT` in `assets/app.js` (both tables must match).

## Project Structure

```
src/
  main.rs       startup, free port discovery, QR printing
  config.rs     CLI arguments
  state.rs      AppState, SSE events, text history, CRC cache
  handlers.rs   routes, streaming uploads, SSE
  serve.rs      downloads/previews with Range support, streaming ZIP
  zip.rs        slice-by-8 CRC32 + ZIP/ZIP64 writer
  mime.rs       previewable file extensions and media types
  auth.rs       PIN, session cookies, rate limiting
  cleanup.rs    automatic deletion of expired files
  network.rs    LAN IP detection (ignores VPN/Docker), QR rendering
  i18n.rs       embedded language definitions
assets/
  index.html  style.css  app.js
  i18n/en.json  vi.json  ru.json
```

## API

| Method | Endpoint | Description |
|---|---|---|
| GET | `/api/init` | List of existing files and text entries |
| POST | `/api/upload` | Upload files (multipart, streamed directly to disk in chunks) |
| GET | `/api/download/:name` | Download file (streamed, supports `Range`) |
| GET | `/api/preview/:name` | Preview file (inline, supports `Range`, restricted to formats in `mime.rs`) |
| GET | `/api/download-all` | Download all files as a ZIP archive |
| DELETE | `/api/files/:name` | Delete a file |
| POST | `/api/text` | Send text/link (`{"content": "..."}`) |
| DELETE | `/api/text/:id` | Delete a text entry |
| GET | `/api/events` | Real-time SSE synchronization stream |
| GET | `/api/session`, POST `/api/login` | Session status and PIN login (public) |
| GET | `/api/locales`, `/i18n/:code` | Available languages and translation payloads (public) |

When PIN protection is enabled, all data routes return `401 {"code":"unauthorized"}` if unauthenticated. Error responses follow `{"code": "...", "error": "..."}`; the UI translates messages based on `code`.

## Preview Security

Uploaded files are never executed as web pages within this origin: HTML, JS, CSS, and XML are rendered strictly as plain text; SVGs are displayed exclusively via `<img>` tags with a `Content-Security-Policy: sandbox` header; all preview responses include `X-Content-Type-Options: nosniff`. All rendered text goes through `textContent` rather than `innerHTML`.

## Notes

- **Without a PIN, anyone on the same network can view, download, upload, and delete files.** Use `--pin auto` on shared networks. Note that PINs and cookies are transmitted over plain HTTP, so this only deters casual users rather than network eavesdroppers.
- **Note on voice recording:** Browsers only allow microphone access over **HTTPS or localhost**. Opening `http://localhost:8080` directly on the host machine running Teleport enables in-browser recording. On mobile devices accessing via `http://192.168.x.x`, this button opens the device's native voice recorder (Android) or file picker (iPhone) to upload an audio file. To record directly in the browser on mobile, run Teleport behind an HTTPS reverse proxy.
- Over plain `http://` (excluding `localhost`), the **Paste** button cannot read the clipboard due to browser security restrictions, though the **Copy** button continues to work.
- Text entries are stored in RAM and are cleared when the program stops; files are persisted in the storage directory.
- Files manually copied into the storage directory will appear after clicking the refresh button or when a device reconnects.
- **iPhone:** Locking the screen or switching apps mid-upload may cause Safari to suspend the tab. Any unfinished files will report an error and display a **Retry** button.
