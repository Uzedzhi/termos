use crate::app::App;
use crate::theme;
use ratatui::text::Line;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Span;
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

const KEYCAP_BG: Color = Color::Rgb(30, 34, 42);

pub fn draw_terminal_multitab(frame: &mut Frame, app: &mut App, area: Rect, focused: bool) {
    let pal = theme::palette();
    app.term_body_width = area.width;
    if area.width < 20 || area.height < 4 {
        return;
    }

    let search_h = if app.term_search_open && area.height >= 6 { 1 } else { 0 };
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),        // Tab & split bar
            Constraint::Length(search_h), // Optional scrollback search bar
            Constraint::Min(3),           // Single or split PTY panes
        ])
        .split(area);

    // Tab strip
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_alt)), rows[0]);

    let is_split = app
        .term_tabs
        .get(app.active_term_tab)
        .is_some_and(|t| t.split.is_some());
    let split_lbl = if is_split { " ◫ Unsplit " } else { " ◫ Split " };
    let sw = split_lbl.chars().count() as u16;
    let show_split = area.width >= 30 && rows[0].width >= sw + 22;
    let right_reserve = if show_split { sw + 6 } else { 5 };
    let max_tab_x = rows[0].x + rows[0].width.saturating_sub(right_reserve);

    let tab_count = app.term_tabs.len();
    let active_idx = app.active_term_tab.min(tab_count.saturating_sub(1));
    let close_w = if tab_count > 1 { 2u16 } else { 0u16 };
    let tab_width = |idx: usize| -> u16 {
        let lw = format!(" >_ {} ", app.term_tabs[idx].title).chars().count() as u16;
        lw + close_w + 1
    };

    // Slide starting tab so active_term_tab stays visible in narrow bars
    let mut start_tab = 0usize;
    let avail_w = max_tab_x.saturating_sub(rows[0].x + 1);
    while start_tab < active_idx {
        let needed: u32 = (start_tab..=active_idx)
            .map(|i| tab_width(i) as u32)
            .sum();
        if needed <= avail_w as u32 {
            break;
        }
        start_tab += 1;
    }

    let mut x = rows[0].x + 1;
    for idx in start_tab..tab_count {
        let active = idx == app.active_term_tab;
        let title = &app.term_tabs[idx].title;
        let label = format!(" >_ {title} ");
        let lw = label.chars().count() as u16;
        if x + lw + close_w > max_tab_x {
            break;
        }
        let tab_rect = Rect::new(x, rows[0].y, lw, 1);
        app.hits.term_tabs.push((tab_rect, idx));
        let style = if active {
            Style::default()
                .bg(pal.pill_bg)
                .fg(pal.pill_fg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(pal.win_alt).fg(pal.fg_dim)
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), tab_rect);
        x += lw;

        if tab_count > 1 {
            let cr = Rect::new(x, rows[0].y, 2, 1);
            app.hits.term_close_btns.push((cr, idx));
            let cstyle = if active {
                Style::default().bg(pal.pill_bg).fg(pal.pill_fg)
            } else {
                Style::default().bg(pal.win_alt).fg(pal.fg_muted)
            };
            frame.render_widget(Paragraph::new(Span::styled("× ", cstyle)), cr);
            x += 2;
        }
        x += 1;
    }

    // [+ Tab] button
    let new_lbl = " + ";
    if x + 3 <= rows[0].x + rows[0].width.saturating_sub(if show_split { sw + 2 } else { 1 }) {
        let new_rect = Rect::new(x, rows[0].y, 3, 1);
        app.hits.term_new_tab_btn = Some(new_rect);
        frame.render_widget(
            Paragraph::new(Span::styled(
                new_lbl,
                Style::default().bg(KEYCAP_BG).fg(pal.fg),
            )),
            new_rect,
        );
    }

    // Scrollback badge next to [◫ Split] when viewing history
    let sb_offset = app
        .term_tabs
        .get(active_idx)
        .map(|t| {
            if t.focus_split {
                t.split.as_ref().map(|p| p.scrollback_offset()).unwrap_or(0)
            } else {
                t.primary.scrollback_offset()
            }
        })
        .unwrap_or(0);
    if sb_offset > 0 {
        let sb_lbl = format!(" ↑ +{sb_offset} ");
        let sb_w = sb_lbl.chars().count() as u16;
        let sb_end = rows[0].x + rows[0].width.saturating_sub(if show_split { sw + 2 } else { 1 });
        if sb_end > x + sb_w + 4 {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    sb_lbl,
                    Style::default()
                        .bg(theme::AMBER)
                        .fg(Color::Rgb(16, 18, 22))
                        .add_modifier(Modifier::BOLD),
                )),
                Rect::new(sb_end - sb_w, rows[0].y, sb_w, 1),
            );
        }
    }

    // Right-aligned [◫ Split] button
    if show_split {
        let sr = Rect::new(rows[0].x + rows[0].width - sw - 1, rows[0].y, sw, 1);
        app.hits.term_split_btn = Some(sr);
        frame.render_widget(
            Paragraph::new(Span::styled(
                split_lbl,
                if is_split {
                    Style::default()
                        .bg(pal.pill_bg)
                        .fg(pal.pill_fg)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().bg(KEYCAP_BG).fg(pal.fg_dim)
                },
            )),
            sr,
        );
    }

    // Optional scrollback search bar
    if search_h == 1 {
        frame.render_widget(Block::default().style(Style::default().bg(pal.tb_active_bg)), rows[1]);
        let clean_q = crate::notifications::sanitize_ipc_text(&app.term_search_query);
        let status = if clean_q.is_empty() {
            " Enter: next · Shift+Enter: prev · Esc: close ".to_string()
        } else if app.term_search_matches.is_empty() {
            " 0 matches · Esc: close ".to_string()
        } else {
            format!(
                " {}/{} · Enter/Up/Down · Esc ",
                app.term_search_idx + 1,
                app.term_search_matches.len()
            )
        };
        let st_w = status.chars().count() as u16;
        let left_w = rows[1].width.saturating_sub(st_w);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" / ", Style::default().fg(pal.accent).add_modifier(Modifier::BOLD)),
                Span::styled(
                    format!("{clean_q}_"),
                    Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
                ),
            ])),
            Rect::new(rows[1].x, rows[1].y, left_w, 1),
        );
        if rows[1].width > st_w + 4 {
            frame.render_widget(
                Paragraph::new(Span::styled(status, Style::default().fg(pal.fg_muted))),
                Rect::new(rows[1].x + rows[1].width - st_w, rows[1].y, st_w, 1),
            );
        }
    }

    // Render active tab's PTY (single or vertical split)
    let body = rows[2];
    app.term_body_width = body.width;
    let active_idx = app.active_term_tab;
    let has_split = app
        .term_tabs
        .get(active_idx)
        .is_some_and(|t| t.split.is_some());

    if has_split && body.width >= 30 {
        let panes = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Percentage(50),
                Constraint::Length(1),
                Constraint::Percentage(50),
            ])
            .split(body);

        app.hits.term_primary_pane = Some(panes[0]);
        app.hits.term_split_pane = Some(panes[2]);

        let focus_split = app.term_tabs[active_idx].focus_split;
        let div_color = pal.border_active;
        for y in panes[1].y..panes[1].y + panes[1].height {
            frame.render_widget(
                Paragraph::new(Span::styled(
                    if focus_split { "▐" } else { "▌" },
                    Style::default().fg(div_color),
                )),
                Rect::new(panes[1].x, y, 1, 1),
            );
        }

        let search_q = if app.term_search_open && !app.term_search_query.is_empty() {
            Some(app.term_search_query.clone())
        } else {
            None
        };
        let sel_primary = if !focus_split { app.term_selection } else { None };
        let sel_split = if focus_split { app.term_selection } else { None };
        if let Some(tab) = app.term_tabs.get_mut(active_idx) {
            tab.primary.resize(panes[0].width, panes[0].height);
            tab.primary.render_with_overlay(
                frame,
                panes[0],
                pal.fg,
                pal.win_bg,
                focused && !focus_split && !app.term_search_open,
                sel_primary,
                if !focus_split { search_q.as_deref() } else { None },
            );
            if let Some(ref mut right_pty) = tab.split {
                right_pty.resize(panes[2].width, panes[2].height);
                right_pty.render_with_overlay(
                    frame,
                    panes[2],
                    pal.fg,
                    pal.win_bg,
                    focused && focus_split && !app.term_search_open,
                    sel_split,
                    if focus_split { search_q.as_deref() } else { None },
                );
            }
        }
    } else {
        app.hits.term_primary_pane = Some(body);
        app.hits.term_split_pane = None;
        let search_q = if app.term_search_open && !app.term_search_query.is_empty() {
            Some(app.term_search_query.clone())
        } else {
            None
        };
        let sel = app.term_selection;
        if let Some(tab) = app.term_tabs.get_mut(active_idx) {
            tab.primary.resize(body.width, body.height);
            tab.primary.render_with_overlay(
                frame,
                body,
                pal.fg,
                pal.win_bg,
                focused && !app.term_search_open,
                sel,
                search_q.as_deref(),
            );
        }
    }
}
