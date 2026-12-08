use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TermosConfig {
    pub general: GeneralConfig,
    pub theme: ThemeConfig,
    #[serde(default)]
    pub apps: Vec<CustomAppConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct GeneralConfig {
    pub shell: String,
    pub default_workspace: usize,
    pub mouse_enabled: bool,
    pub tick_ms: u64,
    #[serde(default = "default_wallpaper")]
    pub wallpaper: String,
    #[serde(default = "default_wallpaper_fps")]
    pub wallpaper_fps: u8,
    #[serde(default = "default_wallpaper_power_save")]
    pub wallpaper_power_save: bool,
    #[serde(default)]
    pub git_client: Option<String>,
    #[serde(default)]
    pub code_editor: Option<String>,
    #[serde(default)]
    pub pinned_builtins: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ThemeConfig {
    pub name: String,
    pub accent: String,
    pub bg: String,
    pub surface: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomAppConfig {
    pub name: String,
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub pinned: bool,
}

fn default_wallpaper() -> String {
    "alpine".to_string()
}

fn default_wallpaper_fps() -> u8 {
    20
}

fn default_wallpaper_power_save() -> bool {
    true
}

impl Default for GeneralConfig {
    fn default() -> Self {
        let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Self {
            shell,
            default_workspace: 1,
            mouse_enabled: true,
            tick_ms: 250,
            wallpaper: default_wallpaper(),
            wallpaper_fps: default_wallpaper_fps(),
            wallpaper_power_save: default_wallpaper_power_save(),
            git_client: None,
            code_editor: None,
            pinned_builtins: None,
        }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            name: "monochrome-graphite".to_string(),
            accent: "#eceff4".to_string(),
            bg: "#0c0d10".to_string(),
            surface: "#111318".to_string(),
        }
    }
}

impl Default for TermosConfig {
    fn default() -> Self {
        let shell = env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        Self {
            general: GeneralConfig {
                shell,
                default_workspace: 1,
                mouse_enabled: true,
                tick_ms: 250,
                wallpaper: default_wallpaper(),
                wallpaper_fps: default_wallpaper_fps(),
                wallpaper_power_save: default_wallpaper_power_save(),
                git_client: None,
                code_editor: None,
                pinned_builtins: None,
            },
            theme: ThemeConfig {
                name: "monochrome-graphite".to_string(),
                accent: "#eceff4".to_string(),
                bg: "#0c0d10".to_string(),
                surface: "#111318".to_string(),
            },
            apps: vec![],
        }
    }
}

#[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
pub const OPEN_NOFOLLOW_NONBLOCK: i32 = 0x8000 | 0x800;
#[cfg(all(target_os = "linux", not(any(target_arch = "aarch64", target_arch = "arm"))))]
pub const OPEN_NOFOLLOW_NONBLOCK: i32 = 0x20000 | 0x800;
#[cfg(target_os = "macos")]
pub const OPEN_NOFOLLOW_NONBLOCK: i32 = 0x0100 | 0x0004;
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub const OPEN_NOFOLLOW_NONBLOCK: i32 = 0;

#[cfg(unix)]
unsafe extern "C" {
    fn geteuid() -> u32;
}

pub fn current_uid() -> u32 {
    #[cfg(unix)]
    {
        // SAFETY: geteuid() is an always-safe, side-effect-free POSIX syscall.
        unsafe { geteuid() }
    }
    #[cfg(not(unix))]
    {
        0
    }
}

fn create_private_dir_700(dir: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .with_context(|| format!("Failed to create directory {}", sanitize_display_path(dir)))
    }
    #[cfg(not(unix))]
    {
        fs::create_dir_all(dir)
            .with_context(|| format!("Failed to create directory {}", sanitize_display_path(dir)))
    }
}

pub fn check_no_symlink_parent(dir: &Path) -> Result<()> {
    if let Some(gp) = dir.parent().filter(|p| !p.as_os_str().is_empty()) {
        if let Ok(m) = fs::symlink_metadata(gp)
            && m.file_type().is_symlink() {
                anyhow::bail!("Refusing to traverse symlinked parent directory");
            }
        if let Some(ggp) = gp.parent().filter(|p| !p.as_os_str().is_empty() && *p != Path::new("/"))
            && let Ok(m) = fs::symlink_metadata(ggp)
                && m.file_type().is_symlink() {
                    anyhow::bail!("Refusing to traverse symlinked ancestor directory");
                }
    }
    Ok(())
}

pub fn config_base_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .map(|d| d.join("termos"))
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/termos-cfg-{}", current_uid())));
    let _ = ensure_private_dir(&dir, &dir);
    dir
}

pub fn config_path() -> Result<PathBuf> {
    let dir = dirs::config_dir()
        .context("Unable to resolve XDG config directory")?
        .join("termos");
    Ok(dir.join("config.toml"))
}

pub fn data_dir() -> PathBuf {
    let dir = dirs::data_dir()
        .map(|d| d.join("termos"))
        .unwrap_or_else(|| PathBuf::from(format!("/tmp/termos-{}", current_uid())));
    let _ = ensure_private_dir(&dir, &dir);
    dir
}

pub fn sanitize_display_path(path: &Path) -> String {
    crate::notifications::sanitize_ipc_text(&path.to_string_lossy())
        .chars()
        .take(256)
        .collect()
}

pub fn verify_private_dir_readonly(dir: &Path) -> Result<()> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let pmeta = fs::symlink_metadata(dir)
        .with_context(|| format!("Failed to stat directory {}", sanitize_display_path(dir)))?;
    if pmeta.file_type().is_symlink() || !pmeta.file_type().is_dir() {
        anyhow::bail!("Refusing to use symlinked or non-directory path");
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::uid(&pmeta) != current_uid() {
        anyhow::bail!("Refusing to use directory owned by another user");
    }
    Ok(())
}

pub fn verify_private_dir(dir: &Path) -> Result<()> {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(OPEN_NOFOLLOW_NONBLOCK)
        .open(dir)
        .with_context(|| format!("Failed to open directory {}", sanitize_display_path(dir)))?;
    let pmeta = file.metadata()?;
    if !pmeta.file_type().is_dir() {
        anyhow::bail!("Refusing to use non-directory path");
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::uid(&pmeta) != current_uid() {
        anyhow::bail!("Refusing to use directory owned by another user");
    }
    if pmeta.permissions().mode() & 0o077 != 0 {
        file.set_permissions(fs::Permissions::from_mode(0o700))
            .with_context(|| {
                format!(
                    "Failed to restrict permissions on {}",
                    sanitize_display_path(dir)
                )
            })?;
    }
    Ok(())
}

pub fn ensure_private_dir(root: &Path, leaf: &Path) -> Result<()> {
    check_no_symlink_parent(root)?;
    match fs::symlink_metadata(root) {
        Ok(_) => verify_private_dir(root)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            create_private_dir_700(root)?;
            verify_private_dir(root)?;
        }
        Err(e) => {
            return Err(e).with_context(|| {
                format!("Failed to stat directory {}", sanitize_display_path(root))
            });
        }
    }
    if leaf != root {
        check_no_symlink_parent(leaf)?;
        match fs::symlink_metadata(leaf) {
            Ok(_) => verify_private_dir(leaf)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                create_private_dir_700(leaf)?;
                verify_private_dir(leaf)?;
            }
            Err(e) => {
                return Err(e).with_context(|| {
                    format!("Failed to stat directory {}", sanitize_display_path(leaf))
                });
            }
        }
    }
    Ok(())
}

pub fn load_or_init_config() -> Result<TermosConfig> {
    let path = config_path()?;
    if let Some(parent) = path.parent()
        && fs::symlink_metadata(parent).is_ok() {
            verify_private_dir(parent)?;
        }
    match fs::symlink_metadata(&path) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_file() {
                anyhow::bail!(
                    "Refusing to load or overwrite symlinked config {}",
                    sanitize_display_path(&path)
                );
            }
            load_config(&path)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut cfg = TermosConfig::default();
            cfg.sanitize();
            save_config(&path, &cfg)?;
            Ok(cfg)
        }
        Err(e) => Err(e).with_context(|| {
            format!("Failed to inspect config {}", sanitize_display_path(&path))
        }),
    }
}


pub fn atomic_write_private(
    path: &Path,
    data: &[u8],
    mode: u32,
    private_parent: bool,
) -> Result<()> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

    let clean_path = sanitize_display_path(path);
    if let Ok(meta) = fs::symlink_metadata(path) {
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            anyhow::bail!("Refusing to overwrite symlink or non-regular file {clean_path}");
        }
        #[cfg(unix)]
        if std::os::unix::fs::MetadataExt::uid(&meta) != current_uid() {
            anyhow::bail!("Refusing to overwrite file owned by another user {clean_path}");
        }
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let clean_parent = sanitize_display_path(parent);
    if private_parent {
        ensure_private_dir(parent, parent)?;
    } else {
        let pmeta = fs::symlink_metadata(parent)
            .with_context(|| format!("Failed to stat directory {clean_parent}"))?;
        if pmeta.file_type().is_symlink() || !pmeta.file_type().is_dir() {
            anyhow::bail!("Refusing to write inside symlink or non-directory {clean_parent}");
        }
    }

    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let mut tmp_path = None;
    let mut file = None;
    for _ in 0..32 {
        let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(".termos.tmp.{pid}.{nanos}.{seq}"));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&candidate)
        {
            Ok(f) => {
                tmp_path = Some(candidate);
                file = Some(f);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => {
                return Err(e).with_context(|| {
                    format!("Failed to create temp file in {clean_parent}")
                });
            }
        }
    }
    let (tmp, mut file) = match (tmp_path, file) {
        (Some(t), Some(f)) => (t, f),
        _ => anyhow::bail!("Failed to allocate unique temp file in {clean_parent}"),
    };
    if let Err(e) = file.write_all(data).and_then(|_| file.sync_all()) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    drop(file);
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e.into());
    }
    Ok(())
}

fn read_regular_bytes_capped_inner(
    path: &Path,
    max_bytes: u64,
    require_owner: bool,
) -> Result<Vec<u8>> {
    let clean = sanitize_display_path(path);
    let lmeta = fs::symlink_metadata(path)
        .with_context(|| format!("Failed to stat {clean}"))?;
    if lmeta.file_type().is_symlink() || !lmeta.file_type().is_file() {
        anyhow::bail!("Refusing to read symlink or non-regular file");
    }
    if lmeta.len() > max_bytes {
        anyhow::bail!("File exceeds {} byte safety cap", max_bytes);
    }
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(OPEN_NOFOLLOW_NONBLOCK)
        .open(path)
        .with_context(|| format!("Failed to open {clean}"))?;
    let meta = file.metadata()?;
    if !meta.file_type().is_file() {
        anyhow::bail!("Refusing to read non-regular file");
    }
    #[cfg(unix)]
    if require_owner && std::os::unix::fs::MetadataExt::uid(&meta) != current_uid() {
        anyhow::bail!("Refusing to read file owned by another user");
    }
    if meta.len() > max_bytes {
        anyhow::bail!("File exceeds {} byte safety cap", max_bytes);
    }
    let mut buf = Vec::new();
    file.take(max_bytes + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > max_bytes {
        anyhow::bail!("File exceeded {} byte safety cap while reading", max_bytes);
    }
    Ok(buf)
}

pub fn read_owned_regular_bytes_capped(path: &Path, max_bytes: u64) -> Result<Vec<u8>> {
    read_regular_bytes_capped_inner(path, max_bytes, true)
}

pub fn read_owned_regular_file_capped(path: &Path, max_bytes: u64) -> Result<String> {
    let buf = read_regular_bytes_capped_inner(path, max_bytes, true)?;
    String::from_utf8(buf).context("File is not valid UTF-8")
}

impl TermosConfig {
    pub fn sanitize(&mut self) {
        self.general.tick_ms = self.general.tick_ms.clamp(50, 5_000);
        self.general.default_workspace = self.general.default_workspace.clamp(1, 4);
        self.general.wallpaper_fps = self.general.wallpaper_fps.min(30);
        self.general.wallpaper = crate::notifications::sanitize_ipc_text(&self.general.wallpaper)
            .chars()
            .take(128)
            .collect();
        self.general.git_client = self.general.git_client.as_deref().map(|s| {
            crate::notifications::sanitize_ipc_text(s)
                .chars()
                .take(64)
                .collect()
        });
        self.general.code_editor = self
            .general
            .code_editor
            .as_deref()
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| matches!(s.as_str(), "hx" | "nvim" | "micro"));
        self.theme.name = crate::notifications::sanitize_ipc_text(&self.theme.name)
            .chars()
            .take(64)
            .collect();
        self.theme.accent = crate::notifications::sanitize_ipc_text(&self.theme.accent)
            .chars()
            .take(32)
            .collect();
        self.theme.bg = crate::notifications::sanitize_ipc_text(&self.theme.bg)
            .chars()
            .take(32)
            .collect();
        self.theme.surface = crate::notifications::sanitize_ipc_text(&self.theme.surface)
            .chars()
            .take(32)
            .collect();
        let shell_clean = self.general.shell.trim();
        if shell_clean.is_empty() || shell_clean.chars().any(|c| c.is_control()) {
            self.general.shell = "/bin/bash".to_string();
        } else {
            self.general.shell = shell_clean.chars().take(256).collect();
        }
        for app in &mut self.apps {
            app.command = crate::notifications::sanitize_ipc_text(&app.command)
                .chars()
                .take(256)
                .collect();
        }
        self.apps.retain(|a| {
            let cmd = a.command.trim();
            !cmd.is_empty()
                && !std::path::Path::new(cmd)
                    .components()
                    .any(|c| matches!(c, std::path::Component::ParentDir))
        });
        self.apps.truncate(64);
        let mut seen_names = std::collections::HashSet::new();
        for app in &mut self.apps {
            app.args.truncate(64);
            app.args.retain(|arg| !arg.contains('\0'));
            for arg in &mut app.args {
                if arg.len() > 4096 {
                    let mut end = 4096;
                    while end > 0 && !arg.is_char_boundary(end) {
                        end -= 1;
                    }
                    arg.truncate(end);
                }
            }
            let mut base_name: String = crate::notifications::sanitize_ipc_text(&app.name)
                .chars()
                .take(64)
                .collect();
            if base_name.is_empty() {
                base_name = app.command.chars().take(32).collect();
            }
            let mut candidate = base_name.clone();
            let mut suffix = 2usize;
            while !seen_names.insert(candidate.to_lowercase()) {
                let tag = format!(" ({suffix})");
                let keep = 64usize.saturating_sub(tag.len());
                candidate = format!("{}{tag}", base_name.chars().take(keep).collect::<String>());
                suffix += 1;
            }
            app.name = candidate;
            app.description = crate::notifications::sanitize_ipc_text(&app.description)
                .chars()
                .take(256)
                .collect();
        }
    }
}

pub fn load_config(path: &Path) -> Result<TermosConfig> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        check_no_symlink_parent(parent)?;
        verify_private_dir(parent)?;
    }
    let raw = read_owned_regular_file_capped(path, 256 * 1024)?;
    let mut parsed: TermosConfig = toml::from_str(&raw)
        .with_context(|| format!("Failed to parse {}", sanitize_display_path(path)))?;
    parsed.sanitize();
    Ok(parsed)
}

pub fn load_config_readonly(path: &Path) -> Result<TermosConfig> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        check_no_symlink_parent(parent)?;
        verify_private_dir_readonly(parent)?;
    }
    let raw = read_owned_regular_file_capped(path, 256 * 1024)?;
    let mut parsed: TermosConfig = toml::from_str(&raw)
        .with_context(|| format!("Failed to parse {}", sanitize_display_path(path)))?;
    parsed.sanitize();
    Ok(parsed)
}

pub fn save_config(path: &Path, cfg: &TermosConfig) -> Result<()> {
    let body = toml::to_string_pretty(cfg)?;
    atomic_write_private(path, body.as_bytes(), 0o600, true)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_roundtrip_with_custom_apps_and_wallpaper() {
        let mut cfg = TermosConfig::default();
        assert!(cfg.apps.is_empty());
        cfg.apps.push(CustomAppConfig {
            name: "Btop".to_string(),
            command: "btop".to_string(),
            args: vec![],
            description: "Monitor".to_string(),
            pinned: true,
        });
        let raw = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: TermosConfig = toml::from_str(&raw).expect("deserialize");
        assert_eq!(cfg, parsed);
        assert_eq!(parsed.general.wallpaper, "alpine");
        assert_eq!(parsed.apps.len(), 1);
        assert_eq!(parsed.apps[0].name, "Btop");
        assert!(parsed.apps[0].pinned);
    }

    #[test]
    fn sanitize_deduplicates_3_plus_and_drops_zwsp_and_parent_dir() {
        let mut cfg = TermosConfig {
            apps: vec![
            CustomAppConfig { name: "Foo".into(), command: "htop".into(), args: vec![], description: "".into(), pinned: false },
            CustomAppConfig { name: "Foo".into(), command: "btop".into(), args: vec![], description: "".into(), pinned: false },
            CustomAppConfig { name: "Foo".into(), command: "top".into(), args: vec![], description: "".into(), pinned: false },
            CustomAppConfig { name: "Zero".into(), command: "\u{200B}\u{FEFF}".into(), args: vec![], description: "".into(), pinned: false },
            CustomAppConfig { name: "Trav".into(), command: "/opt/tools/../app/demo".into(), args: vec![], description: "".into(), pinned: false },
        ],
            ..TermosConfig::default()
        };
        cfg.sanitize();
        assert_eq!(cfg.apps.len(), 3);
        let names: Vec<&str> = cfg.apps.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["Foo", "Foo (2)", "Foo (3)"]);
    }

    #[test]
    fn sanitize_clamps_wallpaper_fps_and_defaults_power_save() {
        let mut cfg = TermosConfig::default();
        assert_eq!(cfg.general.wallpaper_fps, 20);
        assert!(cfg.general.wallpaper_power_save);

        cfg.general.wallpaper_fps = 120;
        cfg.sanitize();
        assert_eq!(cfg.general.wallpaper_fps, 30);

        cfg.general.wallpaper_fps = 0;
        cfg.general.wallpaper_power_save = false;
        let raw = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: TermosConfig = toml::from_str(&raw).expect("deserialize");
        assert_eq!(parsed.general.wallpaper_fps, 0);
        assert!(!parsed.general.wallpaper_power_save);
    }
}
