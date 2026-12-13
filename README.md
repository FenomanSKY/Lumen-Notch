<!-- [Diubah oleh Gemini - 2026-12-13] README Open-Source resmi Lumen Notch v3.0.0 (bagian dari ekosistem Lumen) -->
# Lumen Notch

> **Pure Native Rust Dynamic Island for Windows 11** — **1 single process**, **~4 MB RAM**, **0.00% idle CPU**, **0 WebView2 / Electron**.
>
> *Lumen Notch is the free, open-source (MIT) notch edition of the **Lumen** ultra-lightweight Windows desktop ecosystem.*

*(Previously published as `MacBook-Notch` — now rebranded and evolved into **Lumen Notch v3.0.0** with a brand-new OLED black + signature green idle-eyes identity and strict single-process architecture.)*

---

## Highlights

- **Ultra-Lightweight Native Engine:** 100% Pure Rust (`windows 0.62`) + Direct3D 11 + Direct2D 1 + DirectWrite + DirectComposition (`DwmFlush` VSync pacing). No Chromium, no WebView2, no Node runtime.
- **Strict 1-Process Architecture (`lumen-notch.exe`):** Zero resident background helper/watchdog processes. Safe 4-layer recovery (`Quit`/`WM_ENDSESSION`, `panic::set_hook` + `SetUnhandledExceptionFilter`, emergency global hotkey **`Ctrl+Alt+Shift+E`**, and automatic `RunOnce` session recovery).
- **Signature Green Idle Eyes & 5 Notch Shapes:** Living companion idle eyes (`#30D158`) with cursor gaze, smooth breathing, micro blinks, plus *Floating*, *Attached*, *Minimal Bloom Line*, *Dual*, and *Thin* shapes.
- **Real-Time Lyrics + WASAPI Audio EQ:** Live GSMTC media controls, synchronized LRCLIB lyrics ticker, floating lyrics window, and real-time WASAPI beat-reactive visualizer.
- **Titip File (Multi-File Shelf) & Copy/Clipboard Vault:** Drag-and-drop multiple files directly onto the notch, native OLE drag-out to any app, `CF_HDROP` copy, ZIP compression, PDF/JPG conversion, and clipboard history aware of password managers.
- **Built-in Productivity & Focus Tools:** Focus Guard (3-tier website & keyword blocker), Screen Time tracker, Pomodoro + 20-20-20 + Hydration, Prayer schedule (offline), Quick Notes, Screen Snip + local WinRT OCR, Color Picker HEX, and optional LAN QR File Transfer.

---

## Measured Footprint (Windows 11)

| Metric | Lumen Notch v3.0.0 |
|---|---|
| Active Processes | **1** (`lumen-notch.exe`) |
| Idle RAM (Task Manager Private WS) | **~3.6 – 5.0 MB** |
| Idle CPU | **0.00%** (*event-driven `WaitMessage`*) |
| Binary Size (Release) | **< 2 MB** |
| Network Connections when Idle | **0 sockets** |

---

## Build from Source

Requires Rust (`1.85+`, tested with `1.100.1`) and Windows 10/11 SDK (`rc.exe`):

```powershell
# Run full unit & headless WARP QA tests
cargo test --workspace

# Strict lint check (0 warnings)
cargo clippy --workspace --all-targets -- -D warnings

# Build single-binary release
cargo build --release -p lumen_app --bin lumen-notch

# Package Portable ZIP + Per-User NSIS Installer + SHA256SUMS
powershell -ExecutionPolicy Bypass -File .\tools\package_release.ps1 -Edition oss -Version 3.0.0
```

### Useful CLI Flags
- `lumen-notch.exe --settings` — Open Settings window directly
- `lumen-notch.exe --restore-banners` — Restore suppressed Windows notification banners immediately
- `lumen-notch.exe --recover-session` — Restore notification banners & Windows Taskbar/Shell
- `lumen-notch.exe --probe` — Run headless WARP graphics & config diagnostics
- `lumen-notch.exe --export-icon-preview qa/lumen-icon-preview.png` — Export multi-size icon QA sheet

### Emergency Recovery Shortcut
Press **`Ctrl + Alt + Shift + E`** anytime to immediately restore Windows Taskbar, Explorer shell, and Windows notification banners.

---

## About the Lumen Ecosystem

**Lumen Notch** is open-source (MIT) and serves as the lightweight dynamic island & free entry point to **Lumen** — our upcoming ultra-lightweight native Rust Windows desktop environment (*Floating Glass Dock, System Corner, Control Center with Per-App Audio Mixer, Folder Launcher, Desktop Widgets, and True Custom Shell Mode*).

---

## License

MIT License — see [LICENSE](LICENSE).
