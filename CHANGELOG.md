# Changelog

All notable changes to **TermOS** are documented in this file.

## [0.2.0] - 2026-12-06

### Added
- **Built-in Messages (`Alt+D`)**: Integrated [TuiMessenger](https://github.com/whyyor/tuimessenger) (`tuimessenger tui`) for WhatsApp, Telegram, Slack, Signal, Instagram, and Messenger, with an install card and 1-click Store installer.
- **3-Column App Grid Drawer (`⊞ Apps` / `Ctrl+P`)**: Replaced the horizontal text launcher with a Windows/macOS-style rounded card grid showing all built-in and installed Store apps with icons, status dots, shortcuts, 2D arrow-key navigation, and live search.
- **Customizable Bottom Dock**: Click **`★ Dock`** / **`☆ Pin`** (or press `Tab`) on any app card in the App Grid to choose exactly which apps appear on the bottom dock (persisted to `config.toml`), keeping the dock compact by default.

## [0.1.0] - 2026-12-05

Initial public release of **TermOS**.

### Highlights
- **Window Manager & 4 Workspaces**: Floating & tiled windows with drag/resize, minimize/maximize, auto-tile (`Alt+G`), half-screen snapping (`Alt+Left` / `Alt+Right`), and window cycling (`Alt+Tab`).
- **Hi-Res Wallpaper Engine**: 2×2 Quadrant sub-pixel renderer (`Alpine`, `Skyline`, `Grid`, `Minimal`, and custom `.png`/`.jpg`/`.webp` images) plus 2×4 Braille `Contour` and `Starfield` presets, selectable in Settings (`Alt+,`).
- **Yazi Files ↔ Code ↔ Terminal Flow**: Dedicated Yazi file manager (`Alt+F`) that opens files in your chosen Code editor (`Enter`) and folders in a fresh Terminal tab (`t`).
- **Switchable Code Editors (`Alt+C` / `Alt+Shift+C`)**: Pick and switch live between **Helix (`hx`)**, **Neovim (`nvim`)**, and **Micro (`micro`)** via the Code titlebar `⇄ Switch` button, Settings, or Store.
- **Dev & AI App Store (`Alt+S`)**: 42 curated TUI apps, AI agents, languages, DevOps tools, and Dev Packs (`Web Stack Pack`, `Systems Pack`, `Python AI Pack`, `AI Agents Pack`) with portable installers, `Installed` filter tab, one-click `Update` (`r`), and `Uninstall` (`u`/`x`) for installed and failed packages.
- **Built-in Apps & Laptop Top Bar**: Multi-tab split Terminal (`Alt+T`), native visual Git workbench (`Alt+I`), System Monitor (`Alt+M`), Markdown Notes (`Alt+N`), Herdr AI (`Alt+A`), Project Directory Switcher (`Alt+P`), Keyboard Shortcuts Cheat Sheet (`Alt+H`), Add Custom App modal, and live Wi-Fi/LAN + Battery status in the top bar.
