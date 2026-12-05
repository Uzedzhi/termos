use crate::app::App;
use crate::theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;


pub fn draw_notes_v2(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    if area.width < 34 || area.height < 10 {
        return;
    }

    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // Top note ribbon
            Constraint::Length(1), // Hairline
            Constraint::Min(4),    // Sidebar + Editor
            Constraint::Length(1), // Footer
        ])
        .split(area);

    // Top ribbon
    frame.render_widget(Block::default().style(Style::default().bg(pal.win_alt)), rows[0]);
    let active_name = app
        .notes_files
        .get(app.active_note)
        .map(|n| n.name.as_str())
        .unwrap_or("inbox.md");
    let read_only = app.notes_save_protected.is_some();
    let saved_label = if read_only {
        Span::styled("⊘ Read-only", Style::default().fg(theme::AMBER))
    } else if app.notes_dirty {
        Span::styled("● Unsaved", Style::default().fg(theme::AMBER))
    } else if app.notes_saved_flash > 0 {
        Span::styled("● Saved", Style::default().fg(theme::GREEN))
    } else {
        Span::styled("✓ Auto-saved", Style::default().fg(pal.fg_muted))
    };
    let done_count = app
        .notes_lines
        .iter()
        .filter(|l| { let t = l.trim_start(); t == "- [x]" || t == "- [X]" || t.starts_with("- [x] ") || t.starts_with("- [X] ") })
        .count();
    let total_tasks = done_count
        + app
            .notes_lines
            .iter()
            .filter(|l| { let t = l.trim_start(); t == "- [ ]" || t.starts_with("- [ ] ") })
            .count();
    let task_pill = if total_tasks > 0 {
        format!("  ✓ {done_count}/{total_tasks} tasks")
    } else {
        String::new()
    };

    // [+ New] button on top right
    let new_lbl = " + New note ";
    let nw = new_lbl.chars().count() as u16;
    let show_new = rows[0].width > nw + 30;
    let ribbon_w = if show_new {
        rows[0].width.saturating_sub(nw + 2)
    } else {
        rows[0].width
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" ▤ ", Style::default().fg(pal.accent)),
            Span::styled(
                active_name,
                Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(task_pill, Style::default().fg(theme::GREEN)),
            Span::styled("   ", Style::default()),
            saved_label,
        ])),
        Rect::new(rows[0].x, rows[0].y, ribbon_w, 1),
    );
    if show_new {
        let nr = Rect::new(rows[0].x + rows[0].width - nw - 1, rows[0].y, nw, 1);
        app.hits.notes_new_btn = Some(nr);
        frame.render_widget(
            Paragraph::new(Span::styled(
                new_lbl,
                Style::default()
                    .bg(pal.pill_bg)
                    .fg(pal.pill_fg)
                    .add_modifier(Modifier::BOLD),
            )),
            nr,
        );
    }

    frame.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(rows[1].width as usize),
            Style::default().fg(pal.border_dim),
        )),
        rows[1],
    );

    // Main split: Sidebar (26%) | Vertical line | Editor (74%)
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(26),
            Constraint::Length(1),
            Constraint::Percentage(74),
        ])
        .split(rows[2]);

    // Sidebar
    let sb = cols[0];
    app.hits.notes_sidebar_area = Some(sb);
    frame.render_widget(
        Paragraph::new(Span::styled(
            "  NOTES",
            Style::default().fg(pal.fg_muted).add_modifier(Modifier::BOLD),
        )),
        Rect::new(sb.x, sb.y, sb.width, 1),
    );
    let sb_vis = sb.height.saturating_sub(1) as usize;
    let sb_start = if app.active_note >= sb_vis && sb_vis > 0 {
        app.active_note + 1 - sb_vis
    } else {
        0
    };
    for (row_off, (idx, note)) in app.notes_files.iter().enumerate().skip(sb_start).take(sb_vis).enumerate() {
        let y = sb.y + 1 + row_off as u16;
        let r = Rect::new(sb.x, y, sb.width, 1);
        app.hits.notes_sidebar_rows.push((r, idx));
        let active = idx == app.active_note;
        let bg = if active { pal.tb_active_bg } else { pal.win_bg };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), r);
        let label: String = note.name.chars().take(sb.width.saturating_sub(6) as usize).collect();
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(if active { "▌" } else { " " }, Style::default().fg(pal.accent).bg(bg)),
                Span::styled(" ▤ ", Style::default().fg(if active { pal.accent } else { pal.fg_muted }).bg(bg)),
                Span::styled(
                    label,
                    Style::default()
                        .fg(if active { pal.fg } else { pal.fg_dim })
                        .bg(bg)
                        .add_modifier(if active { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ])),
            r,
        );
    }

    // Vertical hairline
    for y in cols[1].y..cols[1].y + cols[1].height {
        frame.render_widget(
            Paragraph::new(Span::styled("│", Style::default().fg(pal.border_dim))),
            Rect::new(cols[1].x, y, 1, 1),
        );
    }

    // Editor pane with clickable Markdown checkboxes
    let ed = cols[2];
    app.hits.notes_editor_area = Some(ed);
    let max_lines = ed.height as usize;
    let total = app.notes_lines.len();
    let max_scroll = total.saturating_sub(max_lines);
    let start = match app.notes_scroll {
        Some(s) => s.min(max_scroll),
        None => max_scroll,
    };

    for (offset, line_idx) in (start..total).enumerate() {
        let y = ed.y + offset as u16;
        let r = Rect::new(ed.x, y, ed.width, 1);
        let raw = &app.notes_lines[line_idx];
        let is_last = line_idx + 1 == total && !read_only;
        let trimmed = raw.trim_start();

        let rendered = if let Some(rest) = trimmed
            .strip_prefix("- [ ] ")
            .or_else(|| (trimmed == "- [ ]").then_some(""))
        {
            app.hits.notes_checkboxes.push((r, line_idx));
            let mut spans = vec![
                Span::styled(format!(" {:>2} ", line_idx + 1), Style::default().fg(pal.fg_muted)),
                Span::styled("○ ", Style::default().fg(theme::AMBER)),
                Span::styled(rest, Style::default().fg(pal.fg)),
            ];
            if is_last {
                spans.push(Span::styled("▏", Style::default().fg(pal.accent)));
            }
            Line::from(spans)
        } else if let Some(rest) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
            .or_else(|| (trimmed == "- [x]" || trimmed == "- [X]").then_some(""))
        {
            app.hits.notes_checkboxes.push((r, line_idx));
            let mut spans = vec![
                Span::styled(format!(" {:>2} ", line_idx + 1), Style::default().fg(pal.fg_muted)),
                Span::styled("✓ ", Style::default().fg(theme::GREEN)),
                Span::styled(
                    rest,
                    Style::default()
                        .fg(pal.fg_muted)
                        .add_modifier(Modifier::CROSSED_OUT),
                ),
            ];
            if is_last {
                spans.push(Span::styled("▏", Style::default().fg(pal.accent)));
            }
            Line::from(spans)
        } else if trimmed.starts_with('#') {
            let mut spans = vec![
                Span::styled(format!(" {:>2} ", line_idx + 1), Style::default().fg(pal.fg_muted)),
                Span::styled(
                    raw.as_str(),
                    Style::default().fg(pal.fg).add_modifier(Modifier::BOLD),
                ),
            ];
            if is_last {
                spans.push(Span::styled("▏", Style::default().fg(pal.accent)));
            }
            Line::from(spans)
        } else {
            let mut spans = vec![
                Span::styled(format!(" {:>2} ", line_idx + 1), Style::default().fg(pal.fg_muted)),
                Span::styled(raw.as_str(), Style::default().fg(pal.fg_dim)),
            ];
            if is_last {
                spans.push(Span::styled("▏", Style::default().fg(pal.accent)));
            }
            Line::from(spans)
        };

        frame.render_widget(Paragraph::new(rendered), r);
    }

    // Footer
    frame.render_widget(Block::default().style(Style::default().bg(pal.topbar_bg)), rows[3]);
    let hints: &[(&str, &str)] = if read_only {
        &[
            ("Read-only", "File protected"),
            ("Click sidebar", "Switch note"),
            ("Ctrl+N", "New note"),
        ]
    } else {
        &[
            ("Type", "Write"),
            ("Click ○/✓", "Toggle task"),
            ("Ctrl+T", "New task"),
            ("Ctrl+N", "New note"),
        ]
    };
    let mut spans = vec![Span::styled(" ", Style::default().bg(pal.topbar_bg))];
    for (k, d) in hints {
        spans.push(Span::styled(
            format!(" {k} "),
            Style::default().bg(pal.keycap_bg).fg(pal.fg),
        ));
        spans.push(Span::styled(
            format!(" {d}  "),
            Style::default().bg(pal.topbar_bg).fg(pal.fg_muted),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), rows[3]);
}
