<p align="center">
  <img src="assets/banner.svg" alt="TermOS — Terminal Desktop Operating Environment" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/wolferd-wolf/termos/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/wolferd-wolf/termos/ci.yml?branch=main&style=flat-square&label=CI&labelColor=151924" alt="CI" /></a>
  <a href="https://github.com/wolferd-wolf/termos/releases"><img src="https://img.shields.io/badge/version-0.2.0-a3be8c?style=flat-square&labelColor=151924" alt="Version 0.2.0" /></a>
  <img src="https://img.shields.io/badge/rust-2024-eceff4?style=flat-square&labelColor=151924" alt="Rust 2024" />
  <img src="https://img.shields.io/badge/platform-Linux%20%7C%20macOS-88c0d0?style=flat-square&labelColor=151924" alt="Linux & macOS" />
  <img src="https://img.shields.io/badge/license-Apache--2.0-81a1c1?style=flat-square&labelColor=151924" alt="Apache-2.0 License" />
</p>

**TermOS** is a fast, self-contained, mouse-driven Desktop Operating Environment built in Rust (`ratatui` + `crossterm` + `portable-pty` + `vt100`) that runs inside any modern terminal emulator or over SSH.

It brings floating & tiled windows, 4 virtual workspaces, hi-res Unicode wallpapers, a built-in Dev & AI App Store, visual Git workbench, live system monitor, multi-tab split terminal, Yazi file management, and switchable code editors into a single lightweight binary.

---

## Features

- **Window Manager & 4 Workspaces** — Drag, resize, minimize, maximize, auto-tile (`Alt+G`), half-screen snap (`Alt+Left` / `Alt+Right`), and cycle windows (`Alt+Tab`) across 4 independent workspaces (`Alt+1`–`4`).
- **Hi-Res Wallpaper Engine** — 2×2 Quadrant sub-pixel renderer (`▖▗▘▙▚▛▜▝▞▟`) for `Alpine`, `Skyline`, `Grid`, `Minimal`, and custom `.png`/`.jpg`/`.webp` images, plus razor-sharp 2×4 Braille (8 subpixels/cell) `Contour` and `Starfield` presets.
- **Files (Yazi) ↔ Code ↔ Terminal Flow** — Uses [Yazi](https://yazi-rs.github.io/) for file management. Press `Enter` on a file in Yazi to open it in your chosen Code editor, or press `t` on a folder to open a fresh Terminal tab directly in that directory.
- **Switchable Code Editors** — Choose between **Helix (`hx`)**, **Neovim (`nvim`)**, and **Micro (`micro`)** on first launch, and switch live at any time via `Alt+Shift+C`, the **`⇄ Switch`** titlebar button, Settings (`Alt+,`), or the Store.
- **Built-in Dev & AI Store (`Alt+S`)** — Install, update (`r`), pin, and uninstall (`u`/`x`) 42 curated TUI apps, AI agents, languages, DevOps tools, and one-click Dev Packs (`Web Stack Pack`, `Systems Pack`, `Python AI Pack`, `AI Agents Pack`) with portable installers and an **Installed** filter tab.
- **Built-in Messages (`Alt+D`)** — Integrated [TuiMessenger](https://github.com/whyyor/tuimessenger) support for WhatsApp, Telegram, Slack, Signal, Instagram, and Messenger in one local terminal app.
- **Windows/macOS-Style App Grid (`⊞ Apps` / `Ctrl+P`)** — Clean 3-column card grid of all built-in and installed Store apps with live search and clickable **`★ Dock`** / **`☆ Pin`** toggles so you control exactly which apps appear on the bottom dock.
- **Native Built-in Apps** — Multi-tab & split **Terminal** (`Alt+T`), visual **Git Workbench** (`Alt+I`), **System Monitor** with CPU/RAM/ports/process management (`Alt+M`), persistent Markdown **Notes** (`Alt+N`), and **Herdr AI** workspace (`Alt+A`).
- **Laptop-Ready Top Bar** — Live CPU, RAM, Wi-Fi/LAN status, Battery % + charging indicator (with low-battery alerts), wallpaper switcher, and clock.
- **Productivity Modals** — Project Directory Switcher (`Alt+P`), Keyboard Shortcuts Cheat Sheet (`Alt+H`), App Launcher (`Ctrl+P`), Clipboard History (`Alt+V`), and an in-app **Add Custom Dock App** form in Settings.

---

## Quick Start

### Option 1: Build from Source (Linux & macOS)

Requires [Rust](https://rustup.rs/) (1.85+):

```bash
git clone https://github.com/wolferd-wolf/termos.git
cd termos
cargo run --release
```

To install `termos` globally into `~/.cargo/bin`:

```bash
cargo install --path .
termos
```

### Option 2: Prebuilt Release Binary

Download the latest release archive from the **Releases** page:

```bash
tar -xzf termos-v0.2.0-linux-x86_64.tar.gz
./termos
```

---

## Keyboard Shortcuts

Press **`Alt+H`** inside TermOS at any time to open the interactive cheat sheet.

| Shortcut | Action |
| :--- | :--- |
| `Alt+F` / `Alt+T` / `Alt+C` | Open **Files (Yazi)** / **Terminal** / **Code** |
| `Alt+Shift+C` | Switch **Code** editor (Helix / Neovim / Micro) |
| `Alt+I` / `Alt+M` / `Alt+N` | Open **Git** / **System Monitor** / **Notes** |
| `Alt+S` / `Alt+A` / `Alt+,` | Open **Store** / **AI (Herdr)** / **Settings** |
| `Alt+1` – `Alt+4` | Switch virtual workspace 1–4 |
| `Alt+Tab` | Cycle focus across open windows |
| `Alt+Left` / `Alt+Right` | Snap focused window to Left / Right half |
| `Alt+Up` / `Alt+Z` | Maximize / restore focused window |
| `Alt+G` | Auto-tile all windows in current workspace |
| `Alt+P` | Open **Project Directory Switcher** |
| `Ctrl+P` | Open **App Launcher** |
| `Alt+H` | Toggle **Keyboard Shortcuts** cheat sheet |
| `Alt+B` | Cycle hi-res wallpaper |
| `Alt+V` | Open **Clipboard History** |
| `Alt+Q` | Quit TermOS cleanly |

### Inside Store (`Alt+S`) & Yazi (`Alt+F`)

| Context | Key | Action |
| :--- | :--- | :--- |
| **Store** | `/` | Search packages |
| **Store** | `Left` / `Right` | Switch category (`All`, `Installed`, `AI Agents`, `Languages`, `Apps`, `DevOps`, `CLI`, `Packs`) |
| **Store** | `Enter` | Install (with confirmation) or Open / Check |
| **Store** | `r` | Update installed package |
| **Store** | `u` or `x` | Uninstall installed or failed package |
| **Store** | `p` | Pin / unpin TUI app to dock |
| **Yazi** | `Enter` | Open file in your selected Code editor |
| **Yazi** | `t` | Open selected folder in a new Terminal tab |

---

## Configuration & Custom Wallpapers

TermOS saves your theme, wallpaper, chosen Code editor, and pinned dock apps automatically to:

```text
~/.config/termos/config.toml
```

### Custom Wallpapers

Drop any `.png`, `.jpg`, `.jpeg`, or `.webp` image into:

```text
~/.config/termos/wallpapers/
```

It will automatically appear as a clickable pill in **Settings (`Alt+,`)** and in the `Alt+B` wallpaper cycle, rendered with the 2×2 quadrant sub-pixel engine.

---

## Project Structure

```text
src/
├── main.rs            # Event loop, terminal setup, CLI entry
├── cli.rs             # CLI flags & subcommands (notify, clipboard)
├── app.rs             # Window manager, workspaces, key/mouse dispatch
├── config.rs          # Private TOML config & sanitization
├── pty_term.rs        # Embedded PTY + vt100 emulator
├── store.rs           # 42-entry Dev & AI Store catalog + installers
├── git.rs             # Native Git graph, diffs, staging & branches
├── sysinfo.rs         # CPU, RAM, disk, ports, battery & network telemetry
├── theme.rs           # 4 built-in themes + window chrome
└── ui/
    ├── mod.rs         # Top bar, dock, window compositor
    ├── wallpaper.rs   # 2×2 Quadrant & 2×4 Braille hi-res wallpaper engine
    ├── windows.rs     # App views & Store UI
    ├── settings_view.rs # Settings, wallpaper picker, Code editor picker
    ├── launcher.rs    # Launcher, Cheat Sheet, Project Switcher, Add App modals
    ├── terminal_view.rs # Multi-tab & split Terminal UI
    ├── git_view.rs    # Visual Git workbench UI
    ├── monitor_view.rs # System Monitor UI
    ├── notes_view.rs  # Markdown Notes UI
    └── toasts.rs      # Notifications & Clipboard modal
```

---

## Development

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines and [CHANGELOG.md](CHANGELOG.md) for release notes.

---

## License

Licensed under the [Apache-2.0 License](LICENSE).
