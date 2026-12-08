use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectRecipe {
    pub name: String,
    #[serde(default)]
    pub wallpaper: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_ws: Option<usize>,
    #[serde(default)]
    pub tile: bool,
    #[serde(default)]
    pub windows: Vec<ProjectWindowSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProjectWindowSpec {
    #[serde(default = "default_ws")]
    pub workspace: usize,
    pub app: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub w: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h: Option<u16>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub minimized: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

fn default_ws() -> usize {
    1
}

pub fn load_project_recipe(dir: &Path) -> Option<ProjectRecipe> {
    let path = dir.join(".termos.toml");
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.file_type().is_file() || meta.len() > 64 * 1024 {
        return None;
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::uid(&meta) != crate::config::current_uid() {
        return None;
    }
    let raw = crate::config::read_owned_regular_file_capped(&path, 64 * 1024).ok()?;
    let mut recipe: ProjectRecipe = toml::from_str(&raw).ok()?;
    recipe.name = crate::notifications::sanitize_ipc_text(&recipe.name)
        .chars()
        .take(64)
        .collect();
    let mut per_ws = [0usize; 4];
    let mut capped = Vec::with_capacity(recipe.windows.len().min(32));
    for mut spec in recipe.windows {
        if capped.len() >= 32 {
            break;
        }
        let ws = spec.workspace.clamp(1, 4);
        spec.workspace = ws;
        if per_ws[ws - 1] < 16 {
            per_ws[ws - 1] += 1;
            capped.push(spec);
        }
    }
    recipe.windows = capped;
    Some(recipe)
}

pub fn write_starter_recipe(dir: &Path, force: bool) -> Result<std::path::PathBuf> {
    let name = dir
        .file_name()
        .map(|s| {
            crate::notifications::sanitize_ipc_text(&s.to_string_lossy())
                .chars()
                .take(64)
                .collect::<String>()
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "project".to_string());
    let recipe = ProjectRecipe {
        name,
        wallpaper: Some("alpine".to_string()),
        active_ws: Some(1),
        tile: true,
        windows: vec![
            ProjectWindowSpec {
                workspace: 1,
                app: "Files".to_string(),
                x: None,
                y: None,
                w: None,
                h: None,
                minimized: false,
                maximized: false,
            },
            ProjectWindowSpec {
                workspace: 1,
                app: "Code".to_string(),
                x: None,
                y: None,
                w: None,
                h: None,
                minimized: false,
                maximized: false,
            },
            ProjectWindowSpec {
                workspace: 2,
                app: "Terminal".to_string(),
                x: None,
                y: None,
                w: None,
                h: None,
                minimized: false,
                maximized: false,
            },
        ],
    };
    let path = dir.join(".termos.toml");
    let clean_path = crate::notifications::sanitize_ipc_text(&path.to_string_lossy());
    let body = toml::to_string_pretty(&recipe)?;
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            anyhow::bail!("Refusing to write project recipe through symlink or non-regular file {clean_path}");
        }
        #[cfg(unix)]
        if std::os::unix::fs::MetadataExt::uid(&meta) != crate::config::current_uid() {
            anyhow::bail!("Refusing to overwrite project recipe owned by another user {clean_path}");
        }
        if !force {
            anyhow::bail!("{clean_path} already exists (use --force to overwrite)");
        }
    }
    if !force {
        let pmeta = fs::symlink_metadata(dir)?;
        if pmeta.file_type().is_symlink() || !pmeta.file_type().is_dir() {
            anyhow::bail!("Refusing to write project recipe inside symlink or non-directory");
        }
        use std::io::Write;
        #[cfg(unix)]
        use std::os::unix::fs::OpenOptionsExt;
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        opts.mode(0o644);
        match opts.open(&path) {
            Ok(mut f) => {
                if let Err(e) = f.write_all(body.as_bytes()).and_then(|_| f.sync_all()) {
                    let _ = fs::remove_file(&path);
                    return Err(e.into());
                }
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                anyhow::bail!("{clean_path} already exists (use --force to overwrite)");
            }
            Err(e) => return Err(e.into()),
        }
    }
    crate::config::atomic_write_private(&path, body.as_bytes(), 0o644, false)?;
    Ok(path)
}

pub fn save_project_recipe(dir: &Path, recipe: &ProjectRecipe) -> Result<std::path::PathBuf> {
    let path = dir.join(".termos.toml");
    let clean_path = crate::notifications::sanitize_ipc_text(&path.to_string_lossy());
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if meta.file_type().is_symlink() || !meta.file_type().is_file() {
            anyhow::bail!("Refusing to write project recipe through symlink or non-regular file {clean_path}");
        }
        #[cfg(unix)]
        if std::os::unix::fs::MetadataExt::uid(&meta) != crate::config::current_uid() {
            anyhow::bail!("Refusing to overwrite project recipe owned by another user {clean_path}");
        }
    }
    let body = toml::to_string_pretty(recipe)?;
    crate::config::atomic_write_private(&path, body.as_bytes(), 0o644, false)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_recipe_roundtrip() {
        let raw = r#"
name = "demo"
wallpaper = "skyline"
tile = true

[[windows]]
workspace = 1
app = "Files"

[[windows]]
workspace = 2
app = "Terminal"
"#;
        let parsed: ProjectRecipe = toml::from_str(raw).expect("parse recipe");
        assert_eq!(parsed.name, "demo");
        assert_eq!(parsed.wallpaper.as_deref(), Some("skyline"));
        assert_eq!(parsed.windows.len(), 2);
        assert_eq!(parsed.windows[1].workspace, 2);
        assert_eq!(parsed.windows[0].x, None);
    }

    #[test]
    fn project_recipe_preserves_window_geometry_and_active_ws() {
        let recipe = ProjectRecipe {
            name: "termos".to_string(),
            wallpaper: Some("alpine".to_string()),
            active_ws: Some(2),
            tile: false,
            windows: vec![ProjectWindowSpec {
                workspace: 1,
                app: "Terminal".to_string(),
                x: Some(0),
                y: Some(1),
                w: Some(70),
                h: Some(16),
                minimized: false,
                maximized: false,
            }],
        };
        let raw = toml::to_string_pretty(&recipe).expect("serialize");
        let parsed: ProjectRecipe = toml::from_str(&raw).expect("deserialize");
        assert_eq!(parsed, recipe);
    }
}
