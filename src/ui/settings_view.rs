use crate::app::App;
use crate::store::is_installed;
use crate::theme::{self, ThemePreset};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;


pub fn draw_settings_view(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    if area.width < 44 || area.height < 21 {
        frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);
        if area.width >= 16 && area.height >= 2 {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    " Resize Settings (min 44×21)",
                    Style::default().fg(pal.fg_muted),
                )),
                Rect::new(area.x, area.y + area.height / 2, area.width, 1),
            );
        }
        return;
    }

    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Header ribbon
            Constraint::Length(1), // Hairline
            Constraint::Length(6), // Theme preset cards
            Constraint::Length(5), // Wallpaper selector
            Constraint::Length(4), // Code Editor selector
            Constraint::Min(5),    // Workspace actions + System info
        ])
        .split(area);

    // Header
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_alt)), rows[0]);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ◈ ", Style::default().fg(pal.accent)),
            Span::styled(
                "termos Settings",
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "   Changes apply live and save to ~/.config/termos/config.toml",
                Style::default().fg(pal.fg_muted),
            ),
        ])),
        rows[0],
    );

    frame.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(rows[1].width as usize),
            Style::default().fg(pal.border_dim),
        )),
        rows[1],
    );

    // Section 1: Theme Presets
    let sec1 = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(4)])
        .split(Rect::new(rows[2].x + 2, rows[2].y + 1, rows[2].width.saturating_sub(4), rows[2].height.saturating_sub(1)));

    frame.render_widget(
        Paragraph::new(Span::styled(
            "Color Theme",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        )),
        sec1[0],
    );

    let card_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
            Constraint::Percentage(25),
        ])
        .split(sec1[1]);

    let active_preset = theme::current_preset();
    for (i, preset) in ThemePreset::ALL.iter().enumerate() {
        let card = Rect::new(
            card_cols[i].x,
            card_cols[i].y,
            card_cols[i].width.saturating_sub(1),
            card_cols[i].height,
        );
        app.hits.settings_theme_btns.push((card, *preset));
        let is_active = *preset == active_preset;
        let p_pal = theme::palette_for(*preset);

        let blk = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if is_active {
                pal.accent
            } else {
                pal.border_dim
            }))
            .style(Style::default().bg(p_pal.win_alt));
        let inner = blk.inner(card);
        frame.render_widget(blk, card);

        let lines = vec![
            Line::from(vec![
                Span::styled(
                    if is_active { " ◉ " } else { " ○ " },
                    Style::default().fg(if is_active { theme::GREEN } else { p_pal.fg_muted }),
                ),
                Span::styled(
                    preset.name(),
                    Style::default()
                        .fg(p_pal.fg)
                        .add_modifier(if is_active { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ]),
            Line::from(vec![
                Span::styled("   ", Style::default()),
                Span::styled("██", Style::default().fg(p_pal.topbar_bg)),
                Span::styled("██", Style::default().fg(p_pal.tb_active_bg)),
                Span::styled("██", Style::default().fg(p_pal.accent)),
                Span::styled("██", Style::default().fg(theme::GREEN)),
            ]),
        ];
        frame.render_widget(Paragraph::new(lines), inner);
    }

    // Section 2: Wallpapers
    let sec2 = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(1)])
        .split(Rect::new(rows[3].x + 2, rows[3].y + 1, rows[3].width.saturating_sub(4), rows[3].height.saturating_sub(1)));

    frame.render_widget(
        Paragraph::new(Span::styled(
            "Desktop Wallpaper",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        )),
        sec2[0],
    );

    // Motion / FPS selector on sec2[1]
    {
        let mut fx = sec2[1].x;
        let fy = sec2[1].y;
        let max_x = sec2[1].x.saturating_add(sec2[1].width);
        let lbl = "Motion ";
        let lw = lbl.chars().count() as u16;
        if fx + lw < max_x {
            frame.render_widget(
                Paragraph::new(Span::styled(lbl, Style::default().fg(pal.fg_muted))),
                Rect::new(fx, fy, lw, 1),
            );
            fx += lw;
        }
        let active_fps = app.config.general.wallpaper_fps;
        for (fps, pill) in [
            (0u8, " Off "),
            (10u8, " 10 FPS "),
            (20u8, " 20 FPS "),
            (30u8, " 30 FPS "),
        ] {
            let bw = pill.chars().count() as u16;
            if fx + bw > max_x {
                break;
            }
            let r = Rect::new(fx, fy, bw, 1);
            app.hits.settings_fps_btns.push((r, fps));
            let st = if active_fps == fps {
                Style::default()
                    .bg(pal.pill_bg)
                    .fg(pal.pill_fg)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().bg(pal.keycap_bg).fg(pal.fg_dim)
            };
            frame.render_widget(Paragraph::new(Span::styled(pill, st)), r);
            fx += bw + 1;
        }
        if active_fps > 0 && app.wallpaper.is_animated() {
            let status = if let Some(reason) = app.wallpaper_pause_reason() {
                Some(format!(" · Auto-paused ({reason})"))
            } else if app.effective_wallpaper_fps() < active_fps {
                Some(format!(" · Eco ({} FPS)", app.effective_wallpaper_fps()))
            } else {
                None
            };
            if let Some(status) = status {
                let rem = max_x.saturating_sub(fx);
                if rem >= 6 {
                    frame.render_widget(
                        Paragraph::new(Span::styled(
                            status.chars().take(rem as usize).collect::<String>(),
                            Style::default().fg(pal.fg_muted),
                        )),
                        Rect::new(fx, fy, rem, 1),
                    );
                }
            }
        }
    }

    let mut wp_options: Vec<(String, String)> = vec![
        ("contour".to_string(), " ◌ Contour ".to_string()),
        ("starfield".to_string(), " ✦ Starfield ".to_string()),
        ("minimal".to_string(), " ▤ Minimal ".to_string()),
        ("alpine".to_string(), " ◈ Alpine ".to_string()),
        ("matrix".to_string(), " ░ Matrix ".to_string()),
        ("nebula".to_string(), " ◉ Nebula ".to_string()),
    ];
    for p in &app.custom_wallpapers {
        if let Some(fname) = p.file_name().and_then(|s| s.to_str()) {
            let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(fname);
            let short: String = stem.chars().take(12).collect();
            wp_options.push((fname.to_string(), format!(" ▣ {short} ")));
        }
    }
    let mut x = sec2[2].x;
    let mut y = sec2[2].y;
    let active_wp_id = app.wallpaper.id_string().to_lowercase();
    for (slug, label) in wp_options {
        let w = label.chars().count() as u16;
        if x > sec2[2].x && x.saturating_add(w) > sec2[2].x.saturating_add(sec2[2].width) {
            x = sec2[2].x;
            y = y.saturating_add(1);
        }
        if y >= sec2[2].y.saturating_add(sec2[2].height) {
            break;
        }
        let draw_w = w.min(sec2[2].x.saturating_add(sec2[2].width).saturating_sub(x));
        if draw_w == 0 {
            continue;
        }
        let r = Rect::new(x, y, draw_w, 1);
        let active = active_wp_id == slug.to_lowercase();
        app.hits.settings_wp_btns.push((r, slug));
        let style = if active {
            Style::default()
                .bg(pal.pill_bg)
                .fg(pal.pill_fg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(pal.keycap_bg).fg(pal.fg_dim)
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), r);
        x += w + 2;
    }

    // Section 3: Code Editor Selector
    let sec_ed = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1), Constraint::Min(1)])
        .split(Rect::new(rows[4].x + 2, rows[4].y + 1, rows[4].width.saturating_sub(4), rows[4].height.saturating_sub(1)));

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                "Code Editor ",
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                "(click to switch or install — or press Alt+Shift+C in Code)",
                Style::default().fg(pal.fg_muted),
            ),
        ])),
        sec_ed[0],
    );

    let ed_options = [
        ("hx", "Helix (hx)"),
        ("nvim", "Neovim (nvim)"),
        ("micro", "Micro (micro)"),
    ];
    let mut ex = sec_ed[2].x;
    let mut ey = sec_ed[2].y;
    let active_ed = app.config.general.code_editor.as_deref();
    for (bin, name) in ed_options {
        let inst = is_installed(bin);
        let is_active = active_ed == Some(bin);
        let icon = if is_active { "◉" } else if inst { "●" } else { "○" };
        let label = format!(" {icon} {name} ");
        let w = label.chars().count() as u16;
        if ex > sec_ed[2].x && ex.saturating_add(w) > sec_ed[2].x.saturating_add(sec_ed[2].width) {
            ex = sec_ed[2].x;
            ey = ey.saturating_add(1);
        }
        if ey >= sec_ed[2].y.saturating_add(sec_ed[2].height) {
            break;
        }
        let draw_w = w.min(sec_ed[2].x.saturating_add(sec_ed[2].width).saturating_sub(ex));
        if draw_w > 0 {
            let r = Rect::new(ex, ey, draw_w, 1);
            app.hits.settings_editor_btns.push((r, bin));
            let style = if is_active {
                Style::default()
                    .bg(pal.pill_bg)
                    .fg(pal.pill_fg)
                    .add_modifier(Modifier::BOLD)
            } else if inst {
                Style::default().bg(pal.keycap_bg).fg(pal.fg)
            } else {
                Style::default().bg(pal.keycap_bg).fg(theme::AMBER)
            };
            frame.render_widget(Paragraph::new(Span::styled(label, style)), r);
            ex += draw_w + 2;
        }
    }

    // Section 4: Layout Actions + System Summary
    let btn_rows = if rows[5].width < 58 { 3 } else { 2 };
    let sec3 = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(btn_rows),
            Constraint::Min(3),
        ])
        .split(Rect::new(rows[5].x + 2, rows[5].y + 1, rows[5].width.saturating_sub(4), rows[5].height.saturating_sub(1)));

    frame.render_widget(
        Paragraph::new(Span::styled(
            "Workspace & Environment",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        )),
        sec3[0],
    );

    let action_btns = [
        ("tile", " ◫ Auto-Tile (Alt+G) "),
        ("project", " ⊞ Switch Project (Alt+P) "),
        ("save_layout", " ▤ Save .termos.toml "),
        ("add_app", " + Add Custom App "),
        ("help", " ? Shortcuts (Alt+H) "),
    ];
    let mut ax = sec3[1].x;
    let mut ay = sec3[1].y;
    for (id, label) in action_btns {
        let w = label.chars().count() as u16;
        if ax > sec3[1].x && ax + w > sec3[1].x + sec3[1].width {
            ax = sec3[1].x;
            ay += 1;
        }
        if ay >= sec3[1].y + sec3[1].height {
            break;
        }
        let draw_w = w.min((sec3[1].x + sec3[1].width).saturating_sub(ax));
        if draw_w > 0 {
            let r = Rect::new(ax, ay, draw_w, 1);
            app.hits.settings_action_btns.push((r, id));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    label,
                    Style::default().bg(pal.keycap_bg).fg(pal.fg_dim),
                )),
                r,
            );
            ax += draw_w + 2;
        }
    }

    let herdr_status = if is_installed("herdr") {
        Span::styled("● Installed", Style::default().fg(theme::GREEN))
    } else {
        Span::styled("○ Not installed (Install via AI or Store)", Style::default().fg(theme::AMBER))
    };

    let info = vec![
        Line::from(vec![
            Span::styled("Version     ", Style::default().fg(pal.fg_muted)),
            Span::styled(format!("termos v{}", env!("CARGO_PKG_VERSION")), Style::default().fg(pal.fg)),
        ]),
        Line::from(vec![
            Span::styled("Host        ", Style::default().fg(pal.fg_muted)),
            Span::styled(
                format!("{} (Linux {})", app.telemetry.hostname, app.telemetry.kernel),
                Style::default().fg(pal.fg_dim),
            ),
        ]),
        Line::from(vec![
            Span::styled("AI Runtime  ", Style::default().fg(pal.fg_muted)),
            Span::styled("Herdr  ", Style::default().fg(pal.fg)),
            herdr_status,
        ]),
    ];
    frame.render_widget(Paragraph::new(info), sec3[2]);
}

pub fn draw_ai_install_card(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let box_w = area.width.min(64);
    let box_h = area.height.min(13);
    let card = Rect::new(
        area.x + area.width.saturating_sub(box_w) / 2,
        area.y + area.height.saturating_sub(box_h) / 2,
        box_w,
        box_h,
    );

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .style(Style::default().bg(pal.win_alt));
    let inner = blk.inner(card);
    frame.render_widget(blk, card);

    let lines = vec![
        Line::from(vec![
            Span::styled(" ◈ ", Style::default().fg(pal.accent)),
            Span::styled(
                "AI Workspace — Powered by Herdr",
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            " Run Claude Code, Codex, OpenCode & Gemini CLI side by side",
            Style::default().fg(pal.fg_dim),
        )),
        Line::from(Span::styled(
            " with live agent status (working / blocked / idle) & splits.",
            Style::default().fg(pal.fg_dim),
        )),
        Line::from(""),
        Line::from(Span::styled(
            " Herdr is not installed yet on this machine.",
            Style::default().fg(theme::AMBER),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);

    if inner.height >= 9 {
        let btn_lbl = " + Install Herdr via Store ";
        let bw = (btn_lbl.chars().count() as u16).min(inner.width.saturating_sub(2));
        if bw < 4 {
            return;
        }
        let br = Rect::new(inner.x + 1, inner.y + 8, bw, 1);
        app.hits.ai_install_btn = Some(br);
        frame.render_widget(
            Paragraph::new(Span::styled(
                btn_lbl,
                Style::default()
                    .bg(pal.pill_bg)
                    .fg(pal.pill_fg)
                    .add_modifier(Modifier::BOLD),
            )),
            br,
        );
    }
}

pub fn draw_yazi_install_card(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let box_w = area.width.min(64);
    let box_h = area.height.min(13);
    let card = Rect::new(
        area.x + area.width.saturating_sub(box_w) / 2,
        area.y + area.height.saturating_sub(box_h) / 2,
        box_w,
        box_h,
    );

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .style(Style::default().bg(pal.win_alt));
    let inner = blk.inner(card);
    frame.render_widget(blk, card);

    let lines = vec![
        Line::from(vec![
            Span::styled(" ▤ ", Style::default().fg(pal.accent)),
            Span::styled(
                "Files — Powered by Yazi",
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            " Fast async terminal file manager with instant previews",
            Style::default().fg(pal.fg_dim),
        )),
        Line::from(Span::styled(
            " and click-to-open integration with your Code editor.",
            Style::default().fg(pal.fg_dim),
        )),
        Line::from(""),
        Line::from(Span::styled(
            " Yazi is not installed yet on this machine.",
            Style::default().fg(theme::AMBER),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);

    if inner.height >= 9 {
        let btn_lbl = " + Install Yazi via Store (Enter) ";
        let bw = (btn_lbl.chars().count() as u16).min(inner.width.saturating_sub(2));
        if bw < 4 {
            return;
        }
        let br = Rect::new(inner.x + 1, inner.y + 8, bw, 1);
        app.hits.files_install_btn = Some(br);
        frame.render_widget(
            Paragraph::new(Span::styled(
                btn_lbl,
                Style::default()
                    .bg(pal.pill_bg)
                    .fg(pal.pill_fg)
                    .add_modifier(Modifier::BOLD),
            )),
            br,
        );
    }
}

pub fn draw_code_picker_card(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let box_w = area.width.min(68);
    let box_h = area.height.min(15);
    let card = Rect::new(
        area.x + area.width.saturating_sub(box_w) / 2,
        area.y + area.height.saturating_sub(box_h) / 2,
        box_w,
        box_h,
    );

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .style(Style::default().bg(pal.win_alt));
    let inner = blk.inner(card);
    frame.render_widget(blk, card);

    if inner.width < 20 || inner.height < 7 {
        return;
    }

    let has_running = app.ptys.contains_key(&crate::app::AppId::BuiltIn(crate::app::BuiltInApp::Code));
    let sub = if has_running {
        " Switch editor (press 1-3 or click, Esc to return to current editor):"
    } else {
        " Pick an editor to launch (press 1-3 or click). Switch anytime via Alt+Shift+C:"
    };
    let hdr = vec![
        Line::from(vec![
            Span::styled(" ◈ ", Style::default().fg(pal.accent)),
            Span::styled(
                "Choose your Code Editor",
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(sub, Style::default().fg(pal.fg_dim))),
    ];
    frame.render_widget(
        Paragraph::new(hdr),
        Rect::new(inner.x, inner.y, inner.width, 3),
    );

    let editors = [
        ("1", "hx", "Helix", "Modal Rust IDE with tree-sitter & LSP"),
        ("2", "nvim", "Neovim", "Extensible Vim-based code editor"),
        ("3", "micro", "Micro", "Mouse-friendly editor with Ctrl+C/S"),
    ];

    for (i, (key, bin, name, desc)) in editors.iter().enumerate() {
        let y = inner.y + 4 + (i as u16) * 2;
        if y >= inner.y + inner.height.saturating_sub(1) {
            break;
        }
        let installed = is_installed(bin);
        let is_current = app.config.general.code_editor.as_deref() == Some(*bin);
        let row = Rect::new(inner.x + 1, y, inner.width.saturating_sub(2), 1);
        app.hits.code_picker_btns.push((row, *bin));

        let badge = if is_current && installed {
            " Active "
        } else if installed {
            " Use "
        } else {
            " Install "
        };
        let bw = badge.len() as u16;
        let left_w = row.width.saturating_sub(bw + 1);
        let desc_max = left_w.saturating_sub(24) as usize;
        let desc_s: String = desc.chars().take(desc_max).collect();

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!(" {key} "),
                    Style::default()
                        .bg(pal.keycap_bg)
                        .fg(pal.fg)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" {:<7} ", name),
                    Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    if installed { "● " } else { "○ " },
                    Style::default().fg(if installed { theme::GREEN } else { theme::AMBER }),
                ),
                Span::styled(desc_s, Style::default().fg(pal.fg_muted)),
            ])),
            Rect::new(row.x, row.y, left_w, 1),
        );
        if row.width > bw + 4 {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    badge,
                    if installed {
                        Style::default()
                            .bg(pal.pill_bg)
                            .fg(pal.pill_fg)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                            .bg(pal.keycap_bg)
                            .fg(theme::AMBER)
                            .add_modifier(Modifier::BOLD)
                    },
                )),
                Rect::new(row.x + row.width - bw, row.y, bw, 1),
            );
        }
    }
}


pub fn draw_messages_install_card(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let box_w = area.width.min(64);
    let box_h = area.height.min(13);
    let card = Rect::new(
        area.x + area.width.saturating_sub(box_w) / 2,
        area.y + area.height.saturating_sub(box_h) / 2,
        box_w,
        box_h,
    );

    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .style(Style::default().bg(pal.win_alt));
    let inner = blk.inner(card);
    frame.render_widget(blk, card);

    if inner.width < 20 || inner.height < 6 {
        return;
    }

    let lines = vec![
        Line::from(vec![
            Span::styled(" ✉ ", Style::default().fg(pal.accent)),
            Span::styled(
                "Messages — TuiMessenger",
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            " WhatsApp, Telegram, Slack, Signal, Instagram & Messenger",
            Style::default().fg(pal.fg_dim),
        )),
        Line::from(Span::styled(
            " in one local terminal app (uses Yazi as its file picker).",
            Style::default().fg(pal.fg_muted),
        )),
        Line::from(""),
        Line::from(Span::styled(
            " TuiMessenger is not installed yet.",
            Style::default().fg(theme::AMBER),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines),
        Rect::new(inner.x, inner.y, inner.width, inner.height.saturating_sub(2)),
    );

    let btn_lbl = " + Install TuiMessenger via Store (Enter) ";
    let bw = (btn_lbl.chars().count() as u16).min(inner.width.saturating_sub(2));
    if inner.height >= 2 && bw > 4 {
        let bx = inner.x + inner.width.saturating_sub(bw) / 2;
        let by = inner.y + inner.height.saturating_sub(2);
        let br = Rect::new(bx, by, bw, 1);
        app.hits.messages_install_btn = Some(br);
        frame.render_widget(
            Paragraph::new(Span::styled(
                btn_lbl,
                Style::default()
                    .bg(pal.pill_bg)
                    .fg(pal.pill_fg)
                    .add_modifier(Modifier::BOLD),
            )),
            br,
        );
    }
}
