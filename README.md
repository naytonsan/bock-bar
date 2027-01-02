<div align="center">

# Bock Bar

**Minimalist, ultra-lightweight top shortcut bar for Windows 10/11.**  
Pure Rust & native Win32 — zero ads, zero telemetry, zero WebView.

<br />

[![Download BockBar.exe](https://img.shields.io/badge/⬇_Download_BockBar.exe-Free_for_Windows_10%2F11-2ea44f?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest/download/BockBar.exe)
&nbsp;
[![Release Notes](https://img.shields.io/badge/Release_Notes-Latest-24292f?style=for-the-badge&logo=github&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest)

<br />

[![Release](https://img.shields.io/github/v/release/naytonsan/bock-bar?style=flat-square&color=2ea44f&label=release)](https://github.com/naytonsan/bock-bar/releases/latest)
[![Size](https://img.shields.io/badge/size-~1.45_MB-0078D4?style=flat-square)](#why-bock-bar)
[![Built with Rust](https://img.shields.io/badge/rust-pure_win32-DEA584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![CI](https://img.shields.io/github/actions/workflow/status/naytonsan/bock-bar/ci.yml?style=flat-square&label=ci)](https://github.com/naytonsan/bock-bar/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue?style=flat-square)](LICENSE)
[![Telemetry](https://img.shields.io/badge/telemetry-none-success?style=flat-square)](#why-bock-bar)

**English** &nbsp;·&nbsp; [Português (BR)](README.pt-BR.md)

</div>

<br />

<p align="center">
  <img src="assets/preview.png" alt="Bock Bar running along the top edge of Windows 11" width="100%" />
</p>

---

## Quick Start

1. **Download** [`BockBar.exe`](https://github.com/naytonsan/bock-bar/releases/latest/download/BockBar.exe) (1-click direct download — always points to the latest release).
2. **Run it** from any folder you want to keep it in — no installer, no admin rights, no console window.
3. **Drag & drop** your favorite programs, `.lnk` shortcuts, URLs, files, or folders straight onto the top bar.

> [!TIP]
> On first launch, **Start with Windows** is enabled automatically for the current folder. You can toggle it on/off anytime from **Right-click → Iniciar com o Windows**.

> [!NOTE]
> Every shortcut you drag is safely copied into the portable **`Atalhos\`** folder next to `BockBar.exe` — you can delete the original Desktop shortcuts without breaking the bar. If placed in a read-only directory, Bock Bar falls back to `%APPDATA%\BockBar\`.

---

## Why Bock Bar?

Most desktop bars and docks bundle accounts, store banners, telemetry, or heavy WebView/Electron runtimes just to launch a few icons. **Bock Bar** focuses strictly on doing one thing fast, clean, and privately.

| | Bock Bar |
| :--- | :--- |
| **Executable** | **~1.45 MB** single portable `.exe` (includes PNG/SVG → `.ico` engine) |
| **Memory** | **~25 MB** RAM |
| **Runtime** | Pure Rust + native Win32 API (no WebView / Electron) |
| **Network** | **100% offline** — zero network requests |
| **Privacy** | **Zero ads, zero telemetry, zero accounts** |
| **License** | Free & Open Source (**MIT**) |

---

## Features

- **Clean icons without shortcut arrows** — fetches base 48×48 artwork directly from the Windows System Image List (`SHGFI_SYSICONINDEX` + `IImageList::GetIcon`), leaving `.lnk` arrow overlays behind.
- **Docked AppBar or smart Auto-hide** — reserves screen space at the top edge via `SHAppBarMessage` so maximized windows stay underneath, or collapses into a 3px invisible strip with a **500 ms hover delay** to prevent accidental triggers.
- **Minimalist & uncluttered** — only your centered shortcut icons (no `+` button, no extra widgets).
- **Portable `Atalhos\` & `ico\` folders** — keeps managed shortcuts and custom icons right beside `BockBar.exe`, using relative paths.
- **Built-in PNG / SVG → `.ico` generator** — right-click → **Gerar ícone (.ico)...** converts PNG or SVG into a 6-layer Windows 11 `.ico` (`256, 64, 48, 32, 24, 16 px`, 32-bit RGBA) with **automatic transparent-border cropping (*auto-trim*)** so icons match native scale.
- **Direct per-shortcut icon changer** — right-click any icon → **Alterar ícone (PNG/SVG/ICO)...** to convert and apply instantly (also writes to the `.lnk`).
- **Native Windows 11 theme & HiDPI** — follows light/dark mode (`AppsUseLightTheme`) and scales crisply per monitor DPI.
- **Broken shortcut guard** — missing targets show a visible `!` badge instead of empty gaps, with one-click cleanup.
- **Single-instance guard** — prevents duplicate bars on startup or manual relaunch.

---

## Usage

| Action | Result |
| :--- | :--- |
| **Drag & drop** onto the bar | Copies `.lnk`/`.url` (or creates a lightweight `.lnk` for `.exe`/folders) inside `Atalhos\` |
| **Left-click** an icon | Launches the target via Windows Shell |
| **Drag** an icon left/right | Reorders icons (accent bar shows drop slot) |
| **Hover** an icon | Displays a native Windows tooltip with its name |
| **Right-click** the bar or an icon | Open · Change icon · Reveal in Explorer · Move · Remove · Add shortcut · Generate `.ico` · Clean broken shortcuts · Docked / Auto-hide · Start with Windows · Open `Atalhos` / `ico` / config folders · Exit |

---

<details>
<summary><b>⚙️ Configuration (<code>config.json</code>)</b></summary>

<br />

Settings are persisted atomically in `%APPDATA%\BockBar\config.json`:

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

- `mode`: `"Docked"` (reserves top screen space) or `"AutoHide"` (collapses to a 3px hover strip).
- `autohide_show_delay_ms`: hover wait time before revealing in Auto-hide mode (`0–3000` ms, default `500`).

</details>

<details>
<summary><b>🛠️ Building from Source & CLI</b></summary>

<br />

Requires [Rust](https://rustup.rs/) (stable). No external C/C++ libraries are needed.

**GNU toolchain (no Visual Studio Build Tools required):**
```powershell
rustup default stable-x86_64-pc-windows-gnu
cargo test --locked
cargo build --release --locked
```

**MSVC toolchain:**
```powershell
cargo test --locked
cargo build --release --locked
```

The release binary is generated at `target\release\bock-bar.exe`.

**Optional CLI `.ico` conversion:**
```powershell
BockBar.exe --gen-ico input.svg output.ico
```

</details>

<details>
<summary><b>📁 Architecture</b></summary>

<br />

| Module | Responsibility |
| :--- | :--- |
| [`src/main.rs`](src/main.rs) | Single-instance mutex, Per-Monitor DPI v2, COM init, shortcut migration, CLI `--gen-ico`, message loop |
| [`src/bar_window.rs`](src/bar_window.rs) | Window lifecycle, drag-and-drop, tooltips, auto-hide reveal/collapse timers, menu dispatch |
| [`src/appbar_docking.rs`](src/appbar_docking.rs) | Top-edge reservation (`SHAppBarMessage`) and auto-hide trigger strip |
| [`src/bar_renderer.rs`](src/bar_renderer.rs) | Flicker-free double-buffered GDI renderer, drop indicator, broken-shortcut badge |
| [`src/bar_layout.rs`](src/bar_layout.rs) | Pure DPI-aware slot geometry, hit-testing, and reorder logic (unit-tested) |
| [`src/portable_storage.rs`](src/portable_storage.rs) | Portable `Atalhos\` & `ico\` folders, `.lnk` creation/icon updates, relative paths (unit-tested) |
| [`src/ico_generator.rs`](src/ico_generator.rs) | Pure-Rust PNG & SVG → 6-layer `.ico` encoder with auto-trim & optional 6% margin (unit-tested) |
| [`src/ico_dialog.rs`](src/ico_dialog.rs) | Native Win32 drag-and-drop PNG/SVG → `.ico` generator window |
| [`src/shell_icons.rs`](src/shell_icons.rs) | Clean icon extraction (`IImageList`), custom `.ico` loader, RAII cache, shell launch, dialogs |
| [`src/shortcut_config.rs`](src/shortcut_config.rs) | Atomic JSON config, deduplication, broken shortcut cleanup (unit-tested) |
| [`src/context_menu.rs`](src/context_menu.rs) | Native Win32 right-click popup menu |
| [`src/windows_autostart.rs`](src/windows_autostart.rs) | `HKCU\...\Run` registry reader/writer with quoted command paths (unit-tested) |
| [`src/windows_theme.rs`](src/windows_theme.rs) | Windows 11 light/dark mode detection and color palettes |

</details>

---

<div align="center">

Contributions, issues, and suggestions are welcome! Open an [issue](https://github.com/naytonsan/bock-bar/issues) or submit a PR.  
Licensed under the [**MIT License**](LICENSE) — free for everyone to use, modify, and share.

<br />

[![Download BockBar.exe](https://img.shields.io/badge/⬇_Download_Latest_BockBar.exe-2ea44f?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest/download/BockBar.exe)

</div>
