use crate::app::App;
use crate::theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

pub fn draw(frame: &mut Frame, app: &mut App, area: Rect) {
    let w = 64u16.min(area.width.saturating_sub(4));
    let h = 15u16.min(area.height.saturating_sub(4));
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let modal = Rect::new(x, y, w, h);
    app.hits.launcher_modal = Some(modal);

    let r_sh = Rect::new(modal.x + modal.width, modal.y + 1, 1, modal.height);
    let b_sh = Rect::new(modal.x + 1, modal.y + modal.height, modal.width, 1);
    frame.render_widget(Clear, r_sh);
    frame.render_widget(Clear, b_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), r_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), b_sh);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .title(" Applications ")
        .title_style(Style::default().fg(theme::palette().fg).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::palette().border_active))
        .style(Style::default().bg(theme::palette().win_bg));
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

    let clean_q = crate::notifications::sanitize_ipc_text(&app.launcher_query);
    let q_max = rows[0].width.saturating_sub(2) as usize;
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
        Span::styled("Search applications...", Style::default().fg(theme::palette().fg_muted))
    } else {
        Span::styled(q_shown, Style::default().fg(theme::palette().fg))
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("▸ ", Style::default().fg(theme::palette().fg).add_modifier(Modifier::BOLD)),
            query,
        ])),
        rows[0],
    );

    frame.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(rows[1].width as usize),
            Style::default().fg(theme::palette().border_dim),
        )),
        rows[1],
    );

    let apps = app.filtered_apps();
    if !apps.is_empty() {
        app.launcher_selected = app.launcher_selected.min(apps.len() - 1);
    } else {
        app.launcher_selected = 0;
    }
    let visible = rows[2].height as usize;
    let start = if visible > 0 && app.launcher_selected >= visible {
        app.launcher_selected + 1 - visible
    } else {
        0
    };
    for (vis_row, (idx, id)) in apps.into_iter().enumerate().skip(start).take(visible).enumerate() {
        let row_rect = Rect::new(rows[2].x, rows[2].y + vis_row as u16, rows[2].width, 1);
        app.hits.launcher_rows.push((row_rect, id));

        let selected = idx == app.launcher_selected;
        let bg = if selected { theme::palette().tb_active_bg } else { theme::palette().win_bg };
        let fg = if selected { theme::palette().fg } else { theme::palette().fg_dim };
        let title = app.app_title(id);
        let desc = app.app_description(id);
        let shortcut = app.app_shortcut(id);

        let line = Line::from(vec![
            Span::styled(
                if selected { " ▸ " } else { "   " },
                Style::default().fg(theme::palette().fg).bg(bg),
            ),
            Span::styled(
                format!("{:<11}", title.chars().take(10).collect::<String>()),
                Style::default()
                    .fg(fg)
                    .bg(bg)
                    .add_modifier(if selected { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(
                format!("{:<36}", desc.chars().take(35).collect::<String>()),
                Style::default().fg(theme::palette().fg_muted).bg(bg),
            ),
            Span::styled(format!(" {shortcut} "), Style::default().fg(theme::palette().fg_dim).bg(bg)),
        ]);
        frame.render_widget(Paragraph::new(line), row_rect);
    }

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("Click / Enter", Style::default().fg(theme::palette().fg)),
            Span::styled(" launch   ", Style::default().fg(theme::palette().fg_muted)),
            Span::styled("Alt+G", Style::default().fg(theme::palette().fg)),
            Span::styled(" tile   ", Style::default().fg(theme::palette().fg_muted)),
            Span::styled("Alt+B", Style::default().fg(theme::palette().fg)),
            Span::styled(" wallpaper", Style::default().fg(theme::palette().fg_muted)),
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
        ("Alt+S / Alt+A / Alt+,", "Open Store / AI (Herdr) / Settings"),
        ("Alt+1..4 / Alt+Tab", "Switch workspace 1–4 / Cycle open windows"),
        ("Alt+Left / Alt+Right", "Snap focused window to Left / Right half"),
        ("Alt+Up / Alt+Z / Alt+G", "Maximize window / Auto-tile workspace"),
        ("Alt+P / Ctrl+P", "Project Folder Switcher / App Launcher"),
        ("Alt+B / Alt+V", "Cycle hi-res wallpaper / Clipboard history"),
        ("Store: Enter / r / u", "Install or Open / Update / Uninstall"),
        ("Yazi: Enter / t", "Open file in Code / Open folder in Terminal"),
        ("Alt+Q", "Quit TermOS cleanly"),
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
