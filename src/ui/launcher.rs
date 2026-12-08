use crate::app::App;
use crate::theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    let w = 92u16.min(area.width.saturating_sub(4));
    let h = 26u16.min(area.height.saturating_sub(4));
    if w < 34 || h < 12 {
        return;
    }
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let modal = Rect::new(x, y, w, h);
    app.hits.launcher_modal = Some(modal);

    let r_sh = Rect::new(modal.x + modal.width, modal.y + 1, 1, modal.height).intersection(area);
    let b_sh = Rect::new(modal.x + 1, modal.y + modal.height, modal.width, 1).intersection(area);
    frame.render_widget(Clear, r_sh);
    frame.render_widget(Clear, b_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), r_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), b_sh);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .title(" ⊞ Applications ")
        .title_style(Style::default().fg(pal.fg).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .style(Style::default().bg(pal.win_bg));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(1),
        ])
        .split(Rect::new(
            inner.x + 1,
            inner.y,
            inner.width.saturating_sub(2),
            inner.height,
        ));

    let entries = app.filtered_launcher_entries();
    let pinned_count = entries.iter().filter(|e| app.is_launcher_entry_pinned(**e)).count();
    let count_lbl = format!(" {} apps · {} on dock ", entries.len(), pinned_count);
    let count_w = count_lbl.chars().count() as u16;

    let clean_q = crate::notifications::sanitize_ipc_text(&app.launcher_query);
    let q_max = rows[0].width.saturating_sub(count_w + 4) as usize;
    let q_chars: Vec<char> = clean_q.chars().collect();
    let q_shown = if q_max == 0 {
        String::new()
    } else if q_chars.len() <= q_max {
        clean_q
    } else {
        let tail: String = q_chars[q_chars.len() - q_max.saturating_sub(1)..].iter().collect();
        format!("…{tail}")
    };
    let query = if app.launcher_query.is_empty() {
        Span::styled("Search installed & built-in apps...", Style::default().fg(pal.fg_muted))
    } else {
        Span::styled(format!("{q_shown}_"), Style::default().fg(pal.fg).add_modifier(Modifier::BOLD))
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ▸ ", Style::default().fg(pal.accent).add_modifier(Modifier::BOLD)),
            query,
        ])),
        Rect::new(rows[0].x, rows[0].y, rows[0].width.saturating_sub(count_w), 1),
    );
    if rows[0].width > count_w + 4 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                count_lbl,
                Style::default().bg(pal.win_alt).fg(pal.fg_muted),
            )),
            Rect::new(rows[0].x + rows[0].width - count_w, rows[0].y, count_w, 1),
        );
    }

    frame.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(rows[1].width as usize),
            Style::default().fg(pal.border_dim),
        )),
        rows[1],
    );

    // 2D Card Grid (3 columns on normal terminals, 2 on narrow)
    let grid_area = rows[2];
    let cols: usize = if grid_area.width >= 78 {
        3
    } else if grid_area.width >= 50 {
        2
    } else {
        1
    };
    app.launcher_cols = cols;

    if !entries.is_empty() {
        app.launcher_selected = app.launcher_selected.min(entries.len() - 1);
    } else {
        app.launcher_selected = 0;
    }

    let card_h: u16 = 5;
    let visible_rows = (grid_area.height / card_h).max(1) as usize;
    let sel_row = app.launcher_selected / cols;
    let start_row = if sel_row >= visible_rows {
        sel_row + 1 - visible_rows
    } else {
        0
    };

    let col_gap: u16 = 1;
    let total_gap = col_gap.saturating_mul((cols as u16).saturating_sub(1));
    let card_w = grid_area.width.saturating_sub(total_gap) / (cols as u16);

    for vr in 0..visible_rows {
        let gr = start_row + vr;
        let cy = grid_area.y + (vr as u16) * card_h;
        if cy + card_h > grid_area.y + grid_area.height {
            break;
        }
        for gc in 0..cols {
            let idx = gr * cols + gc;
            let Some(&entry) = entries.get(idx) else {
                break;
            };
            let cx = grid_area.x + (gc as u16) * (card_w + col_gap);
            let card_rect = Rect::new(cx, cy, card_w, card_h);
            app.hits.launcher_rows.push((card_rect, entry));

            let selected = idx == app.launcher_selected;
            let pinned = app.is_launcher_entry_pinned(entry);
            let ready = app.is_launcher_entry_ready(entry);
            let (icon, title, subtitle, shortcut) = app.launcher_entry_meta(entry);

            let card_bg = if selected { pal.tb_active_bg } else { pal.win_alt };
            let border_col = if selected {
                pal.accent
            } else if pinned {
                pal.border_active
            } else {
                pal.border_dim
            };
            let card_blk = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(border_col))
                .style(Style::default().bg(card_bg));
            let c_in = card_blk.inner(card_rect);
            frame.render_widget(card_blk, card_rect);

            if c_in.width < 8 || c_in.height < 3 {
                continue;
            }

            // Line 0: Icon + Name + ready dot
            let max_name = c_in.width.saturating_sub(6) as usize;
            let name_s: String = title.chars().take(max_name).collect();
            let dot = if ready { "●" } else { "○" };
            let dot_col = if ready { theme::GREEN } else { theme::AMBER };
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(format!(" {icon} "), Style::default().fg(pal.accent).bg(card_bg)),
                    Span::styled(
                        name_s,
                        Style::default()
                            .fg(pal.fg)
                            .bg(card_bg)
                            .add_modifier(Modifier::BOLD),
                    ),
                ])),
                Rect::new(c_in.x, c_in.y, c_in.width.saturating_sub(2), 1),
            );
            frame.render_widget(
                Paragraph::new(Span::styled(dot, Style::default().fg(dot_col).bg(card_bg))),
                Rect::new(c_in.x + c_in.width.saturating_sub(2), c_in.y, 1, 1),
            );

            // Line 1: Subtitle
            let sub_s: String = subtitle.chars().take(c_in.width.saturating_sub(2) as usize).collect();
            frame.render_widget(
                Paragraph::new(Span::styled(
                    format!(" {sub_s}"),
                    Style::default().fg(pal.fg_muted).bg(card_bg),
                )),
                Rect::new(c_in.x, c_in.y + 1, c_in.width, 1),
            );

            // Line 2: Shortcut on left + clickable ★ Dock / ☆ Pin toggle on right
            let pin_lbl = if pinned { " ★ Dock " } else { " ☆ Pin " };
            let pin_w = pin_lbl.chars().count() as u16;
            if !shortcut.is_empty() && c_in.width > pin_w + 4 {
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        format!(" {shortcut}"),
                        Style::default().fg(pal.fg_dim).bg(card_bg),
                    )),
                    Rect::new(c_in.x, c_in.y + 2, c_in.width.saturating_sub(pin_w + 1), 1),
                );
            }
            if c_in.width > pin_w {
                let pin_rect = Rect::new(c_in.x + c_in.width - pin_w, c_in.y + 2, pin_w, 1);
                app.hits.launcher_pin_btns.push((pin_rect, entry));
                let pin_style = if pinned {
                    Style::default()
                        .bg(pal.pill_bg)
                        .fg(pal.pill_fg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().bg(pal.keycap_bg).fg(pal.fg_dim)
                };
                frame.render_widget(Paragraph::new(Span::styled(pin_lbl, pin_style)), pin_rect);
            }
        }
    }

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Click / Enter", Style::default().fg(pal.fg)),
            Span::styled(" launch   ", Style::default().fg(pal.fg_muted)),
            Span::styled("←↑↓→", Style::default().fg(pal.fg)),
            Span::styled(" navigate   ", Style::default().fg(pal.fg_muted)),
            Span::styled("Tab / ★ Dock", Style::default().fg(pal.fg)),
            Span::styled(" pin to dock   ", Style::default().fg(pal.fg_muted)),
            Span::styled("Esc", Style::default().fg(pal.fg)),
            Span::styled(" close", Style::default().fg(pal.fg_muted)),
        ])),
        rows[3],
    );
}


pub fn draw_help_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = crate::theme::palette();
    let w = area.width.min(72);
    let h = area.height.min(20);
    if w < 30 || h < 10 {
        return;
    }
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    app.hits.help_modal = Some(modal);
    frame.render_widget(Clear, modal);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .title(Span::styled(
            " Keyboard Shortcuts (Esc / Alt+H to close) ",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(pal.win_bg));
    let inner = blk.inner(modal);
    frame.render_widget(blk, modal);

    let rows = [
        ("Alt+F / Alt+T / Alt+C", "Open Files (Yazi) / Terminal / Code"),
        ("Alt+Shift+C", "Switch Code editor (Helix / Neovim / Micro)"),
        ("Alt+I / Alt+M / Alt+N", "Open Git / System Monitor / Notes"),
        ("Alt+D / Alt+A", "Open Messages (TuiMessenger) / AI (Herdr)"),
        ("Alt+S / Alt+,", "Open Dev & AI Store / Settings"),
        ("Alt+1..4 / Alt+Shift+1..4", "Switch workspace / Move window to WS 1–4"),
        ("Alt+Tab / Alt+Left/Right", "Cycle windows / Snap Left or Right (drag edges/corners)"),
        ("Alt+Up / Alt+Z / Alt+G", "True Fullscreen / Auto-tile workspace"),
        ("Term: Ctrl+Shift+F / C", "Search scrollback / Copy selection (Shift+PgUp/Dn scroll)"),
        ("Ctrl+K / Ctrl+P / Alt+P", "Command Palette / App Grid / Projects"),
        ("Alt+B / Alt+V", "Cycle hi-res wallpaper / Clipboard history"),
        ("Store: Enter / r / u", "Install or Open / Update / Uninstall"),
        ("Yazi: Enter / t", "Open file in Code / Open folder in Terminal"),
        ("Ctrl+Q / × Quit", "Quit TermOS cleanly (top-right button)"),
    ];
    let lines: Vec<Line> = rows
        .iter()
        .map(|(k, d)| {
            Line::from(vec![
                Span::styled(
                    format!(" {:<23}", k),
                    Style::default().fg(pal.accent).add_modifier(Modifier::BOLD),
                ),
                Span::styled(*d, Style::default().fg(pal.fg_dim)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

pub fn draw_project_switcher_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = crate::theme::palette();
    let w = area.width.min(68);
    let h = area.height.min(18);
    if w < 30 || h < 8 {
        return;
    }
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    app.hits.project_modal = Some(modal);
    frame.render_widget(Clear, modal);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .title(Span::styled(
            " Switch Project Directory (Alt+P) ",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(pal.win_bg));
    let inner = blk.inner(modal);
    frame.render_widget(blk, modal);

    let q_clean = crate::notifications::sanitize_ipc_text(&app.project_query);
    let prompt = if q_clean.is_empty() {
        " > Type to filter or enter a path..._".to_string()
    } else {
        format!(" > {q_clean}_")
    };
    frame.render_widget(
        Paragraph::new(Span::styled(
            prompt,
            Style::default().bg(pal.win_alt).fg(pal.fg).add_modifier(Modifier::BOLD),
        )),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    let filtered = app.filtered_projects();
    let max_rows = inner.height.saturating_sub(3) as usize;
    let sel = app.project_selected.min(filtered.len().saturating_sub(1));
    let scroll = if sel >= max_rows && max_rows > 0 {
        sel + 1 - max_rows
    } else {
        0
    };
    for (slot, (orig_idx, path)) in filtered.iter().skip(scroll).take(max_rows).enumerate() {
        let y = inner.y + 2 + slot as u16;
        let r = Rect::new(inner.x, y, inner.width, 1);
        app.hits.project_rows.push((r, *orig_idx));
        let is_sel = scroll + slot == sel;
        let bg = if is_sel { pal.tb_active_bg } else { pal.win_bg };
        let fg = if is_sel { pal.fg } else { pal.fg_dim };
        let s = path.to_string_lossy();
        let trimmed: String = s.chars().take(inner.width.saturating_sub(4) as usize).collect();
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if is_sel { " ▸ " } else { "   " }, Style::default().fg(pal.accent).bg(bg)),
                Span::styled(trimmed, Style::default().fg(fg).bg(bg)),
            ]))
            .style(Style::default().bg(bg)),
            r,
        );
    }
    if inner.height >= 2 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Enter: switch cwd & refresh Git   Esc: close",
                Style::default().fg(pal.fg_muted),
            )),
            Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1),
        );
    }
}

pub fn draw_add_app_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = crate::theme::palette();
    let w = area.width.min(58);
    let h = area.height.min(11);
    if w < 28 || h < 8 {
        return;
    }
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    app.hits.add_app_modal = Some(modal);
    frame.render_widget(Clear, modal);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .title(Span::styled(
            " Add Custom Dock App ",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(pal.win_bg));
    let inner = blk.inner(modal);
    frame.render_widget(blk, modal);

    let name_active = app.add_app_field == 0;
    let cmd_active = app.add_app_field == 1;
    let name_val = format!(" {}{}", app.add_app_name, if name_active { "_" } else { "" });
    let cmd_val = format!(" {}{}", app.add_app_cmd, if cmd_active { "_" } else { "" });

    let lines = vec![
        Line::from(Span::styled(" Display Name (e.g. Spotify TUI):", Style::default().fg(pal.fg_dim))),
        Line::from(Span::styled(
            name_val,
            if name_active {
                Style::default().bg(pal.tb_active_bg).fg(pal.fg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().bg(pal.win_alt).fg(pal.fg_dim)
            },
        )),
        Line::from(""),
        Line::from(Span::styled(" Command (e.g. btop, htop, ncspot):", Style::default().fg(pal.fg_dim))),
        Line::from(Span::styled(
            cmd_val,
            if cmd_active {
                Style::default().bg(pal.tb_active_bg).fg(pal.fg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().bg(pal.win_alt).fg(pal.fg_dim)
            },
        )),
        Line::from(""),
        Line::from(Span::styled(
            " Tab: switch field   Enter: save & pin   Esc: cancel",
            Style::default().fg(pal.fg_muted),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}


pub fn draw_command_palette(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = crate::theme::palette();
    let w = area.width.min(68);
    let h = area.height.min(20);
    if w < 30 || h < 8 {
        return;
    }
    let modal = Rect::new(
        area.x + area.width.saturating_sub(w) / 2,
        area.y + area.height.saturating_sub(h) / 2,
        w,
        h,
    );
    app.hits.palette_modal = Some(modal);
    let r_sh = Rect::new(modal.x + modal.width, modal.y + 1, 1, modal.height).intersection(area);
    let b_sh = Rect::new(modal.x + 1, modal.y + modal.height, modal.width, 1).intersection(area);
    frame.render_widget(Clear, r_sh);
    frame.render_widget(Clear, b_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), r_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), b_sh);

    frame.render_widget(Clear, modal);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .title(Span::styled(
            " ⌘ Command Palette (Ctrl+K) ",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(pal.win_bg));
    let inner = blk.inner(modal);
    frame.render_widget(blk, modal);

    let q_clean = crate::notifications::sanitize_ipc_text(&app.palette_query);
    let prompt = if q_clean.is_empty() {
        " > Type a command (theme, wallpaper, editor, snap, app...)_".to_string()
    } else {
        format!(" > {q_clean}_")
    };
    frame.render_widget(
        Paragraph::new(Span::styled(
            prompt,
            Style::default().bg(pal.win_alt).fg(pal.fg).add_modifier(Modifier::BOLD),
        )),
        Rect::new(inner.x, inner.y, inner.width, 1),
    );

    let items = app.filtered_palette_commands();
    let max_rows = inner.height.saturating_sub(3) as usize;
    let sel = app.palette_selected.min(items.len().saturating_sub(1));
    let scroll = if max_rows > 0 && sel >= max_rows {
        sel + 1 - max_rows
    } else {
        0
    };
    for (slot, (cmd_idx, cat, label, hint)) in items.iter().skip(scroll).take(max_rows).enumerate() {
        let y = inner.y + 2 + slot as u16;
        let r = Rect::new(inner.x, y, inner.width, 1);
        app.hits.palette_rows.push((r, *cmd_idx));
        let is_sel = scroll + slot == sel;
        let bg = if is_sel { pal.tb_active_bg } else { pal.win_bg };
        let fg = if is_sel { pal.fg } else { pal.fg_dim };
        let hint_w = hint.chars().count() as u16;
        let left_w = inner.width.saturating_sub(hint_w + 2);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if is_sel { " ▸ " } else { "   " }, Style::default().fg(pal.accent).bg(bg)),
                Span::styled(format!("{:<10}", cat), Style::default().fg(pal.fg_muted).bg(bg)),
                Span::styled(
                    label.chars().take(left_w.saturating_sub(13) as usize).collect::<String>(),
                    Style::default().fg(fg).bg(bg).add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ]))
            .style(Style::default().bg(bg)),
            Rect::new(r.x, r.y, left_w, 1),
        );
        if hint_w > 0 && inner.width > hint_w + 4 {
            frame.render_widget(
                Paragraph::new(Span::styled(*hint, Style::default().fg(pal.fg_muted).bg(bg))),
                Rect::new(r.x + inner.width - hint_w - 1, r.y, hint_w + 1, 1),
            );
        }
    }
    if inner.height >= 2 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Enter / Click: run command   ↑↓: navigate   Esc: close",
                Style::default().fg(pal.fg_muted),
            )),
            Rect::new(inner.x, inner.y + inner.height - 1, inner.width, 1),
        );
    }
}

pub fn draw_quick_tray_popover(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = crate::theme::palette();
    let w = 44u16.min(area.width.saturating_sub(2));
    let h = 16u16.min(area.height.saturating_sub(3));
    if w < 26 || h < 10 {
        return;
    }
    let modal = Rect::new(area.x + area.width.saturating_sub(w + 1), area.y + 1, w, h);
    app.hits.quick_tray_modal = Some(modal);

    let r_sh = Rect::new(modal.x + modal.width, modal.y + 1, 1, modal.height).intersection(area);
    let b_sh = Rect::new(modal.x + 1, modal.y + modal.height, modal.width, 1).intersection(area);
    frame.render_widget(Clear, r_sh);
    frame.render_widget(Clear, b_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), r_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), b_sh);

    frame.render_widget(Clear, modal);
    let blk = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_active))
        .title(Span::styled(
            " Quick Settings ",
            Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(pal.win_bg));
    let inner = blk.inner(modal);
    frame.render_widget(blk, modal);

    // Row 0: Volume controls
    let vol_text = match app.audio_volume {
        Some((pct, true)) => format!(" Audio  Muted ({pct}%)"),
        Some((pct, false)) => format!(" Audio  {pct}%"),
        None => " Audio  N/A".to_string(),
    };
    frame.render_widget(
        Paragraph::new(Span::styled(vol_text, Style::default().fg(pal.fg))),
        Rect::new(inner.x, inner.y, inner.width.saturating_sub(17), 1),
    );
    let mut vx = inner.x + inner.width.saturating_sub(16);
    for (lbl, delta) in [(" - ", -5i8), (" Mute ", 0i8), (" + ", 5i8)] {
        let bw = lbl.chars().count() as u16;
        let r = Rect::new(vx, inner.y, bw, 1);
        app.hits.quick_tray_vol_btns.push((r, delta));
        frame.render_widget(
            Paragraph::new(Span::styled(lbl, Style::default().bg(pal.keycap_bg).fg(pal.fg))),
            r,
        );
        vx += bw + 1;
    }

    // Row 2-3: Quick Themes
    frame.render_widget(
        Paragraph::new(Span::styled(" Theme", Style::default().fg(pal.fg_muted))),
        Rect::new(inner.x, inner.y + 2, inner.width, 1),
    );
    let active_theme = theme::current_preset();
    let mut tx = inner.x + 1;
    for preset in theme::ThemePreset::ALL {
        let lbl = format!(" {} ", preset.name());
        let bw = lbl.chars().count() as u16;
        if tx + bw > inner.x + inner.width {
            break;
        }
        let r = Rect::new(tx, inner.y + 3, bw, 1);
        app.hits.quick_tray_theme_btns.push((r, preset));
        let st = if preset == active_theme {
            Style::default().bg(pal.pill_bg).fg(pal.pill_fg).add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(pal.keycap_bg).fg(pal.fg_dim)
        };
        frame.render_widget(Paragraph::new(Span::styled(lbl, st)), r);
        tx += bw + 1;
    }

    // Row 5-7: Quick Wallpapers
    frame.render_widget(
        Paragraph::new(Span::styled(" Wallpaper", Style::default().fg(pal.fg_muted))),
        Rect::new(inner.x, inner.y + 5, inner.width, 1),
    );
    let active_wp = app.wallpaper.id_string().to_lowercase();
    let wps = [
        ("contour", " Contour "),
        ("starfield", " Starfield "),
        ("minimal", " Minimal "),
        ("alpine", " Alpine "),
        ("matrix", " Matrix "),
        ("nebula", " Nebula "),
    ];
    let mut wx = inner.x + 1;
    let mut wy = inner.y + 6;
    for (slug, lbl) in wps {
        let bw = lbl.chars().count() as u16;
        if wx > inner.x + 1 && wx + bw > inner.x + inner.width {
            wx = inner.x + 1;
            wy += 1;
        }
        if wy >= inner.y + inner.height.saturating_sub(2) {
            break;
        }
        let r = Rect::new(wx, wy, bw, 1);
        app.hits.quick_tray_wp_btns.push((r, slug));
        let st = if active_wp == slug {
            Style::default().bg(pal.pill_bg).fg(pal.pill_fg).add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(pal.keycap_bg).fg(pal.fg_dim)
        };
        frame.render_widget(Paragraph::new(Span::styled(lbl, st)), r);
        wx += bw + 1;
    }

    // Row 9: Wallpaper FPS / Motion
    let ay = inner.y + inner.height.saturating_sub(1);
    let fy = (wy + 2).min(ay.saturating_sub(2));
    if fy > wy && fy < ay {
        frame.render_widget(
            Paragraph::new(Span::styled(" FPS", Style::default().fg(pal.fg_muted))),
            Rect::new(inner.x, fy, 5, 1),
        );
        let mut fx = inner.x + 6;
        let active_fps = app.config.general.wallpaper_fps;
        for (fps, lbl) in [(0u8, " Off "), (10u8, " 10 "), (20u8, " 20 "), (30u8, " 30 ")] {
            let bw = lbl.chars().count() as u16;
            if fx + bw > inner.x + inner.width {
                break;
            }
            let r = Rect::new(fx, fy, bw, 1);
            app.hits.quick_tray_fps_btns.push((r, fps));
            let st = if active_fps == fps {
                Style::default().bg(pal.pill_bg).fg(pal.pill_fg).add_modifier(Modifier::BOLD)
            } else {
                Style::default().bg(pal.keycap_bg).fg(pal.fg_dim)
            };
            frame.render_widget(Paragraph::new(Span::styled(lbl, st)), r);
            fx += bw + 1;
        }
        if active_fps > 0 && app.wallpaper.is_animated() {
            let note = if let Some(reason) = app.wallpaper_pause_reason() {
                Some(format!("· {reason}"))
            } else if app.effective_wallpaper_fps() < active_fps {
                Some(format!("· {}fps", app.effective_wallpaper_fps()))
            } else {
                None
            };
            if let Some(note) = note {
                let rem = (inner.x + inner.width).saturating_sub(fx);
                if rem >= 4 {
                    frame.render_widget(
                        Paragraph::new(Span::styled(
                            note.chars().take(rem as usize).collect::<String>(),
                            Style::default().fg(pal.fg_muted),
                        )),
                        Rect::new(fx, fy, rem, 1),
                    );
                }
            }
        }
    }

    // Bottom row: Quick actions
    let mut ax = inner.x + 1;
    for (id, lbl) in [("palette", " ⌘ Palette (Ctrl+K) "), ("settings", " ⚙ Settings ")] {
        let bw = lbl.chars().count() as u16;
        if ax + bw > inner.x + inner.width {
            break;
        }
        let r = Rect::new(ax, ay, bw, 1);
        app.hits.quick_tray_action_btns.push((r, id));
        frame.render_widget(
            Paragraph::new(Span::styled(lbl, Style::default().bg(pal.tb_active_bg).fg(pal.fg))),
            r,
        );
        ax += bw + 2;
    }
}
