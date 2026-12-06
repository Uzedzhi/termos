use crate::app::{App, AppId, BuiltInApp, WindowState, WORKSPACE_COUNT};
use crate::config::{atomic_write_private, data_dir, read_owned_regular_file_capped};
use ratatui::layout::Rect;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub active_ws: usize,
    pub wallpaper: String,
    pub workspaces: Vec<SavedWorkspace>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWorkspace {
    pub windows: Vec<SavedWindow>,
    pub focused: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedWindow {
    pub app: String,
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub minimized: bool,
    pub maximized: bool,
}

pub fn session_file_path() -> PathBuf {
    data_dir().join("session.toml")
}

pub fn save_session(app: &App) {
    let mut workspaces = Vec::with_capacity(WORKSPACE_COUNT);
    for ws in &app.workspaces {
        let windows = ws
            .windows
            .iter()
            .map(|w| {
                let r = w.rect.unwrap_or(Rect::new(8, 3, 96, 24));
                SavedWindow {
                    app: app.app_title(w.id),
                    x: r.x,
                    y: r.y,
                    w: r.width,
                    h: r.height,
                    minimized: w.minimized,
                    maximized: w.maximized,
                }
            })
            .collect();
        workspaces.push(SavedWorkspace {
            windows,
            focused: ws.focused.map(|id| app.app_title(id)),
        });
    }

    let snapshot = SavedSession {
        active_ws: app.active_ws,
        wallpaper: app.wallpaper.id_string(),
        workspaces,
    };

    let path = session_file_path();
    if let Ok(body) = toml::to_string_pretty(&snapshot) {
        let _ = atomic_write_private(&path, body.as_bytes(), 0o600, true);
    }
}

pub fn load_session() -> Option<SavedSession> {
    let path = session_file_path();
    if let Some(parent) = path.parent() {
        crate::config::check_no_symlink_parent(parent).ok()?;
        crate::config::verify_private_dir(parent).ok()?;
    }
    let raw = read_owned_regular_file_capped(&path, 256 * 1024).ok()?;
    toml::from_str(&raw).ok()
}

pub fn resolve_app_by_name(app: &App, name: &str) -> Option<AppId> {
    match name.to_lowercase().as_str() {
        "files" | "yazi" => Some(AppId::BuiltIn(BuiltInApp::Files)),
        "terminal" | "shell" | "bash" => Some(AppId::BuiltIn(BuiltInApp::Terminal)),
        "code" | "hx" | "helix" => Some(AppId::BuiltIn(BuiltInApp::Code)),
        "git" | "lazygit" | "gitui" => Some(AppId::BuiltIn(BuiltInApp::Git)),
        "monitor" => Some(AppId::BuiltIn(BuiltInApp::Monitor)),
        "notes" => Some(AppId::BuiltIn(BuiltInApp::Notes)),
        "messages" | "tuimessenger" | "chat" => Some(AppId::BuiltIn(BuiltInApp::Messages)),
        "ai" | "herdr" => Some(AppId::BuiltIn(BuiltInApp::Ai)),
        "store" => Some(AppId::BuiltIn(BuiltInApp::Store)),
        "settings" => Some(AppId::BuiltIn(BuiltInApp::Settings)),
        other => app
            .custom_apps
            .iter()
            .position(|c| c.name.to_lowercase() == other)
            .or_else(|| {
                app.custom_apps
                    .iter()
                    .position(|c| c.command.to_lowercase() == other)
            })
            .map(AppId::Custom),
    }
}

pub fn restore_into_app(app: &mut App, saved: SavedSession) {
    app.active_ws = saved.active_ws.min(WORKSPACE_COUNT - 1);
    if let Some(wp) = crate::ui::wallpaper::WallpaperKind::try_from_spec(
        &saved.wallpaper,
        &app.custom_wallpapers,
    ) {
        app.wallpaper = wp;
    }

    for (idx, sws) in saved.workspaces.into_iter().take(WORKSPACE_COUNT).enumerate() {
        let mut wins: Vec<crate::app::WindowState> = Vec::new();
        for sw in sws.windows {
            if wins.len() >= 16 {
                break;
            }
            if let Some(id) = resolve_app_by_name(app, &sw.app) {
                if wins.iter().any(|w| w.id == id) {
                    continue;
                }
                let sx = sw.x.min(1000);
                let sy = sw.y.min(300);
                let sw_w = sw.w.clamp(24, 1000);
                let sw_h = sw.h.clamp(8, 300);
                wins.push(WindowState {
                    id,
                    rect: Some(Rect::new(sx, sy, sw_w, sw_h)),
                    minimized: sw.minimized,
                    maximized: sw.maximized && !sw.minimized,
                });
            }
        }
        let resolved_focus = sws
            .focused
            .and_then(|name| resolve_app_by_name(app, &name))
            .filter(|fid| wins.iter().any(|w| w.id == *fid && !w.minimized));
        // Enforce single maximized window and keep focus on it if present
        let max_id = resolved_focus
            .filter(|fid| wins.iter().any(|w| w.id == *fid && w.maximized))
            .or_else(|| wins.iter().rev().find(|w| w.maximized).map(|w| w.id));
        if let Some(mid) = max_id {
            for w in &mut wins {
                w.maximized = w.id == mid;
            }
        }
        app.workspaces[idx].windows = wins;
        app.workspaces[idx].focused = max_id.or(resolved_focus).or_else(|| {
            app.workspaces[idx]
                .windows
                .iter()
                .rev()
                .find(|w| !w.minimized)
                .map(|w| w.id)
        });
        if let Some(fid) = app.workspaces[idx].focused {
            app.workspaces[idx].bring_to_front(fid);
        }
    }
}
