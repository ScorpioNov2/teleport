# Teleport

Transfer files, text, and links between devices on the same Wi-Fi/LAN network using a browser.
A single executable (~1.4 MB), no internet required, and no external fonts/CSS/JS loaded.

## Run

```bash
cargo run --release
# or
./target/release/teleport --port 9000 --dir D:\Drop
```

The terminal prints a QR code and an address (e.g., `http://192.168.1.20:8080`). Scan the QR code with your phone to start using it.

| Flag | Description | Default |
|---|---|---|
| `-p, --port` | Preferred port (automatically tries the next port if busy) | `8080` |
| `-d, --dir` | Directory to save files | `./shared_files` |
| `--host` | Listening address | `0.0.0.0` |
| `--light-terminal` | Invert QR code colors for light-background terminals | off |

## Build

Requires Rust 1.79 or later.

```bash
cargo build --release          # executable: target/release/teleport
cargo test                     # check that translation files have all required keys
```

### Fully offline build

Run once on a machine with internet access:

```bash
cargo vendor vendor > .cargo/config.toml    # create the .cargo directory first if it doesn't exist
```

From then on, build offline using: `cargo build --release --offline`.

## Interface

- **Languages**: English, Tiếng Việt, Русский. Automatically detected from the browser, switchable via the globe button, and the selection is remembered.
- **Light/Dark theme**: The top button cycles through Auto (follows OS) → Light → Dark.
- **Icons**: All icons are SVG paths defined in the `ICONS` map at the top of `assets/app.js`.
- Responsive from 320 px to large screens, with a minimum touch target size of 44 px.

### Adding a new language

1. Copy `assets/i18n/en.json` to `assets/i18n/<code>.json` (e.g., `fr.json`), update `_name`, and translate the values.
2. Add a line to `LOCALES` in `src/i18n.rs`:
   ```rust
   ("fr", include_str!("../assets/i18n/fr.json")),
   ```
3. Run `cargo test`: it will report any missing or extra keys compared to English.

Translation strings avoid pluralization rules (to prevent grammatical complexity in languages like Russian or Polish). Use `{name}`, `{size}`, `{status}`, and `{mode}` as placeholders.

### Adding an icon

Add an entry to `ICONS` in `assets/app.js` (a single path on a 24×24 grid with rounded strokes), then use `<svg data-icon="name"></svg>` in HTML or `icon('name')` in JS.

## Structure

```
src/
  main.rs       startup, finding an available port, printing QR code
  config.rs     CLI arguments
  state.rs      AppState, SSE events, text history
  handlers.rs   all routes, streaming upload/download
  network.rs    LAN IP detection (ignores VPN/Docker), QR rendering
  i18n.rs       embedded language list
assets/
  index.html  style.css  app.js
  i18n/en.json  vi.json  ru.json
```

## API

| Method | Path | Function |
|---|---|---|
| GET | `/api/init` | List of current files and text |
| POST | `/api/upload` | Upload (multipart, streamed directly to disk in chunks) |
| GET | `/api/download/:name` | Download file (streamed) |
| DELETE | `/api/files/:name` | Delete file |
| POST | `/api/text` | Send text/link (`{"content": "..."}`) |
| GET | `/api/events` | Real-time sync SSE channel |
| GET | `/api/locales`, `/i18n/:code` | List of languages and translation contents |

Errors are returned as `{"code": "...", "error": "..."}`; the UI translates messages based on `code`.

## Notes

- **No authentication.** Anyone on the same network can view, download, upload, and delete files. Only use on trusted networks.
- Over `http://` (other than `localhost`), browsers block clipboard reading, so the **Paste** button simply instructs you to long-press inside the input field. The **Copy** button still works via a fallback method.
- The text history is stored in RAM and is lost when the program stops. Files remain in the storage directory.
- Files manually copied into the storage directory will appear after clicking the refresh button or when a device reconnects.
