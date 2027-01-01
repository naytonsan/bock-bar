<div align="center">

# Bock Bar

**An ultra-lightweight, native Win32 top shortcut bar for Windows 10/11 — written in pure Rust.**

Zero ads. Zero telemetry. Zero WebView. Zero bloat.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D4?logo=windows&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest)
[![Built with Rust](https://img.shields.io/badge/Built%20with-Rust-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/naytonsan/bock-bar?color=2ea44f&label=Release)](https://github.com/naytonsan/bock-bar/releases/latest)
[![CI](https://github.com/naytonsan/bock-bar/actions/workflows/ci.yml/badge.svg)](https://github.com/naytonsan/bock-bar/actions/workflows/ci.yml)
[![Privacy](https://img.shields.io/badge/Telemetry-None-success)](#why-bock-bar)

**English** | [Português (BR)](README.pt-BR.md)

</div>

<p align="center">
  <img src="assets/preview.png" alt="Bock Bar running along the top edge of Windows 11" width="100%" />
</p>

---

## Why Bock Bar?

Most desktop bars and docks for Windows ship with accounts, store banners, telemetry, or embedded WebView/Electron runtimes that eat hundreds of megabytes of RAM just to launch a few shortcuts.

**Bock Bar** does one thing well: it puts a clean, centered row of your favorite shortcuts at the top of your screen.

| Metric | Bock Bar |
| :--- | :--- |
| **Executable size** | **~1.45 MB** (single portable `.exe`, includes PNG/SVG → `.ico` engine) |
| **Memory footprint** | **~25 MB** RAM |
| **Runtime** | Pure Rust + native Win32 API (no WebView / Electron) |
| **Network requests** | **None** — 100% offline |
| **Ads / Telemetry / Accounts** | **None** |
| **License** | Free & Open Source (**MIT**) |

---

## Features

- **Portable `Atalhos` & `ico` folders** — every dropped `.lnk`/`.url` is copied into `Atalhos\` next to `BockBar.exe` (and `.exe`/folders get a lightweight generated `.lnk`), so deleting Desktop shortcuts never breaks the bar. Falls back to `%APPDATA%\BockBar\` when placed in a read-only directory.
- **Built-in PNG / SVG → `.ico` generator** — right-click → **Gerar ícone (.ico)...** opens a native dialog that converts PNG or SVG into a 6-layer Windows 11 `.ico` (`256, 64, 48, 32, 24, 16 px`, 32-bit RGBA, optional 10% padding) saved inside `ico\`.
- **Direct per-shortcut icon changer** — right-click any icon → **Alterar ícone (PNG/SVG/ICO)...** to convert and apply a custom icon instantly (also updates the `.lnk` file itself).
- **Broken shortcut guard** — missing targets render a crisp `!` placeholder instead of blank gaps, with a one-click **Limpar atalhos quebrados** option.
- **Clean icons without shortcut arrows** — pulls base 48×48 artwork directly from the Windows System Image List (`SHGFI_SYSICONINDEX` + `IImageList::GetIcon`) instead of baking in the `.lnk` overlay arrow.
- **Docked AppBar or Auto-hide** — reserves screen space along the top edge via `SHAppBarMessage` so maximized windows sit cleanly underneath, or collapses into a 3px invisible trigger strip that expands on hover.
- **Minimalist layout** — only your shortcut icons, centered cleanly with zero clutter (no `+` button or extra widgets).
- **Drag & drop + reorder** — drop `.exe`, `.lnk`, `.url`, folders, or files straight onto the bar, and drag icons horizontally to reorder them.
- **Native Windows 11 theme & HiDPI** — automatically follows light/dark mode (`AppsUseLightTheme`) and scales sharply per monitor DPI.
- **Start with Windows** — registers per-user autostart under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (toggleable from the right-click menu; zero admin privileges required).
- **Plain JSON config** — persisted atomically in `%APPDATA%\BockBar\config.json`.
- **Single-instance guard** — prevents duplicate bars on manual relaunch or startup.

---

## Download & Quick Start

1. Download **`BockBar.exe`** from the [**Latest Release**](https://github.com/naytonsan/bock-bar/releases/latest).
2. Move it wherever you want to keep it (e.g., `C:\Tools\BockBar\BockBar.exe`).
3. Double-click **`BockBar.exe`** — no installer, no admin rights, and no console window.
4. Drag and drop any program, `.lnk` shortcut, file, or folder onto the top bar.

> **Tip:** On first launch, Bock Bar automatically enables **Start with Windows** for the current location. You can toggle it off anytime via right-click → **Iniciar com o Windows**.

---

## Usage

| Action | Result |
| :--- | :--- |
| **Drag & drop** onto the bar | Adds programs, shortcuts (`.lnk`), URLs, folders, or files |
| **Left-click** an icon | Launches the target via Windows Shell |
| **Drag** an icon left/right | Reorders icons (accent bar marks drop slot) |
| **Hover** an icon | Displays a native Windows tooltip with its name |
| **Right-click** anywhere on the bar | Opens context menu (Open, Change icon, Reveal in Explorer, Move, Remove, Add shortcut, Generate `.ico`, Clean broken shortcuts, Docked / Auto-hide, Start with Windows, Open `Atalhos` / `ico` / config folders, Exit) |

---

## Building from Source

Requires [Rust](https://rustup.rs/) (stable). No external C/C++ libraries are needed.

### GNU toolchain (no Visual Studio Build Tools required)

```powershell
rustup default stable-x86_64-pc-windows-gnu
cargo test --locked
cargo build --release --locked
```

### MSVC toolchain

```powershell
cargo test --locked
cargo build --release --locked
```

The optimized binary is generated at `target\release\bock-bar.exe`.

---

## Architecture

| Module | Responsibility |
| :--- | :--- |
| [`src/main.rs`](src/main.rs) | Single-instance mutex, Per-Monitor DPI v2, COM init, autostart sync, Win32 message loop |
| [`src/bar_window.rs`](src/bar_window.rs) | Window lifecycle, drag-and-drop, hover/tooltip tracking, auto-hide timer, menu dispatch |
| [`src/appbar_docking.rs`](src/appbar_docking.rs) | Top-edge reservation (`SHAppBarMessage`) and auto-hide trigger strip |
| [`src/bar_renderer.rs`](src/bar_renderer.rs) | Flicker-free double-buffered GDI renderer and drop indicator |
| [`src/bar_layout.rs`](src/bar_layout.rs) | Pure DPI-aware slot geometry, hit-testing, and reorder logic (unit-tested) |
| [`src/shell_icons.rs`](src/shell_icons.rs) | Clean icon extraction (`IImageList`), custom `.ico` loader, RAII cache, shell launch, dialogs |
| [`src/portable_storage.rs`](src/portable_storage.rs) | Portable `Atalhos\` & `ico\` folders, `.lnk` creation/icon updates, relative path resolution (unit-tested) |
| [`src/ico_generator.rs`](src/ico_generator.rs) | Pure-Rust PNG & SVG → 6-layer Windows 11 `.ico` encoder with 10% padding (unit-tested) |
| [`src/ico_dialog.rs`](src/ico_dialog.rs) | Native Win32 drag-and-drop PNG/SVG → `.ico` generator window |
| [`src/shortcut_config.rs`](src/shortcut_config.rs) | Atomic JSON persistence in `%APPDATA%\BockBar\config.json`, deduplication, broken cleanup (unit-tested) |
| [`src/context_menu.rs`](src/context_menu.rs) | Native Win32 right-click popup menu |
| [`src/windows_autostart.rs`](src/windows_autostart.rs) | `HKCU\...\Run` registry reader/writer with quoted command paths (unit-tested) |
| [`src/windows_theme.rs`](src/windows_theme.rs) | Windows 11 light/dark mode detection and color palettes |

---

## Configuration

Settings live in `%APPDATA%\BockBar\config.json`:

```json
{
  "mode": "Docked",
  "icon_size": 28,
  "bar_height": 44,
  "start_with_windows": true,
  "autohide_show_delay_ms": 500,
  "shortcuts": []
}
```

Valid `mode` values: `"Docked"` (reserves space at the top) or `"AutoHide"` (collapses to a 3px hover strip; waits `autohide_show_delay_ms` — default `500` ms — before revealing to avoid accidental triggers).

---

## Contributing

Contributions, issues, and feature requests are welcome! Feel free to open an [issue](https://github.com/naytonsan/bock-bar/issues) or submit a pull request.

## License

Distributed under the [**MIT License**](LICENSE). Free for everyone to use, modify, and share.
