use std::env;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PkgManager {
    Brew,
    Pacman,
    Apt,
    Dnf,
    Cargo,
}

impl PkgManager {
    pub fn detect() -> Self {
        if is_installed("brew") {
            PkgManager::Brew
        } else if is_installed("pacman") {
            PkgManager::Pacman
        } else if is_installed("apt-get") || is_installed("apt") {
            PkgManager::Apt
        } else if is_installed("dnf") {
            PkgManager::Dnf
        } else {
            PkgManager::Cargo
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PkgManager::Brew => "brew",
            PkgManager::Pacman => "pacman",
            PkgManager::Apt => "apt",
            PkgManager::Dnf => "dnf",
            PkgManager::Cargo => "cargo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    TuiApp,
    Language,
    CliTool,
    Pack,
}

pub const STORE_CATEGORIES: &[&str] = &[
    "All",
    "Installed",
    "AI Agents",
    "Languages",
    "Apps",
    "DevOps",
    "CLI",
    "Packs",
];

#[derive(Debug, Clone)]
pub struct StoreEntry {
    pub name: &'static str,
    pub binary: &'static str,
    pub category: &'static str,
    pub kind: EntryKind,
    pub description: &'static str,
    pub brew: Option<&'static str>,
    pub apt: Option<&'static str>,
    pub pacman: Option<&'static str>,
    pub dnf: Option<&'static str>,
    pub cargo: Option<&'static str>,
    pub fallback_cmd: &'static str,
}

impl StoreEntry {
    pub fn pack_binaries(&self) -> &'static [&'static str] {
        match self.binary {
            "__pack_ai__" => &["claude", "gemini", "codex"],
            "__pack_web__" => &["node", "bun", "rg", "jq"],
            "__pack_py__" => &["python3", "uv", "rg", "jq"],
            "__pack_sys__" => &["g++", "cmake", "btop", "rg"],
            _ => &[],
        }
    }

    pub fn is_installed(&self) -> bool {
        if self.kind == EntryKind::Pack {
            let bins = self.pack_binaries();
            !bins.is_empty() && bins.iter().all(|b| is_installed(b))
        } else {
            is_installed(self.binary)
        }
    }

    pub fn install_command(&self, pm: PkgManager) -> String {
        let cargo_if_avail = || {
            if is_installed("cargo") {
                self.cargo.map(|p| format!("cargo install {p}"))
            } else {
                None
            }
        };
        match pm {
            PkgManager::Brew => self
                .brew
                .map(|p| format!("brew install {p}"))
                .or_else(cargo_if_avail)
                .unwrap_or_else(|| self.fallback_cmd.to_string()),
            PkgManager::Pacman => self
                .pacman
                .map(|p| format!("sudo pacman -S --noconfirm {p}"))
                .or_else(cargo_if_avail)
                .unwrap_or_else(|| self.fallback_cmd.to_string()),
            PkgManager::Apt => self
                .apt
                .map(|p| format!("sudo apt-get update && sudo apt-get install -y {p}"))
                .or_else(|| {
                    if self.fallback_cmd.starts_with("cargo ") {
                        cargo_if_avail()
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| self.fallback_cmd.to_string()),
            PkgManager::Dnf => self
                .dnf
                .map(|p| format!("sudo dnf install -y {p}"))
                .or_else(|| {
                    if self.fallback_cmd.starts_with("cargo ") {
                        cargo_if_avail()
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| self.fallback_cmd.to_string()),
            PkgManager::Cargo => self
                .cargo
                .map(|p| format!("cargo install {p}"))
                .unwrap_or_else(|| self.fallback_cmd.to_string()),
        }
    }

    pub fn update_command(&self, pm: PkgManager) -> String {
        match pm {
            PkgManager::Brew => self
                .brew
                .map(|p| format!("brew upgrade {p} || brew install {p}"))
                .unwrap_or_else(|| self.install_command(pm)),
            PkgManager::Apt => self
                .apt
                .map(|p| format!("sudo apt-get update && sudo apt-get install -y --only-upgrade {p}"))
                .unwrap_or_else(|| self.install_command(pm)),
            PkgManager::Dnf => self
                .dnf
                .map(|p| format!("sudo dnf upgrade -y {p}"))
                .unwrap_or_else(|| self.install_command(pm)),
            _ => self.install_command(pm),
        }
    }

    pub fn uninstall_command(&self, pm: PkgManager) -> String {
        let bin = self.binary.replace('\'', "'\\''");
        let local_clean = if bin == "__pack_web__" {
            r#"rm -rf -- "$HOME/.bun""#.to_string()
        } else if bin == "__pack_py__" {
            r#"rm -f -- "$HOME/.local/bin/uv" "$HOME/.local/bin/uvx""#.to_string()
        } else if bin == "__pack_ai__" {
            r#"if command -v npm >/dev/null 2>&1; then npm uninstall -g --prefix "$HOME/.local" @google/gemini-cli @openai/codex 2>/dev/null || true; fi; rm -f -- "$HOME/.local/bin/claude" "$HOME/.local/bin/gemini" "$HOME/.local/bin/codex""#.to_string()
        } else if bin.starts_with("__pack_") || bin.is_empty() {
            String::new()
        } else if bin == "yazi" {
            r#"rm -f -- "$HOME/.local/bin/yazi" "$HOME/.local/bin/ya" "$HOME/.cargo/bin/yazi" "$HOME/.cargo/bin/ya""#.to_string()
        } else if bin == "hx" {
            r#"rm -f -- "$HOME/.local/bin/hx" "$HOME/.cargo/bin/hx" && rm -rf -- "$HOME/.local/share/helix/runtime""#.to_string()
        } else if matches!(bin.as_str(), "gemini" | "codex" | "copilot" | "cline") {
            let npm_pkg = match bin.as_str() {
                "gemini" => "@google/gemini-cli",
                "codex" => "@openai/codex",
                "copilot" => "@github/copilot",
                _ => "cline",
            };
            format!(
                r#"if command -v npm >/dev/null 2>&1; then npm uninstall -g --prefix "$HOME/.local" {npm_pkg} 2>/dev/null || true; fi; rm -f -- "$HOME/.local/bin/{bin}""#
            )
        } else {
            format!(
                r#"rm -f -- "$HOME/.local/bin/{bin}" "$HOME/.cargo/bin/{bin}" "$HOME/.bun/bin/{bin}" "$HOME/go/bin/{bin}""#
            )
        };
        fn pkgs_only(s: &str) -> &str { s.split("&&").next().unwrap_or(s).trim() }
        let pkg_rm = match pm {
            PkgManager::Brew => self.brew.map(|p| format!("brew uninstall {} 2>/dev/null || true", pkgs_only(p))),
            PkgManager::Pacman => self.pacman.map(|p| format!("sudo pacman -Rs --noconfirm {} 2>/dev/null || true", pkgs_only(p))),
            PkgManager::Apt => self.apt.map(|p| format!("sudo apt-get remove -y {} 2>/dev/null || true", pkgs_only(p))),
            PkgManager::Dnf => self.dnf.map(|p| format!("sudo dnf remove -y {} 2>/dev/null || true", pkgs_only(p))),
            PkgManager::Cargo => self.cargo.map(|p| {
                let crate_name = p.split_whitespace().last().unwrap_or(p);
                format!("cargo uninstall {crate_name} 2>/dev/null || true")
            }),
        };
        match (local_clean.is_empty(), pkg_rm) {
            (false, Some(p)) => format!("{local_clean}; {p}"),
            (false, None) => local_clean,
            (true, Some(p)) => p,
            (true, None) => "echo 'Nothing to clean up'".to_string(),
        }
    }
}

pub const STORE_CATALOG: &[StoreEntry] = &[
    // ── AI AGENTS ──────────────────────────────────────────────────────────
    StoreEntry {
        name: "Herdr",
        binary: "herdr",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Multi-agent terminal workspace for Claude, Codex & OpenCode",
        brew: Some("herdr"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://herdr.dev/install.sh | sh",
    },
    StoreEntry {
        name: "Claude Code",
        binary: "claude",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Anthropic's official terminal AI coding agent",
        brew: None,
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://claude.ai/install.sh | bash",
    },
    StoreEntry {
        name: "Gemini CLI",
        binary: "gemini",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Google's open-source terminal AI agent",
        brew: Some("gemini-cli"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; command -v npm >/dev/null 2>&1 || { echo "Install Node.js from the Store first"; exit 1; }; mkdir -p "$HOME/.local/bin"; npm install -g --prefix "$HOME/.local" @google/gemini-cli"#,
    },
    StoreEntry {
        name: "Codex CLI",
        binary: "codex",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "OpenAI's open-source terminal coding agent",
        brew: None,
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; command -v npm >/dev/null 2>&1 || { echo "Install Node.js from the Store first"; exit 1; }; mkdir -p "$HOME/.local/bin"; npm install -g --prefix "$HOME/.local" @openai/codex"#,
    },
    StoreEntry {
        name: "OpenCode",
        binary: "opencode",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Open-source multi-provider TUI coding agent",
        brew: Some("opencode"),
        apt: None,
        pacman: Some("opencode"),
        dnf: None,
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://opencode.ai/v2/install | bash",
    },
    StoreEntry {
        name: "Aider",
        binary: "aider",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Git-native AI pair programmer in your terminal",
        brew: Some("aider"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: "python3 -m pip install aider-install && aider-install",
    },
    StoreEntry {
        name: "Copilot CLI",
        binary: "copilot",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "GitHub's official Copilot agent for terminal",
        brew: None,
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; command -v npm >/dev/null 2>&1 || { echo "Install Node.js from the Store first"; exit 1; }; mkdir -p "$HOME/.local/bin"; npm install -g --prefix "$HOME/.local" @github/copilot"#,
    },
    StoreEntry {
        name: "Cline CLI",
        binary: "cline",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Open-source autonomous coding agent CLI",
        brew: None,
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; command -v npm >/dev/null 2>&1 || { echo "Install Node.js from the Store first"; exit 1; }; mkdir -p "$HOME/.local/bin"; npm install -g --prefix "$HOME/.local" cline"#,
    },
    StoreEntry {
        name: "Goose",
        binary: "goose",
        category: "AI Agents",
        kind: EntryKind::TuiApp,
        description: "Open-source extensible AI developer agent",
        brew: Some("block-goose-cli"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://github.com/block/goose/releases/download/stable/download_cli.sh | bash",
    },
    // ── LANGUAGES & RUNTIMES ───────────────────────────────────────────────
    StoreEntry {
        name: "Node.js",
        binary: "node",
        category: "Languages",
        kind: EntryKind::Language,
        description: "JavaScript runtime & npm package ecosystem",
        brew: Some("node"),
        apt: Some("nodejs npm"),
        pacman: Some("nodejs npm"),
        dnf: Some("nodejs npm"),
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://fnm.vercel.app/install | bash",
    },
    StoreEntry {
        name: "Bun",
        binary: "bun",
        category: "Languages",
        kind: EntryKind::Language,
        description: "Fast all-in-one JS/TS runtime & bundler",
        brew: Some("oven-sh/bun/bun"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://bun.sh/install | bash",
    },
    StoreEntry {
        name: "Python",
        binary: "python3",
        category: "Languages",
        kind: EntryKind::Language,
        description: "Python 3 interpreter, pip & venv toolchain",
        brew: Some("python"),
        apt: Some("python3 python3-pip python3-venv"),
        pacman: Some("python python-pip"),
        dnf: Some("python3 python3-pip"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y python3 python3-pip",
    },
    StoreEntry {
        name: "uv",
        binary: "uv",
        category: "Languages",
        kind: EntryKind::Language,
        description: "Ultra-fast Rust Python package & project manager",
        brew: Some("uv"),
        apt: None,
        pacman: Some("uv"),
        dnf: None,
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -LsSf https://astral.sh/uv/install.sh | sh",
    },
    StoreEntry {
        name: "Rust",
        binary: "rustc",
        category: "Languages",
        kind: EntryKind::Language,
        description: "Rust compiler, Cargo & Clippy via rustup",
        brew: Some("rustup"),
        apt: None,
        pacman: Some("rustup"),
        dnf: Some("rust cargo"),
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y",
    },
    StoreEntry {
        name: "Go",
        binary: "go",
        category: "Languages",
        kind: EntryKind::Language,
        description: "Go compiler and standard toolchain",
        brew: Some("go"),
        apt: Some("golang-go"),
        pacman: Some("go"),
        dnf: Some("golang"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y golang-go",
    },
    StoreEntry {
        name: "Java (JDK)",
        binary: "java",
        category: "Languages",
        kind: EntryKind::Language,
        description: "OpenJDK runtime and javac compiler",
        brew: Some("openjdk"),
        apt: Some("default-jdk"),
        pacman: Some("jdk-openjdk"),
        dnf: Some("java-latest-openjdk-devel"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y default-jdk",
    },
    StoreEntry {
        name: "C / C++",
        binary: "g++",
        category: "Languages",
        kind: EntryKind::Language,
        description: "GCC/G++, Clang, Make, and CMake build suite",
        brew: Some("gcc cmake"),
        apt: Some("build-essential cmake clang"),
        pacman: Some("base-devel cmake clang"),
        dnf: Some("gcc-c++ cmake clang"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y build-essential cmake",
    },
    StoreEntry {
        name: "Zig",
        binary: "zig",
        category: "Languages",
        kind: EntryKind::Language,
        description: "Systems programming language & C/C++ cross-compiler",
        brew: Some("zig"),
        apt: None,
        pacman: Some("zig"),
        dnf: Some("zig"),
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin" "$HOME/.local/share/zig"; arch=$(uname -m); [ "$arch" = "arm64" ] && arch="aarch64"; os=$(uname -s | tr '[:upper:]' '[:lower:]'); [ "$os" = "darwin" ] && os="macos"; tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; if command -v curl >/dev/null 2>&1; then idx=$(curl -fsSL https://ziglang.org/download/index.json); else idx=$(wget -qO- https://ziglang.org/download/index.json); fi; url=$(printf '%s' "$idx" | grep -oE "https://ziglang\.org/download/[0-9][^\" ]+zig-(${os}-${arch}|${arch}-${os})-[^\" ]+\.tar\.xz" | head -n1); [ -n "$url" ] || { echo "Could not find Zig release URL"; exit 1; }; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/zig.tar.xz"; else wget -O "$tmp/zig.tar.xz" "$url"; fi; rm -rf "$HOME/.local/share/zig"; mkdir -p "$HOME/.local/share/zig"; tar -xJf "$tmp/zig.tar.xz" --strip-components=1 -C "$HOME/.local/share/zig"; ln -sf "$HOME/.local/share/zig/zig" "$HOME/.local/bin/zig"; "$HOME/.local/bin/zig" version"#,
    },
    // ── TUI APPS & EDITORS ─────────────────────────────────────────────────
    StoreEntry {
        name: "Yazi",
        binary: "yazi",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Async Rust file manager with previews",
        brew: Some("yazi"),
        apt: None,
        pacman: Some("yazi"),
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; arch=$(uname -m); [ "$arch" = "arm64" ] && arch="aarch64"; os=$(uname -s); [ "$os" = "Linux" ] && target="${arch}-unknown-linux-musl" || target="${arch}-apple-darwin"; tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; url="https://github.com/sxyazi/yazi/releases/latest/download/yazi-${target}.zip"; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/yazi.zip"; elif command -v wget >/dev/null 2>&1; then wget -O "$tmp/yazi.zip" "$url"; else echo "Need curl or wget"; exit 1; fi; if command -v unzip >/dev/null 2>&1; then unzip -q "$tmp/yazi.zip" -d "$tmp"; elif command -v bsdtar >/dev/null 2>&1; then bsdtar -xf "$tmp/yazi.zip" -C "$tmp"; elif command -v python3 >/dev/null 2>&1; then python3 -m zipfile -e "$tmp/yazi.zip" "$tmp"; elif command -v busybox >/dev/null 2>&1; then busybox unzip -q "$tmp/yazi.zip" -d "$tmp"; else echo "Need unzip, bsdtar, or python3 to extract zip"; exit 1; fi; cp "$tmp"/yazi-*/yazi "$tmp"/yazi-*/ya "$HOME/.local/bin/" && chmod +x "$HOME/.local/bin/yazi" "$HOME/.local/bin/ya" && "$HOME/.local/bin/yazi" --version"#,
    },
    StoreEntry {
        name: "Helix",
        binary: "hx",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Modal Rust IDE with tree-sitter & LSP",
        brew: Some("helix"),
        apt: None,
        pacman: Some("helix"),
        dnf: Some("helix"),
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin" "$HOME/.local/share/helix"; arch=$(uname -m); [ "$arch" = "arm64" ] && arch="aarch64"; os=$(uname -s); [ "$os" = "Linux" ] && suf="linux" || suf="macos"; tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; if command -v curl >/dev/null 2>&1; then meta=$(curl -fsSL https://api.github.com/repos/helix-editor/helix/releases/latest); else meta=$(wget -qO- https://api.github.com/repos/helix-editor/helix/releases/latest); fi; tag=$(printf '%s' "$meta" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n1); url="https://github.com/helix-editor/helix/releases/download/${tag}/helix-${tag}-${arch}-${suf}.tar.xz"; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/hx.tar.xz"; else wget -O "$tmp/hx.tar.xz" "$url"; fi; tar -xJf "$tmp/hx.tar.xz" -C "$tmp" && cp "$tmp"/helix-*/hx "$HOME/.local/bin/hx" && chmod +x "$HOME/.local/bin/hx" && rm -rf "$HOME/.local/share/helix/runtime" && cp -r "$tmp"/helix-*/runtime "$HOME/.local/share/helix/runtime" && "$HOME/.local/bin/hx" --version"#,
    },
    StoreEntry {
        name: "Neovim",
        binary: "nvim",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Hyperextensible Vim-based code editor",
        brew: Some("neovim"),
        apt: Some("neovim"),
        pacman: Some("neovim"),
        dnf: Some("neovim"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y neovim",
    },
    StoreEntry {
        name: "Micro",
        binary: "micro",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Mouse-friendly notepad with Ctrl+C/S",
        brew: Some("micro"),
        apt: Some("micro"),
        pacman: Some("micro"),
        dnf: Some("micro"),
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; cd "$tmp"; if command -v curl >/dev/null 2>&1; then curl --proto '=https' --tlsv1.2 -fsSL https://getmic.ro | sh; else wget -qO- https://getmic.ro | sh; fi; mv "$tmp/micro" "$HOME/.local/bin/micro" && chmod +x "$HOME/.local/bin/micro" && "$HOME/.local/bin/micro" --version"#,
    },
    StoreEntry {
        name: "Glow",
        binary: "glow",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Styled terminal Markdown reader",
        brew: Some("glow"),
        apt: None,
        pacman: Some("glow"),
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; arch=$(uname -m); [ "$arch" = "aarch64" ] && arch="arm64"; os=$(uname -s); tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; if command -v curl >/dev/null 2>&1; then meta=$(curl -fsSL https://api.github.com/repos/charmbracelet/glow/releases/latest); else meta=$(wget -qO- https://api.github.com/repos/charmbracelet/glow/releases/latest); fi; url=$(printf '%s' "$meta" | grep -oiE "https://[^\"]+glow_[^\"]+_${os}_${arch}\.tar\.gz" | head -n1); [ -n "$url" ] || { echo "Could not find Glow release URL"; exit 1; }; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/glow.tar.gz"; else wget -O "$tmp/glow.tar.gz" "$url"; fi; tar -xzf "$tmp/glow.tar.gz" -C "$tmp"; bin=$(find "$tmp" -type f -name glow | head -n1); cp "$bin" "$HOME/.local/bin/glow" && chmod +x "$HOME/.local/bin/glow" && "$HOME/.local/bin/glow" --version"#,
    },
    StoreEntry {
        name: "TuiMessenger",
        binary: "tuimessenger",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "WhatsApp, Telegram, Slack, Signal & IG in one TUI",
        brew: Some("whyyor/tap/tuimessenger"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; if command -v curl >/dev/null 2>&1; then curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/whyyor/tuimessenger/main/install.sh | sh; elif command -v wget >/dev/null 2>&1; then wget -qO- https://raw.githubusercontent.com/whyyor/tuimessenger/main/install.sh | sh; else echo "Need curl or wget"; exit 1; fi"#,
    },
    StoreEntry {
        name: "W3m",
        binary: "w3m",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Lightweight terminal web browser",
        brew: Some("w3m"),
        apt: Some("w3m"),
        pacman: Some("w3m"),
        dnf: Some("w3m"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y w3m",
    },
    StoreEntry {
        name: "Termusic",
        binary: "termusic",
        category: "Apps",
        kind: EntryKind::TuiApp,
        description: "Rust terminal music player",
        brew: Some("termusic"),
        apt: None,
        pacman: Some("termusic"),
        dnf: None,
        cargo: Some("termusic"),
        fallback_cmd: "cargo install termusic",
    },
    // ── DEVOPS & GIT ───────────────────────────────────────────────────────
    StoreEntry {
        name: "Serie",
        binary: "serie",
        category: "DevOps",
        kind: EntryKind::TuiApp,
        description: "Rich graphical Git commit graph in terminal",
        brew: Some("serie"),
        apt: None,
        pacman: None,
        dnf: None,
        cargo: Some("--locked serie"),
        fallback_cmd: "cargo install --locked serie",
    },
    StoreEntry {
        name: "Lazygit",
        binary: "lazygit",
        category: "DevOps",
        kind: EntryKind::TuiApp,
        description: "Interactive terminal UI for Git",
        brew: Some("lazygit"),
        apt: None,
        pacman: Some("lazygit"),
        dnf: Some("lazygit"),
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; arch=$(uname -m); [ "$arch" = "aarch64" ] && arch="arm64"; os=$(uname -s); tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; if command -v curl >/dev/null 2>&1; then meta=$(curl -fsSL https://api.github.com/repos/jesseduffield/lazygit/releases/latest); else meta=$(wget -qO- https://api.github.com/repos/jesseduffield/lazygit/releases/latest); fi; url=$(printf '%s' "$meta" | grep -oiE "https://[^\"]+lazygit_[^\"]+_${os}_${arch}\.tar\.gz" | head -n1); [ -n "$url" ] || { echo "Could not find Lazygit release URL"; exit 1; }; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/lg.tar.gz"; else wget -O "$tmp/lg.tar.gz" "$url"; fi; tar -xzf "$tmp/lg.tar.gz" -C "$tmp" lazygit && cp "$tmp/lazygit" "$HOME/.local/bin/lazygit" && chmod +x "$HOME/.local/bin/lazygit" && "$HOME/.local/bin/lazygit" --version"#,
    },
    StoreEntry {
        name: "Lazydocker",
        binary: "lazydocker",
        category: "DevOps",
        kind: EntryKind::TuiApp,
        description: "TUI dashboard for Docker containers",
        brew: Some("lazydocker"),
        apt: None,
        pacman: Some("lazydocker"),
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; arch=$(uname -m); [ "$arch" = "aarch64" ] && arch="arm64"; os=$(uname -s); tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; if command -v curl >/dev/null 2>&1; then meta=$(curl -fsSL https://api.github.com/repos/jesseduffield/lazydocker/releases/latest); else meta=$(wget -qO- https://api.github.com/repos/jesseduffield/lazydocker/releases/latest); fi; url=$(printf '%s' "$meta" | grep -oiE "https://[^\"]+lazydocker_[^\"]+_${os}_${arch}\.tar\.gz" | head -n1); [ -n "$url" ] || { echo "Could not find Lazydocker release URL"; exit 1; }; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/ld.tar.gz"; else wget -O "$tmp/ld.tar.gz" "$url"; fi; tar -xzf "$tmp/ld.tar.gz" -C "$tmp" lazydocker && cp "$tmp/lazydocker" "$HOME/.local/bin/lazydocker" && chmod +x "$HOME/.local/bin/lazydocker" && "$HOME/.local/bin/lazydocker" --version"#,
    },
    StoreEntry {
        name: "K9s",
        binary: "k9s",
        category: "DevOps",
        kind: EntryKind::TuiApp,
        description: "Kubernetes cluster TUI manager",
        brew: Some("k9s"),
        apt: None,
        pacman: Some("k9s"),
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; arch=$(uname -m); [ "$arch" = "x86_64" ] && arch="amd64"; [ "$arch" = "aarch64" ] && arch="arm64"; os=$(uname -s); tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; url="https://github.com/derailed/k9s/releases/latest/download/k9s_${os}_${arch}.tar.gz"; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/k9s.tar.gz"; else wget -O "$tmp/k9s.tar.gz" "$url"; fi; tar -xzf "$tmp/k9s.tar.gz" -C "$tmp" k9s && cp "$tmp/k9s" "$HOME/.local/bin/k9s" && chmod +x "$HOME/.local/bin/k9s" && "$HOME/.local/bin/k9s" version"#,
    },
    StoreEntry {
        name: "GitHub CLI",
        binary: "gh",
        category: "DevOps",
        kind: EntryKind::CliTool,
        description: "Official GitHub CLI for PRs, issues & releases",
        brew: Some("gh"),
        apt: Some("gh"),
        pacman: Some("github-cli"),
        dnf: Some("gh"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y gh",
    },
    // ── CLI, DATA & SYSTEM TOOLS ───────────────────────────────────────────
    StoreEntry {
        name: "Btop",
        binary: "btop",
        category: "CLI",
        kind: EntryKind::TuiApp,
        description: "CPU, memory, disk, and network monitor",
        brew: Some("btop"),
        apt: Some("btop"),
        pacman: Some("btop"),
        dnf: Some("btop"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y btop",
    },
    StoreEntry {
        name: "Ripgrep",
        binary: "rg",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "Ultra-fast recursive regex code search",
        brew: Some("ripgrep"),
        apt: Some("ripgrep"),
        pacman: Some("ripgrep"),
        dnf: Some("ripgrep"),
        cargo: Some("ripgrep"),
        fallback_cmd: "cargo install ripgrep",
    },
    StoreEntry {
        name: "Fzf",
        binary: "fzf",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "General-purpose command-line fuzzy finder",
        brew: Some("fzf"),
        apt: Some("fzf"),
        pacman: Some("fzf"),
        dnf: Some("fzf"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y fzf",
    },
    StoreEntry {
        name: "Bat",
        binary: "bat",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "cat clone with syntax highlighting & git diff",
        brew: Some("bat"),
        apt: Some("bat"),
        pacman: Some("bat"),
        dnf: Some("bat"),
        cargo: Some("bat"),
        fallback_cmd: "cargo install bat",
    },
    StoreEntry {
        name: "SQLite",
        binary: "sqlite3",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "Embedded SQL database CLI",
        brew: Some("sqlite"),
        apt: Some("sqlite3"),
        pacman: Some("sqlite"),
        dnf: Some("sqlite"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y sqlite3",
    },
    StoreEntry {
        name: "PostgreSQL",
        binary: "psql",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "PostgreSQL interactive database client",
        brew: Some("libpq"),
        apt: Some("postgresql-client"),
        pacman: Some("postgresql-libs"),
        dnf: Some("postgresql"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y postgresql-client",
    },
    StoreEntry {
        name: "xh (HTTP)",
        binary: "xh",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "Fast Rust HTTP/REST API testing client",
        brew: Some("xh"),
        apt: None,
        pacman: Some("xh"),
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; mkdir -p "$HOME/.local/bin"; arch=$(uname -m); [ "$arch" = "arm64" ] && arch="aarch64"; os=$(uname -s); [ "$os" = "Linux" ] && target="${arch}-unknown-linux-musl" || target="${arch}-apple-darwin"; tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT; if command -v curl >/dev/null 2>&1; then meta=$(curl -fsSL https://api.github.com/repos/ducaale/xh/releases/latest); else meta=$(wget -qO- https://api.github.com/repos/ducaale/xh/releases/latest); fi; url=$(printf '%s' "$meta" | grep -oE "https://[^\"]+xh-[^\"]+${target}\.tar\.gz" | head -n1); [ -n "$url" ] || { echo "Could not find xh release URL"; exit 1; }; echo "Downloading $url ..."; if command -v curl >/dev/null 2>&1; then curl -fL "$url" -o "$tmp/xh.tar.gz"; else wget -O "$tmp/xh.tar.gz" "$url"; fi; tar -xzf "$tmp/xh.tar.gz" -C "$tmp" && cp "$tmp"/xh-*/xh "$HOME/.local/bin/xh" && chmod +x "$HOME/.local/bin/xh" && "$HOME/.local/bin/xh" --version"#,
    },
    StoreEntry {
        name: "jq",
        binary: "jq",
        category: "CLI",
        kind: EntryKind::CliTool,
        description: "Lightweight JSON command-line processor",
        brew: Some("jq"),
        apt: Some("jq"),
        pacman: Some("jq"),
        dnf: Some("jq"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y jq",
    },
    // ── ONE-CLICK DEV PACKS ────────────────────────────────────────────────
    StoreEntry {
        name: "AI Agents Pack",
        binary: "__pack_ai__",
        category: "Packs",
        kind: EntryKind::Pack,
        description: "Claude Code + Gemini CLI + OpenAI Codex CLI",
        brew: None,
        apt: None,
        pacman: None,
        dnf: None,
        cargo: None,
        fallback_cmd: r#"set -e; command -v npm >/dev/null 2>&1 || { echo "Install Node.js from the Store first"; exit 1; }; mkdir -p "$HOME/.local/bin"; npm install -g --prefix "$HOME/.local" @google/gemini-cli @openai/codex && curl --proto '=https' --tlsv1.2 -fsSL https://claude.ai/install.sh | bash"#,
    },
    StoreEntry {
        name: "Web Stack Pack",
        binary: "__pack_web__",
        category: "Packs",
        kind: EntryKind::Pack,
        description: "Node.js + Bun + Ripgrep + jq",
        brew: Some("node oven-sh/bun/bun ripgrep jq"),
        apt: Some("nodejs npm ripgrep jq unzip && (command -v bun >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -fsSL https://bun.sh/install | bash)"),
        pacman: Some("nodejs npm ripgrep jq unzip && (command -v bun >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -fsSL https://bun.sh/install | bash)"),
        dnf: Some("nodejs npm ripgrep jq unzip && (command -v bun >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -fsSL https://bun.sh/install | bash)"),
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -fsSL https://bun.sh/install | bash",
    },
    StoreEntry {
        name: "Python AI Pack",
        binary: "__pack_py__",
        category: "Packs",
        kind: EntryKind::Pack,
        description: "Python 3 + uv + Ripgrep + jq",
        brew: Some("python uv ripgrep jq"),
        apt: Some("python3 python3-pip ripgrep jq && (command -v uv >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -LsSf https://astral.sh/uv/install.sh | sh)"),
        pacman: Some("python uv ripgrep jq"),
        dnf: Some("python3 ripgrep jq && (command -v uv >/dev/null 2>&1 || curl --proto '=https' --tlsv1.2 -LsSf https://astral.sh/uv/install.sh | sh)"),
        cargo: None,
        fallback_cmd: "curl --proto '=https' --tlsv1.2 -LsSf https://astral.sh/uv/install.sh | sh",
    },
    StoreEntry {
        name: "Systems Pack",
        binary: "__pack_sys__",
        category: "Packs",
        kind: EntryKind::Pack,
        description: "C/C++ (GCC/Clang/CMake) + Btop + Ripgrep",
        brew: Some("gcc cmake btop ripgrep"),
        apt: Some("build-essential cmake btop ripgrep"),
        pacman: Some("base-devel cmake btop ripgrep"),
        dnf: Some("gcc-c++ cmake btop ripgrep"),
        cargo: None,
        fallback_cmd: "sudo apt-get install -y build-essential cmake btop ripgrep",
    },
];

pub fn filtered_store_indices(category: &str, query: &str) -> Vec<usize> {
    let q = query.trim().to_lowercase();
    STORE_CATALOG
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            let cat_ok = if category == "All" {
                true
            } else if category.eq_ignore_ascii_case("Installed") {
                e.is_installed()
            } else {
                e.category.eq_ignore_ascii_case(category)
            };
            if !cat_ok {
                return false;
            }
            if q.is_empty() {
                return true;
            }
            e.name.to_lowercase().contains(&q)
                || e.binary.to_lowercase().contains(&q)
                || e.category.to_lowercase().contains(&q)
                || e.description.to_lowercase().contains(&q)
        })
        .map(|(i, _)| i)
        .collect()
}

pub fn is_installed(bin: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if bin.is_empty() || bin.starts_with("__pack_") || bin.contains('/') || bin.contains('\\') {
        return false;
    }
    let mut dirs_to_check: Vec<PathBuf> = Vec::new();
    if let Some(home) = dirs::home_dir() {
        dirs_to_check.push(home.join(".local/bin"));
        dirs_to_check.push(home.join(".cargo/bin"));
        dirs_to_check.push(home.join(".bun/bin"));
        dirs_to_check.push(home.join("go/bin"));
        dirs_to_check.push(home.join(".opencode/bin"));
        dirs_to_check.push(home.join(".npm-global/bin"));
    }
    if let Ok(path_var) = env::var("PATH") {
        for dir in path_var.split(':') {
            if dir.is_empty() {
                continue;
            }
            let p = PathBuf::from(dir);
            if p.is_absolute() {
                dirs_to_check.push(p);
            }
        }
    }
    let names: &[&str] = if bin == "bat" {
        &["bat", "batcat"]
    } else {
        &[bin]
    };
    for dir in dirs_to_check {
        for name in names {
            let candidate = dir.join(name);
            if let Ok(meta) = std::fs::metadata(&candidate) {
                if meta.is_file() && (meta.permissions().mode() & 0o111 != 0) {
                    return true;
                }
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_command_adapts_to_package_manager() {
        let btop = STORE_CATALOG.iter().find(|e| e.binary == "btop").unwrap();
        assert_eq!(btop.install_command(PkgManager::Brew), "brew install btop");
        assert_eq!(
            btop.install_command(PkgManager::Apt),
            "sudo apt-get update && sudo apt-get install -y btop"
        );
        assert_eq!(
            btop.install_command(PkgManager::Pacman),
            "sudo pacman -S --noconfirm btop"
        );
    }

    #[test]
    fn is_installed_rejects_path_separators_and_pack_markers() {
        assert!(!is_installed(""));
        assert!(!is_installed("__pack_ai"));
        assert!(!is_installed("../sh"));
        assert!(!is_installed("nonexistent_termos_binary_xyz_99999"));

        let claude = STORE_CATALOG.iter().find(|e| e.binary == "claude").unwrap();
        assert!(claude.install_command(PkgManager::Apt).contains("claude.ai/install.sh"));

        let gemini = STORE_CATALOG.iter().find(|e| e.binary == "gemini").unwrap();
        assert!(gemini.install_command(PkgManager::Apt).contains(r#"--prefix "$HOME/.local" @google/gemini-cli"#));
    }

    #[test]
    fn category_and_search_filter_works() {
        let agents = filtered_store_indices("AI Agents", "");
        assert_eq!(agents.len(), 9);
        let langs = filtered_store_indices("Languages", "");
        assert_eq!(langs.len(), 9);
        let search_py = filtered_store_indices("All", "python");
        assert!(!search_py.is_empty());
    }

    #[test]
    fn yazi_and_helix_use_portable_installers_and_have_uninstall_commands() {
        let yazi = STORE_CATALOG.iter().find(|e| e.binary == "yazi").unwrap();
        let hx = STORE_CATALOG.iter().find(|e| e.binary == "hx").unwrap();
        let yazi_cmd = yazi.install_command(PkgManager::Apt);
        assert!(yazi_cmd.contains("unknown-linux-musl"));
        assert!(yazi_cmd.contains("python3 -m zipfile"));
        assert!(hx.install_command(PkgManager::Apt).contains("helix-editor/helix"));
        assert!(yazi.uninstall_command(PkgManager::Apt).contains(".local/bin/yazi"));
        assert!(hx.uninstall_command(PkgManager::Apt).contains(".local/bin/hx"));
        let web = STORE_CATALOG.iter().find(|e| e.binary == "__pack_web__").unwrap();
        assert_eq!(web.pack_binaries(), &["node", "bun", "rg", "jq"]);
        assert!(web.install_command(PkgManager::Apt).contains("bun.sh/install"));
        assert!(!web.uninstall_command(PkgManager::Apt).contains("bun.sh/install"));
        let sys = STORE_CATALOG.iter().find(|e| e.binary == "__pack_sys__").unwrap();
        assert_eq!(sys.pack_binaries(), &["g++", "cmake", "btop", "rg"]);
    }
}
