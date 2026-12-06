use crate::app::{App, AppId, BuiltInApp};
use crate::store::{
    filtered_store_indices, EntryKind, STORE_CATALOG, STORE_CATEGORIES,
};
use crate::theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

pub fn draw_app_content(
    frame: &mut Frame,
    app: &mut App,
    id: AppId,
    area: Rect,
    focused: bool,
) {
    match id {
        AppId::BuiltIn(BuiltInApp::Monitor) => {
            crate::ui::monitor_view::draw_monitor_v2(frame, app, area);
        }
        AppId::BuiltIn(BuiltInApp::Notes) => {
            crate::ui::notes_view::draw_notes_v2(frame, app, area);
        }
        AppId::BuiltIn(BuiltInApp::Store) => draw_store(frame, app, area),
        AppId::BuiltIn(BuiltInApp::Git) => {
            crate::ui::git_view::draw_git_workbench(frame, app, area);
        }
        AppId::BuiltIn(BuiltInApp::Settings) => {
            crate::ui::settings_view::draw_settings_view(frame, app, area);
        }
        AppId::BuiltIn(BuiltInApp::Terminal) => {
            app.ensure_term_tab();
            crate::ui::terminal_view::draw_terminal_multitab(frame, app, area, focused);
        }
        AppId::BuiltIn(BuiltInApp::Files) => {
            app.ensure_pty(id);
            if let Some(pty) = app.ptys.get_mut(&id) {
                let pal = theme::palette();
                pty.render(frame, area, pal.fg, pal.win_bg, focused);
            } else {
                crate::ui::settings_view::draw_yazi_install_card(frame, app, area);
            }
        }
        AppId::BuiltIn(BuiltInApp::Code) => {
            if app.code_picker_open {
                crate::ui::settings_view::draw_code_picker_card(frame, app, area);
            } else {
                app.ensure_pty(id);
                if let Some(pty) = app.ptys.get_mut(&id) {
                    let pal = theme::palette();
                    pty.render(frame, area, pal.fg, pal.win_bg, focused);
                } else {
                    crate::ui::settings_view::draw_code_picker_card(frame, app, area);
                }
            }
        }
        AppId::BuiltIn(BuiltInApp::Messages) => {
            app.ensure_pty(id);
            if let Some(pty) = app.ptys.get_mut(&id) {
                let pal = theme::palette();
                pty.render(frame, area, pal.fg, pal.win_bg, focused);
            } else {
                crate::ui::settings_view::draw_messages_install_card(frame, app, area);
            }
        }
        AppId::BuiltIn(BuiltInApp::Ai) => {
            app.ensure_pty(id);
            if let Some(pty) = app.ptys.get_mut(&id) {
                let pal = theme::palette();
                pty.render(frame, area, pal.fg, pal.win_bg, focused);
            } else {
                crate::ui::settings_view::draw_ai_install_card(frame, app, area);
            }
        }
        pty_id => {
            app.ensure_pty(pty_id);
            if let Some(pty) = app.ptys.get_mut(&pty_id) {
                let pal = theme::palette();
                pty.render(frame, area, pal.fg, pal.win_bg, focused);
            } else if let AppId::Custom(idx) = pty_id {
                let pal = theme::palette();
                frame.render_widget(
                    ratatui::widgets::Block::default().style(Style::default().bg(pal.win_bg)),
                    area,
                );
                let msg = if let Some(cfg) = app.custom_apps.get(idx) {
                    format!(" {} ({}) is not installed — open Store (Alt+S) to install it.", cfg.name, cfg.command)
                } else {
                    " App could not be launched — open Store (Alt+S) to install it.".to_string()
                };
                if area.height >= 2 {
                    frame.render_widget(
                        Paragraph::new(Span::styled(msg, Style::default().fg(pal.fg_muted))),
                        Rect::new(area.x, area.y + area.height / 2, area.width, 1),
                    );
                }
            }
        }
    }
}


pub fn draw_pty_surface(frame: &mut Frame, pty: &mut crate::pty_term::PtyTerminal, area: Rect, focused: bool) {
    let pal = theme::palette();
    pty.render(frame, area, pal.fg, pal.win_bg, focused);
}

fn draw_store(frame: &mut Frame, app: &mut App, area: Rect) {
    // Split bottom 42% for embedded live Install Terminal Drawer when active
    let (catalog_area, console_area) = if app.store_console_pty.is_some() && area.height >= 16 && area.width >= 40 {
        let split = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(56), Constraint::Percentage(44)])
            .split(area);
        (split[0], Some(split[1]))
    } else {
        app.store_console_focused = false;
        (area, None)
    };

    let padded = Rect::new(
        catalog_area.x + 2,
        catalog_area.y + 1,
        catalog_area.width.saturating_sub(4),
        catalog_area.height.saturating_sub(1),
    );
    if padded.height < 5 || padded.width < 36 {
        return;
    }

    // Row 0: Header + package manager + clickable search box
    let pm_label = app.pkg_manager.label();
    let search_w = 26u16.min(padded.width.saturating_sub(30));
    let search_rect = Rect::new(
        padded.x + padded.width.saturating_sub(search_w),
        padded.y,
        search_w,
        1,
    );
    app.hits.store_search_box = Some(search_rect);

    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                "DEV & AI STORE   ",
                Style::default()
                    .fg(theme::FG)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("pkg: ", Style::default().fg(theme::FG_MUTED)),
            Span::styled(
                format!(" {pm_label} "),
                Style::default()
                    .bg(theme::WIN_ALT)
                    .fg(theme::FG)
                    .add_modifier(Modifier::BOLD),
            ),
        ])),
        Rect::new(padded.x, padded.y, padded.width.saturating_sub(search_w + 1), 1),
    );

    let clean_q = crate::notifications::sanitize_ipc_text(&app.store_query);
    let q_max = search_w.saturating_sub(5) as usize;
    let q_chars: Vec<char> = clean_q.chars().collect();
    let q_shown = if q_max == 0 {
        String::new()
    } else if q_chars.len() <= q_max {
        clean_q
    } else {
        let tail: String = q_chars[q_chars.len() - q_max.saturating_sub(1)..].iter().collect();
        format!("…{tail}")
    };
    let search_text = if q_shown.is_empty() {
        if app.store_search_active {
            " / _".to_string()
        } else {
            " / Search packages...".to_string()
        }
    } else if app.store_search_active {
        format!(" / {q_shown}_")
    } else {
        format!(" / {q_shown}")
    };
    let search_style = if app.store_search_active {
        Style::default()
            .bg(theme::TB_ACTIVE_BG)
            .fg(theme::FG)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(theme::WIN_ALT).fg(theme::FG_MUTED)
    };
    frame.render_widget(
        Paragraph::new(Span::styled(
            format!("{search_text:<width$}", width = search_w as usize),
            search_style,
        )),
        search_rect,
    );

    // Row 2: Clickable Category Pills
    let mut cx = padded.x;
    let cy = padded.y + 2;
    for (c_idx, &cat) in STORE_CATEGORIES.iter().enumerate() {
        let lbl = format!(" {cat} ");
        let w = lbl.len() as u16;
        if cx + w > padded.x + padded.width {
            break;
        }
        let rect = Rect::new(cx, cy, w, 1);
        app.hits.store_category_tabs.push((rect, c_idx));

        let active = c_idx == app.store_category;
        let style = if active {
            Style::default()
                .bg(theme::PILL_ACTIVE_BG)
                .fg(theme::PILL_ACTIVE_FG)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(theme::WIN_ALT).fg(theme::FG_DIM)
        };
        frame.render_widget(Paragraph::new(Span::styled(lbl, style)), rect);
        cx += w + 1;
    }

    frame.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(padded.width as usize),
            Style::default().fg(theme::BORDER_DIM),
        )),
        Rect::new(padded.x, padded.y + 3, padded.width, 1),
    );

    // Rows 4..: Scrollable filtered catalog
    let cat_name = STORE_CATEGORIES
        .get(app.store_category)
        .copied()
        .unwrap_or("All");
    let indices = filtered_store_indices(cat_name, &app.store_query);
    let list_top = padded.y + 4;
    let step: u16 = if console_area.is_some() { 1 } else { 2 };
    let visible_slots = ((padded.height.saturating_sub(4)) / step).max(1) as usize;

    let sel = app.store_selected.min(indices.len().saturating_sub(1));
    let scroll = if sel >= visible_slots {
        sel + 1 - visible_slots
    } else {
        0
    };

    for (slot, &catalog_idx) in indices
        .iter()
        .skip(scroll)
        .take(visible_slots)
        .enumerate()
    {
        let entry = &STORE_CATALOG[catalog_idx];
        let row_y = list_top + (slot as u16) * step;
        if row_y >= padded.y + padded.height {
            break;
        }
        let row_rect = Rect::new(padded.x, row_y, padded.width, 1);
        app.hits.store_rows.push((row_rect, scroll + slot));

        let selected = (scroll + slot) == sel;
        let installed = entry.is_installed();
        let failed = !installed && app.store_install_failed.contains(&catalog_idx);
        let is_pinned = app
            .custom_apps
            .iter()
            .any(|c| c.command == entry.binary && c.pinned);

        let bg = if selected { theme::TB_ACTIVE_BG } else { theme::WIN_BG };
        let fg = if selected { theme::FG } else { theme::FG_DIM };

        let status_span = if installed {
            Span::styled("● Installed ", Style::default().fg(theme::GREEN).bg(bg))
        } else if failed {
            Span::styled("✕ Failed    ", Style::default().fg(theme::RED).bg(bg))
        } else if entry.kind == EntryKind::Pack {
            Span::styled("◈ Bundle    ", Style::default().fg(theme::AMBER).bg(bg))
        } else {
            Span::styled("○ Available ", Style::default().fg(theme::FG_MUTED).bg(bg))
        };

        let right_reserve: u16 = if installed && entry.kind == EntryKind::TuiApp {
            28
        } else if installed || failed {
            20
        } else {
            11
        };
        let show_cat = padded.width >= 58;
        let fixed_cols = if show_cat { 39 } else { 29 };
        let desc_max = padded.width.saturating_sub(fixed_cols + right_reserve) as usize;
        let desc: String = entry.description.chars().take(desc_max).collect();

        let mut row_spans = vec![
            Span::styled(
                if selected { " ▸ " } else { "   " },
                Style::default().fg(theme::FG).bg(bg),
            ),
            Span::styled(
                format!("{:<14}", entry.name.chars().take(13).collect::<String>()),
                Style::default()
                    .fg(fg)
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ),
        ];
        if show_cat {
            row_spans.push(Span::styled(
                format!("{:<10}", entry.category),
                Style::default().fg(theme::FG_MUTED).bg(bg),
            ));
        }
        row_spans.push(status_span);
        row_spans.push(Span::styled(
            format!("{desc:<desc_max$}"),
            Style::default().fg(theme::FG_DIM).bg(bg),
        ));
        frame.render_widget(
            Paragraph::new(Line::from(row_spans)),
            Rect::new(row_rect.x, row_rect.y, padded.width.saturating_sub(right_reserve), 1),
        );

        let is_uninst_armed = app.pending_store_uninstall.is_some_and(|(idx, at)| {
            idx == catalog_idx && at.elapsed() < std::time::Duration::from_secs(15)
        });
        let uninst_lbl = if is_uninst_armed { " Confirm? " } else { " Uninstall " };
        let uninst_w = uninst_lbl.len() as u16;

        if installed && entry.kind == EntryKind::TuiApp {
            let open_lbl = " Open ";
            let pin_lbl = if is_pinned { " Pinned " } else { " Pin " };
            let pin_w = pin_lbl.len() as u16;
            let open_w = open_lbl.len() as u16;
            let uninst_x = padded.x + padded.width.saturating_sub(uninst_w);
            let pin_x = uninst_x.saturating_sub(pin_w + 1);
            let open_x = pin_x.saturating_sub(open_w + 1);

            let open_rect = Rect::new(open_x, row_y, open_w, 1);
            let pin_rect = Rect::new(pin_x, row_y, pin_w, 1);
            let uninst_rect = Rect::new(uninst_x, row_y, uninst_w, 1);
            app.hits.store_open_btns.push((open_rect, catalog_idx));
            app.hits.store_action_btns.push((pin_rect, catalog_idx));
            app.hits.store_uninstall_btns.push((uninst_rect, catalog_idx));

            frame.render_widget(
                Paragraph::new(Span::styled(
                    open_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::GREEN)
                        .add_modifier(Modifier::BOLD),
                )),
                open_rect,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(
                    pin_lbl,
                    if is_pinned {
                        Style::default()
                            .bg(theme::PILL_ACTIVE_BG)
                            .fg(theme::PILL_ACTIVE_FG)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                            .bg(theme::WIN_ALT)
                            .fg(theme::FG)
                            .add_modifier(Modifier::BOLD)
                    },
                )),
                pin_rect,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(
                    uninst_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::RED)
                        .add_modifier(Modifier::BOLD),
                )),
                uninst_rect,
            );
        } else if installed {
            let shell_lbl = if entry.kind == EntryKind::Pack { " Check " } else { " Shell " };
            let sw = shell_lbl.len() as u16;
            let uninst_x = padded.x + padded.width.saturating_sub(uninst_w);
            let sx = uninst_x.saturating_sub(sw + 1);
            let srect = Rect::new(sx, row_y, sw, 1);
            let uninst_rect = Rect::new(uninst_x, row_y, uninst_w, 1);
            app.hits.store_open_btns.push((srect, catalog_idx));
            app.hits.store_uninstall_btns.push((uninst_rect, catalog_idx));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    shell_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::GREEN)
                        .add_modifier(Modifier::BOLD),
                )),
                srect,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(
                    uninst_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::RED)
                        .add_modifier(Modifier::BOLD),
                )),
                uninst_rect,
            );
        } else if failed {
            let is_armed = app.pending_store_install.is_some_and(|(idx, at)| {
                idx == catalog_idx && at.elapsed() < std::time::Duration::from_secs(15)
            });
            let retry_lbl = if is_armed { " Confirm? " } else { " Retry " };
            let rw = retry_lbl.len() as u16;
            let uninst_x = padded.x + padded.width.saturating_sub(uninst_w);
            let rx = uninst_x.saturating_sub(rw + 1);
            let retry_rect = Rect::new(rx, row_y, rw, 1);
            let uninst_rect = Rect::new(uninst_x, row_y, uninst_w, 1);
            app.hits.store_action_btns.push((retry_rect, catalog_idx));
            app.hits.store_uninstall_btns.push((uninst_rect, catalog_idx));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    retry_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::AMBER)
                        .add_modifier(Modifier::BOLD),
                )),
                retry_rect,
            );
            frame.render_widget(
                Paragraph::new(Span::styled(
                    uninst_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::RED)
                        .add_modifier(Modifier::BOLD),
                )),
                uninst_rect,
            );
        } else {
            let is_armed = app.pending_store_install.is_some_and(|(idx, at)| {
                idx == catalog_idx && at.elapsed() < std::time::Duration::from_secs(15)
            });
            let inst_lbl = if is_armed { " Confirm? " } else { " Install " };
            let inst_w = inst_lbl.len() as u16;
            let inst_rect = Rect::new(padded.x + padded.width.saturating_sub(inst_w), row_y, inst_w, 1);
            app.hits.store_action_btns.push((inst_rect, catalog_idx));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    inst_lbl,
                    Style::default()
                        .bg(theme::WIN_ALT)
                        .fg(theme::FG)
                        .add_modifier(Modifier::BOLD),
                )),
                inst_rect,
            );
        }
    }

    // Embedded Live Install Console Drawer at bottom of Store window
    if let Some(c_area) = console_area {
        let header = Rect::new(c_area.x, c_area.y, c_area.width, 1);
        let close_lbl = " Close ";
        let close_w = close_lbl.len() as u16;
        let close_rect = Rect::new(header.x + header.width.saturating_sub(close_w + 1), header.y, close_w, 1);
        app.hits.store_console_close = Some(close_rect);
        app.hits.store_console_area = Some(Rect::new(
            c_area.x + 1,
            c_area.y + 1,
            c_area.width.saturating_sub(2),
            c_area.height.saturating_sub(1),
        ));

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    " ● Install Console ",
                    Style::default()
                        .bg(theme::TB_ACTIVE_BG)
                        .fg(theme::GREEN)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("— {}", app.store_console_title),
                    Style::default().bg(theme::TB_ACTIVE_BG).fg(theme::FG_DIM),
                ),
            ]))
            .style(Style::default().bg(theme::TB_ACTIVE_BG)),
            header,
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                close_lbl,
                Style::default()
                    .bg(theme::WIN_ALT)
                    .fg(theme::RED)
                    .add_modifier(Modifier::BOLD),
            )),
            close_rect,
        );

        let pty_rect = Rect::new(
            c_area.x + 1,
            c_area.y + 1,
            c_area.width.saturating_sub(2),
            c_area.height.saturating_sub(1),
        );
        if let Some(pty) = &mut app.store_console_pty {
            pty.render(frame, pty_rect, theme::palette().fg, theme::palette().topbar_bg, app.store_console_focused);
        }
    }
}

