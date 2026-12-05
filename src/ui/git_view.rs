use crate::app::App;
use crate::git::{DiffLineKind, FileStatusKind, GitTab};
use crate::theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph};
use ratatui::Frame;

const ADD_BG: Color = Color::Rgb(19, 32, 25);
const DEL_BG: Color = Color::Rgb(35, 20, 22);
const HUNK_BG: Color = Color::Rgb(22, 25, 33);
const HASH_FG: Color = Color::Rgb(132, 158, 198);
const FOOTER_BG: Color = Color::Rgb(14, 16, 20);
const KEYCAP_BG: Color = Color::Rgb(30, 34, 42);

pub fn draw_git_workbench(frame: &mut Frame, app: &mut App, area: Rect) {
    if area.width < 40 || area.height < 12 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Resize window to view termos Git",
                Style::default().fg(theme::FG_DIM),
            )),
            area,
        );
        return;
    }

    frame.render_widget(
        Block::default().style(Style::default().bg(theme::WIN_BG)),
        area,
    );

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1), // 0: Repo telemetry ribbon
            Constraint::Length(1), // 1: Hairline
            Constraint::Length(1), // 2: Segmented icon tabs
            Constraint::Length(1), // 3: Hairline
            Constraint::Min(6),    // 4: Main 2-column workbench
            Constraint::Length(1), // 5: Keycap footer
        ])
        .split(area);

    draw_telemetry_ribbon(frame, app, rows[0]);
    draw_hairline(frame, rows[1]);
    draw_tab_strip(frame, app, rows[2]);
    draw_hairline(frame, rows[3]);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(38),
            Constraint::Length(1),
            Constraint::Percentage(62),
        ])
        .split(rows[4]);

    draw_master_pane(frame, app, cols[0]);
    draw_vertical_hairline(frame, cols[1]);
    draw_inspector_pane(frame, app, cols[2]);
    draw_footer_bar(frame, app, rows[5]);
}

fn draw_telemetry_ribbon(frame: &mut Frame, app: &mut App, area: Rect) {
    frame.render_widget(
        Block::default().style(Style::default().bg(theme::WIN_ALT)),
        area,
    );

    let changed = app.git.files.len();
    let status_span = if changed == 0 {
        Span::styled("✓ Clean", Style::default().fg(theme::GREEN))
    } else {
        Span::styled(
            format!("● {changed} changed"),
            Style::default().fg(theme::AMBER),
        )
    };

    let mut left = vec![
        Span::styled(" ◈ ", Style::default().fg(theme::FG).add_modifier(Modifier::BOLD)),
        Span::styled(
            app.git.repo_name.clone(),
            Style::default().fg(theme::FG).add_modifier(Modifier::BOLD),
        ),
        Span::styled("   ⌥ ", Style::default().fg(theme::FG_MUTED)),
        Span::styled(
            app.git.branch.clone(),
            Style::default().fg(theme::FG).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  ↑{} ↓{}", app.git.ahead, app.git.behind),
            Style::default().fg(theme::FG_MUTED),
        ),
        Span::styled("   ", Style::default()),
        status_span,
    ];

    // Right-aligned quiet action buttons
    let actions: [(&str, &str); 4] = [
        ("stage_all", " + Stage all "),
        ("push", " ↑ Push "),
        ("pull", " ↓ Pull "),
        ("refresh", " ↻ "),
    ];
    let total_btn_w: u16 = actions
        .iter()
        .map(|(_, lbl)| lbl.chars().count() as u16 + 1)
        .sum::<u16>()
        + 1;

    if area.width > total_btn_w + 30 {
        let left_area = Rect::new(area.x, area.y, area.width - total_btn_w, 1);
        frame.render_widget(Paragraph::new(Line::from(left)), left_area);

        let mut x = area.x + area.width - total_btn_w;
        for (action_id, label) in actions {
            let w = label.chars().count() as u16;
            let rect = Rect::new(x, area.y, w, 1);
            app.hits.git_action_btns.push((rect, action_id));
            let style = if action_id == "stage_all" && app.git.unstaged_count() > 0 {
                Style::default()
                    .bg(theme::PILL_ACTIVE_BG)
                    .fg(theme::PILL_ACTIVE_FG)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().bg(KEYCAP_BG).fg(theme::FG_DIM)
            };
            frame.render_widget(Paragraph::new(Span::styled(label, style)), rect);
            x += w + 1;
        }
    } else {
        left.truncate(5);
        frame.render_widget(Paragraph::new(Line::from(left)), area);
    }
}

fn draw_tab_strip(frame: &mut Frame, app: &mut App, area: Rect) {
    frame.render_widget(
        Block::default().style(Style::default().bg(theme::WIN_BG)),
        area,
    );

    let mut x = area.x + 1;
    for tab in GitTab::ALL {
        let active = app.git.tab == tab;
        let count_suffix = match tab {
            GitTab::Changes if !app.git.files.is_empty() => format!(" {}", app.git.files.len()),
            GitTab::Graph if !app.git.commits.is_empty() => format!(" {}", app.git.commits.len()),
            GitTab::Branches if !app.git.branches.is_empty() => {
                format!(" {}", app.git.branches.len())
            }
            GitTab::Stash if !app.git.stashes.is_empty() => format!(" {}", app.git.stashes.len()),
            _ => String::new(),
        };
        let label = format!(" {} {}{} ", tab.icon(), tab.label(), count_suffix);
        let w = label.chars().count() as u16;
        if x + w >= area.x + area.width {
            break;
        }
        let rect = Rect::new(x, area.y, w, 1);
        app.hits.git_tabs.push((rect, tab));

        let style = if active {
            Style::default()
                .bg(theme::PILL_ACTIVE_BG)
                .fg(theme::PILL_ACTIVE_FG)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(theme::WIN_BG).fg(theme::FG_DIM)
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), rect);
        x += w + 1;
    }
}

fn draw_master_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    match app.git.tab {
        GitTab::Changes => draw_changes_pane(frame, app, area),
        GitTab::Graph => draw_graph_pane(frame, app, area),
        GitTab::Branches => draw_branches_pane(frame, app, area),
        GitTab::Stash => draw_stash_pane(frame, app, area),
    }
}

fn draw_changes_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(4),    // File list
            Constraint::Length(1), // Hairline
            Constraint::Length(4), // Inline commit composer
        ])
        .split(area);

    let list_area = chunks[0];
    if app.git.files.is_empty() {
        let msg = vec![
            Line::from(""),
            Line::from(Span::styled(
                "   ✓  Working tree clean",
                Style::default()
                    .fg(theme::GREEN)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(""),
            Line::from(Span::styled(
                "   No staged or modified files.",
                Style::default().fg(theme::FG_DIM),
            )),
            Line::from(Span::styled(
                "   Press 2 for ◉ Graph history.",
                Style::default().fg(theme::FG_MUTED),
            )),
        ];
        frame.render_widget(Paragraph::new(msg), list_area);
    } else {
        enum ChangesRow {
            StagedHeader(usize),
            Spacer,
            UnstagedHeader(usize),
            File(usize),
        }

        let staged_n = app.git.staged_count();
        let unstaged_n = app.git.unstaged_count();
        let mut rows_vec = Vec::with_capacity(app.git.files.len() + 3);
        let mut added_staged_hdr = false;
        let mut added_unstaged_hdr = false;
        let mut selected_row = 0usize;

        for (idx, file) in app.git.files.iter().enumerate() {
            if file.staged && !added_staged_hdr {
                added_staged_hdr = true;
                rows_vec.push(ChangesRow::StagedHeader(staged_n));
            } else if !file.staged && !added_unstaged_hdr {
                added_unstaged_hdr = true;
                if added_staged_hdr {
                    rows_vec.push(ChangesRow::Spacer);
                }
                rows_vec.push(ChangesRow::UnstagedHeader(unstaged_n));
            }
            if idx == app.git.selected_file {
                selected_row = rows_vec.len();
            }
            rows_vec.push(ChangesRow::File(idx));
        }

        let visible = list_area.height as usize;
        let start = if visible > 0 && selected_row >= visible {
            selected_row + 1 - visible
        } else {
            0
        };

        let max_y = list_area.y + list_area.height;
        for (y, item) in (list_area.y..max_y).zip(rows_vec.into_iter().skip(start)) {
            match item {
                ChangesRow::StagedHeader(n) => {
                    let hdr = Line::from(vec![
                        Span::styled("  ✓ ", Style::default().fg(theme::GREEN)),
                        Span::styled(
                            format!("Staged ({n})"),
                            Style::default().fg(theme::FG_DIM).add_modifier(Modifier::BOLD),
                        ),
                    ]);
                    frame.render_widget(Paragraph::new(hdr), Rect::new(list_area.x, y, list_area.width, 1));
                }
                ChangesRow::Spacer => {}
                ChangesRow::UnstagedHeader(n) => {
                    let hdr = Line::from(vec![
                        Span::styled("  ○ ", Style::default().fg(theme::AMBER)),
                        Span::styled(
                            format!("Changes ({n})"),
                            Style::default().fg(theme::FG_DIM).add_modifier(Modifier::BOLD),
                        ),
                    ]);
                    frame.render_widget(Paragraph::new(hdr), Rect::new(list_area.x, y, list_area.width, 1));
                }
                ChangesRow::File(idx) => {
                    let file = &app.git.files[idx];
                    let selected = idx == app.git.selected_file;
                    let row_rect = Rect::new(list_area.x, y, list_area.width, 1);
                    app.hits.git_list_rows.push((row_rect, idx));
                    app.hits
                        .git_stage_btns
                        .push((Rect::new(list_area.x + 1, y, 4, 1), idx));

                    let bg = if selected { theme::TB_ACTIVE_BG } else { theme::WIN_BG };
                    let (glyph_color, check_glyph, check_color) = (
                        status_color(file.kind),
                        if file.staged { "✓" } else { "○" },
                        if file.staged { theme::GREEN } else { theme::FG_MUTED },
                    );

                    let max_path_w = list_area.width.saturating_sub(10) as usize;
                    let clean_path = crate::notifications::sanitize_ipc_text(&file.path);
                    let display_path = truncate_middle(&clean_path, max_path_w);
                    let (dir_part, file_part) = split_dir_file(&display_path);

                    let row = Line::from(vec![
                        Span::styled(
                            if selected { "▌" } else { " " },
                            Style::default().fg(theme::FG).bg(bg),
                        ),
                        Span::styled(format!(" {check_glyph} "), Style::default().fg(check_color).bg(bg)),
                        Span::styled(
                            format!("{} ", file.kind.glyph()),
                            Style::default().fg(glyph_color).bg(bg),
                        ),
                        Span::styled(dir_part, Style::default().fg(theme::FG_MUTED).bg(bg)),
                        Span::styled(
                            file_part,
                            Style::default()
                                .fg(if selected { theme::FG } else { theme::FG_DIM })
                                .bg(bg)
                                .add_modifier(if selected { Modifier::BOLD } else { Modifier::empty() }),
                        ),
                    ]);

                    frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);
                    frame.render_widget(Paragraph::new(row), row_rect);
                }
            }
        }
    }

    draw_hairline(frame, chunks[1]);
    draw_commit_composer(frame, app, chunks[2]);
}

fn draw_commit_composer(frame: &mut Frame, app: &mut App, area: Rect) {
    let inner_box = Rect::new(
        area.x + 1,
        area.y,
        area.width.saturating_sub(2),
        area.height,
    );

    let border_fg = if app.git.commit_editing {
        theme::BORDER_ACTIVE
    } else {
        theme::BORDER_DIM
    };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_fg))
        .style(Style::default().bg(theme::WIN_ALT));
    let content = block.inner(inner_box);
    frame.render_widget(block, inner_box);

    if content.width < 12 || content.height == 0 {
        return;
    }
    app.hits.git_commit_box = Some(inner_box);

    let can_commit = app.git.staged_count() > 0 && !app.git.commit_msg.trim().is_empty();
    let btn_label = " ◉ Commit ";
    let btn_w = btn_label.chars().count() as u16;

    let msg_w = content.width.saturating_sub(btn_w + 1);
    let msg_rect = Rect::new(content.x, content.y, msg_w, 1);
    let btn_rect = Rect::new(content.x + msg_w + 1, content.y, btn_w, 1);
    app.hits.git_action_btns.push((btn_rect, "commit"));

    let msg_line = if app.git.commit_msg.is_empty() && !app.git.commit_editing {
        Line::from(Span::styled(
            " Commit message (press c)",
            Style::default().fg(theme::FG_MUTED),
        ))
    } else {
        let clean_msg = crate::notifications::sanitize_ipc_text(&app.git.commit_msg);
        let max_c = msg_w.saturating_sub(3) as usize;
        let chars: Vec<char> = clean_msg.chars().collect();
        let shown = if max_c == 0 {
            String::new()
        } else if chars.len() <= max_c {
            clean_msg
        } else {
            let tail: String = chars[chars.len() - max_c.saturating_sub(1)..].iter().collect();
            format!("…{tail}")
        };
        let mut spans = vec![Span::styled(
            format!(" {shown}"),
            Style::default().fg(theme::FG),
        )];
        if app.git.commit_editing {
            spans.push(Span::styled("▏", Style::default().fg(theme::FG)));
        }
        Line::from(spans)
    };
    frame.render_widget(Paragraph::new(msg_line), msg_rect);

    let btn_style = if can_commit {
        Style::default()
            .bg(theme::PILL_ACTIVE_BG)
            .fg(theme::PILL_ACTIVE_FG)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().bg(KEYCAP_BG).fg(theme::FG_MUTED)
    };
    frame.render_widget(Paragraph::new(Span::styled(btn_label, btn_style)), btn_rect);

    if content.height >= 2 {
        let sub_rect = Rect::new(content.x, content.y + 1, content.width, 1);
        let staged = app.git.staged_count();
        let hint = if app.git.commit_editing {
            " Enter to commit · Esc to cancel".to_string()
        } else if staged == 0 {
            " Space stages file · a stages all".to_string()
        } else {
            format!(" {staged} staged ready · Enter or click Commit")
        };
        frame.render_widget(
            Paragraph::new(Span::styled(hint, Style::default().fg(theme::FG_MUTED))),
            sub_rect,
        );
    }
}

fn draw_graph_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    if app.git.commits.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "   No commits yet.",
                Style::default().fg(theme::FG_MUTED),
            )),
            area,
        );
        return;
    }

    let visible = area.height as usize;
    let start = if app.git.selected_commit >= visible {
        app.git.selected_commit + 1 - visible
    } else {
        0
    };

    for (row_offset, idx) in (start..app.git.commits.len()).take(visible).enumerate() {
        let c = &app.git.commits[idx];
        let y = area.y + row_offset as u16;
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.git_list_rows.push((row_rect, idx));

        let selected = idx == app.git.selected_commit;
        let bg = if selected { theme::TB_ACTIVE_BG } else { theme::WIN_BG };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let graph_fg = if c.is_head {
            theme::GREEN
        } else if selected {
            theme::FG
        } else {
            theme::FG_MUTED
        };

        let mut spans = vec![
            Span::styled(
                if selected { "▌" } else { " " },
                Style::default().fg(theme::FG).bg(bg),
            ),
            Span::styled(
                format!(" {}", c.graph),
                Style::default().fg(graph_fg).bg(bg),
            ),
            Span::styled(
                format!("{} ", c.short_hash),
                Style::default().fg(HASH_FG).bg(bg),
            ),
        ];

        let mut used = 2 + c.graph.chars().count() + c.short_hash.chars().count() + 1;
        if let Some(first_ref) = c.refs.first() {
            let tag_pill = format!("{first_ref} ");
            let pill_w = tag_pill.chars().count();
            if used + pill_w + 8 < area.width as usize {
                spans.push(Span::styled(
                    format!("[{first_ref}]"),
                    Style::default()
                        .fg(if c.is_head { theme::AMBER } else { theme::FG_DIM })
                        .bg(bg),
                ));
                spans.push(Span::styled(" ", Style::default().bg(bg)));
                used += pill_w + 2;
            }
        }

        let remaining = (area.width as usize).saturating_sub(used + 1);
        let subj = truncate_tail(&c.subject, remaining);
        spans.push(Span::styled(
            subj,
            Style::default()
                .fg(if selected { theme::FG } else { theme::FG_DIM })
                .bg(bg)
                .add_modifier(if selected { Modifier::BOLD } else { Modifier::empty() }),
        ));

        frame.render_widget(Paragraph::new(Line::from(spans)), row_rect);
    }
}

fn draw_branches_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut y = area.y;
    let max_y = area.y + area.height;

    let hdr = Line::from(vec![
        Span::styled("  ⌥ ", Style::default().fg(theme::FG_DIM)),
        Span::styled(
            format!("Local Branches ({})", app.git.branches.len()),
            Style::default().fg(theme::FG_DIM).add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(hdr), Rect::new(area.x, y, area.width, 1));
    y += 1;

    let visible = area.height.saturating_sub(1) as usize;
    let start = if app.git.selected_branch >= visible && visible > 0 { app.git.selected_branch + 1 - visible } else { 0 };
    for (idx, b) in app.git.branches.iter().enumerate().skip(start) {
        if y >= max_y {
            break;
        }
        let selected = idx == app.git.selected_branch;
        let bg = if selected { theme::TB_ACTIVE_BG } else { theme::WIN_BG };
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.git_list_rows.push((row_rect, idx));
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let icon = if b.current { "◉" } else { "○" };
        let icon_fg = if b.current { theme::GREEN } else { theme::FG_MUTED };
        let time_str = format!(" {}", b.rel_time);
        let name_max = (area.width as usize).saturating_sub(time_str.chars().count() + 8);
        let clean_name = crate::notifications::sanitize_ipc_text(&b.name);
        let name_shown = truncate_tail(&clean_name, name_max);

        let row = Line::from(vec![
            Span::styled(
                if selected { "▌" } else { " " },
                Style::default().fg(theme::FG).bg(bg),
            ),
            Span::styled(format!(" {icon} "), Style::default().fg(icon_fg).bg(bg)),
            Span::styled(
                name_shown,
                Style::default()
                    .fg(if b.current || selected { theme::FG } else { theme::FG_DIM })
                    .bg(bg)
                    .add_modifier(if b.current { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(time_str, Style::default().fg(theme::FG_MUTED).bg(bg)),
        ]);
        frame.render_widget(Paragraph::new(row), row_rect);
        y += 1;
    }
}

fn draw_stash_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    let mut y = area.y;
    let max_y = area.y + area.height;

    let hdr_rect = Rect::new(area.x, y, area.width, 1);
    let btn_label = " + Stash ";
    let btn_w = btn_label.chars().count() as u16;
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("  ▤ ", Style::default().fg(theme::FG_DIM)),
            Span::styled(
                format!("Stashes ({})", app.git.stashes.len()),
                Style::default().fg(theme::FG_DIM).add_modifier(Modifier::BOLD),
            ),
        ])),
        hdr_rect,
    );
    if area.width > btn_w + 14 {
        let btn_rect = Rect::new(area.x + area.width - btn_w - 1, y, btn_w, 1);
        app.hits.git_action_btns.push((btn_rect, "stash_push"));
        frame.render_widget(
            Paragraph::new(Span::styled(
                btn_label,
                Style::default().bg(KEYCAP_BG).fg(theme::FG_DIM),
            )),
            btn_rect,
        );
    }
    y += 1;

    if app.git.stashes.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "   No saved stashes. Press s to stash.",
                Style::default().fg(theme::FG_MUTED),
            )),
            Rect::new(area.x, y + 1, area.width, 1),
        );
        return;
    }

    let visible = area.height.saturating_sub(1) as usize;
    let start = if app.git.selected_stash >= visible && visible > 0 { app.git.selected_stash + 1 - visible } else { 0 };
    for (idx, st) in app.git.stashes.iter().enumerate().skip(start) {
        if y >= max_y {
            break;
        }
        let selected = idx == app.git.selected_stash;
        let bg = if selected { theme::TB_ACTIVE_BG } else { theme::WIN_BG };
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.git_list_rows.push((row_rect, idx));
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let max_msg = (area.width as usize).saturating_sub(16);
        let row = Line::from(vec![
            Span::styled(
                if selected { "▌" } else { " " },
                Style::default().fg(theme::FG).bg(bg),
            ),
            Span::styled(" ▤ ", Style::default().fg(theme::AMBER).bg(bg)),
            Span::styled(format!("{} ", st.index), Style::default().fg(HASH_FG).bg(bg)),
            Span::styled(
                truncate_tail(&st.message, max_msg),
                Style::default()
                    .fg(if selected { theme::FG } else { theme::FG_DIM })
                    .bg(bg),
            ),
        ]);
        frame.render_widget(Paragraph::new(row), row_rect);
        y += 1;
    }
}

fn draw_inspector_pane(frame: &mut Frame, app: &mut App, area: Rect) {
    app.hits.git_diff_area = Some(area);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2), // Inspector header + Diff Pulse Bar
            Constraint::Length(1), // Hairline
            Constraint::Min(3),    // Line-numbered diff lens
        ])
        .split(area);

    // Header row 1: Title + Diff Pulse Bar
    let hdr_r1 = Rect::new(chunks[0].x, chunks[0].y, chunks[0].width, 1);
    let hdr_r2 = Rect::new(chunks[0].x, chunks[0].y + 1, chunks[0].width, 1);

    let adds = app.git.diff.additions;
    let dels = app.git.diff.deletions;
    let pulse_spans = build_diff_pulse_bar(adds, dels);
    let pulse_w: usize = pulse_spans.iter().map(|s| s.content.chars().count()).sum();

    let title_max = (hdr_r1.width as usize).saturating_sub(pulse_w + 4);
    let mut r1_spans = vec![Span::styled(
        format!(" {}", truncate_tail(&app.git.diff.title, title_max)),
        Style::default().fg(theme::FG).add_modifier(Modifier::BOLD),
    )];
    let title_used = r1_spans[0].content.chars().count();
    let pad = (hdr_r1.width as usize).saturating_sub(title_used + pulse_w + 1);
    if pad > 0 {
        r1_spans.push(Span::raw(" ".repeat(pad)));
    }
    r1_spans.extend(pulse_spans);
    frame.render_widget(Paragraph::new(Line::from(r1_spans)), hdr_r1);

    // Header row 2: Subtitle + scroll indicator
    let diff_area = chunks[2];
    let visible = diff_area.height as usize;
    app.git.diff_viewport_height = visible.max(1);
    let total_lines = app.git.diff.lines.len();
    let start = app
        .git
        .diff_scroll
        .min(total_lines.saturating_sub(visible.max(1)));
    let scroll_badge = if total_lines > 0 {
        format!("L{}/{} ", start + 1, total_lines)
    } else {
        String::new()
    };
    let sub_max = (hdr_r2.width as usize).saturating_sub(scroll_badge.chars().count() + 3);
    let sub_text = format!(" {}", truncate_tail(&app.git.diff.subtitle, sub_max));
    let sub_pad = (hdr_r2.width as usize)
        .saturating_sub(sub_text.chars().count() + scroll_badge.chars().count());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(sub_text, Style::default().fg(theme::FG_MUTED)),
            Span::raw(" ".repeat(sub_pad)),
            Span::styled(scroll_badge, Style::default().fg(theme::FG_MUTED)),
        ])),
        hdr_r2,
    );

    draw_hairline(frame, chunks[1]);

    // Line-numbered diff lens

    for (row_offset, line) in app
        .git
        .diff
        .lines
        .iter()
        .skip(start)
        .take(visible)
        .enumerate()
    {
        let y = diff_area.y + row_offset as u16;
        let row_rect = Rect::new(diff_area.x, y, diff_area.width, 1);

        let (bg, rail, rail_fg, text_fg) = match line.kind {
            DiffLineKind::Add => (ADD_BG, "┃", theme::GREEN, theme::FG),
            DiffLineKind::Del => (DEL_BG, "┃", theme::RED, theme::FG_DIM),
            DiffLineKind::Hunk => (HUNK_BG, "┄", HASH_FG, HASH_FG),
            DiffLineKind::Header => (theme::WIN_BG, "·", theme::FG_MUTED, theme::FG_MUTED),
            DiffLineKind::Context => (theme::WIN_BG, "·", theme::BORDER_DIM, theme::FG_DIM),
        };

        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let old_str = line
            .old_ln
            .map(|n| format!("{n:>4}"))
            .unwrap_or_else(|| "    ".to_string());
        let new_str = line
            .new_ln
            .map(|n| format!("{n:>4}"))
            .unwrap_or_else(|| "    ".to_string());

        let code_max = (diff_area.width as usize).saturating_sub(14);
        let code_text = truncate_tail(&line.text, code_max);

        let rendered = if line.kind == DiffLineKind::Hunk {
            Line::from(vec![
                Span::styled("  ┄┄ ", Style::default().fg(theme::FG_MUTED).bg(bg)),
                Span::styled(
                    truncate_tail(&line.text, (diff_area.width as usize).saturating_sub(8)),
                    Style::default().fg(HASH_FG).bg(bg),
                ),
            ])
        } else {
            Line::from(vec![
                Span::styled(format!(" {old_str} "), Style::default().fg(theme::FG_MUTED).bg(bg)),
                Span::styled(format!("{new_str} "), Style::default().fg(theme::FG_MUTED).bg(bg)),
                Span::styled(format!("{rail} "), Style::default().fg(rail_fg).bg(bg)),
                Span::styled(code_text, Style::default().fg(text_fg).bg(bg)),
            ])
        };

        frame.render_widget(Paragraph::new(rendered), row_rect);
    }
}

fn draw_footer_bar(frame: &mut Frame, app: &App, area: Rect) {
    frame.render_widget(
        Block::default().style(Style::default().bg(FOOTER_BG)),
        area,
    );

    let hints: &[(&str, &str)] = match app.git.tab {
        GitTab::Changes => &[
            ("Space", "Stage"),
            ("c", "Commit"),
            ("a", "Stage all"),
            ("x", "Discard"),
            ("s", "Stash"),
            ("1-4", "Tabs"),
            ("r", "Sync"),
        ],
        GitTab::Graph => &[
            ("j/k", "Commits"),
            ("PgUp/Dn", "Scroll patch"),
            ("1-4", "Tabs"),
            ("r", "Sync"),
        ],
        GitTab::Branches => &[
            ("Enter", "Checkout"),
            ("j/k", "Select"),
            ("1-4", "Tabs"),
            ("r", "Sync"),
        ],
        GitTab::Stash => &[
            ("Enter", "Pop stash"),
            ("s", "Stash now"),
            ("1-4", "Tabs"),
            ("r", "Sync"),
        ],
    };

    let mut spans = vec![Span::styled(" ", Style::default().bg(FOOTER_BG))];
    for (key, desc) in hints {
        spans.push(Span::styled(
            format!(" {key} "),
            Style::default().bg(KEYCAP_BG).fg(theme::FG),
        ));
        spans.push(Span::styled(
            format!(" {desc}  "),
            Style::default().bg(FOOTER_BG).fg(theme::FG_MUTED),
        ));
    }

    if let Some((ref msg, is_err)) = app.git.status_notice {
        let clean = crate::notifications::sanitize_ipc_text(msg);
        let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
        let notice_w = clean.chars().count() + 4;
        if (area.width as usize) > used + notice_w {
            let pad = (area.width as usize) - used - notice_w;
            spans.push(Span::styled(" ".repeat(pad), Style::default().bg(FOOTER_BG)));
            spans.push(Span::styled(
                format!("● {clean} "),
                Style::default()
                    .bg(FOOTER_BG)
                    .fg(if is_err { theme::RED } else { theme::GREEN }),
            ));
        } else if is_err || app.git.pending_discard.is_some() {
            spans = vec![Span::styled(
                format!(" ● {} ", truncate_tail(&clean, (area.width as usize).saturating_sub(4))),
                Style::default()
                    .bg(FOOTER_BG)
                    .fg(if is_err { theme::RED } else { theme::GREEN })
                    .add_modifier(Modifier::BOLD),
            )];
        }
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn build_diff_pulse_bar(adds: usize, dels: usize) -> Vec<Span<'static>> {
    if adds == 0 && dels == 0 {
        return Vec::new();
    }
    let total = adds + dels;
    let bar_len = 10usize;
    let add_blocks = ((adds * bar_len) + total / 2) / total;
    let add_blocks = add_blocks.clamp(if adds > 0 { 1 } else { 0 }, if dels > 0 { bar_len - 1 } else { bar_len });
    let del_blocks = bar_len - add_blocks;

    vec![
        Span::styled(format!("+{adds} "), Style::default().fg(theme::GREEN)),
        Span::styled(format!("-{dels}  "), Style::default().fg(theme::RED)),
        Span::styled("▓".repeat(add_blocks), Style::default().fg(theme::GREEN)),
        Span::styled("░".repeat(del_blocks), Style::default().fg(theme::RED)),
    ]
}

fn status_color(kind: FileStatusKind) -> Color {
    match kind {
        FileStatusKind::Added | FileStatusKind::Untracked => theme::GREEN,
        FileStatusKind::Modified => theme::AMBER,
        FileStatusKind::Deleted => theme::RED,
        FileStatusKind::Renamed => theme::FG_DIM,
    }
}

fn draw_hairline(frame: &mut Frame, area: Rect) {
    let line = "─".repeat(area.width as usize);
    frame.render_widget(
        Paragraph::new(Span::styled(line, Style::default().fg(theme::BORDER_DIM))),
        area,
    );
}

fn draw_vertical_hairline(frame: &mut Frame, area: Rect) {
    for y in area.y..area.y + area.height {
        frame.render_widget(
            Paragraph::new(Span::styled("│", Style::default().fg(theme::BORDER_DIM))),
            Rect::new(area.x, y, 1, 1),
        );
    }
}

fn split_dir_file(path: &str) -> (String, String) {
    if let Some((dir, file)) = path.rsplit_once('/') {
        (format!("{dir}/"), file.to_string())
    } else {
        (String::new(), path.to_string())
    }
}

fn truncate_tail(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else if max_chars <= 1 {
        "…".to_string()
    } else {
        let mut out: String = s.chars().take(max_chars - 1).collect();
        out.push('…');
        out
    }
}

fn truncate_middle(s: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = s.chars().count();
    if count <= max_chars {
        return s.to_string();
    }
    if max_chars <= 5 {
        return truncate_tail(s, max_chars);
    }
    let tail_len = max_chars - 2;
    let tail: String = s.chars().skip(count.saturating_sub(tail_len)).collect();
    format!("…/{tail}")
}
