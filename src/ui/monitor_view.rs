use crate::app::App;
use crate::theme;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Sparkline};
use ratatui::Frame;


pub fn draw_monitor_v2(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    if area.width < 42 || area.height < 14 {
        frame.render_widget(
            Paragraph::new(Span::styled(
                " Resize window to view Mission Control",
                Style::default().fg(pal.fg_dim),
            )),
            area,
        );
        return;
    }

    frame.render_widget(Block::default().style(Style::default().bg(pal.win_bg)), area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(6), // Top 3 telemetry cards (CPU sparkline, RAM sparkline, Disk & Load)
            Constraint::Length(1), // Hairline
            Constraint::Length(1), // Sub-tabs (Processes | Open Ports) + search
            Constraint::Length(1), // Hairline
            Constraint::Min(5),    // Active table
            Constraint::Length(1), // Footer keycaps
        ])
        .split(area);

    draw_telemetry_cards(frame, app, rows[0]);
    draw_hairline(frame, rows[1], pal.border_dim);
    draw_monitor_tabs(frame, app, rows[2]);
    draw_hairline(frame, rows[3], pal.border_dim);

    if app.monitor_tab == 0 {
        draw_processes_table(frame, app, rows[4]);
    } else {
        draw_ports_table(frame, app, rows[4]);
    }

    draw_monitor_footer(frame, app, rows[5]);
}

fn draw_telemetry_cards(frame: &mut Frame, app: &App, area: Rect) {
    let pal = theme::palette();
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(34),
            Constraint::Percentage(34),
            Constraint::Percentage(32),
        ])
        .split(area);

    // Card 1: CPU Sparkline
    let cpu_box = shrink_card(cols[0]);
    let cpu_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_dim))
        .style(Style::default().bg(pal.win_alt));
    let cpu_inner = cpu_block.inner(cpu_box);
    frame.render_widget(cpu_block, cpu_box);

    if cpu_inner.height >= 3 {
        let hdr = Rect::new(cpu_inner.x, cpu_inner.y, cpu_inner.width, 1);
        let spark_rect = Rect::new(cpu_inner.x + 1, cpu_inner.y + 1, cpu_inner.width.saturating_sub(2), cpu_inner.height - 1);
        let cpu_pct = app.telemetry.cpu_total_pct;
        let cpu_color = if cpu_pct > 80 {
            theme::RED
        } else if cpu_pct > 50 {
            theme::AMBER
        } else {
            theme::GREEN
        };
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" ◈ CPU  ", Style::default().fg(pal.fg_dim)),
                Span::styled(
                    format!("{cpu_pct:>3}%"),
                    Style::default().fg(cpu_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  ({} cores)", app.telemetry.cpu_cores_pct.len().max(1)),
                    Style::default().fg(pal.fg_muted),
                ),
            ])),
            hdr,
        );
        let data: Vec<u64> = app.telemetry.cpu_history.iter().copied().collect();
        frame.render_widget(
            Sparkline::default()
                .data(&data)
                .max(100)
                .style(Style::default().fg(cpu_color).bg(pal.win_alt)),
            spark_rect,
        );
    }

    // Card 2: Memory Sparkline
    let mem_box = shrink_card(cols[1]);
    let mem_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_dim))
        .style(Style::default().bg(pal.win_alt));
    let mem_inner = mem_block.inner(mem_box);
    frame.render_widget(mem_block, mem_box);

    if mem_inner.height >= 3 {
        let hdr = Rect::new(mem_inner.x, mem_inner.y, mem_inner.width, 1);
        let spark_rect = Rect::new(mem_inner.x + 1, mem_inner.y + 1, mem_inner.width.saturating_sub(2), mem_inner.height - 1);
        let mem_pct = app.telemetry.mem_pct();
        let mem_color = if mem_pct > 85 {
            theme::RED
        } else if mem_pct > 65 {
            theme::AMBER
        } else {
            pal.accent
        };
        let used_gb = app.telemetry.mem_used_mb as f64 / 1024.0;
        let tot_gb = app.telemetry.mem_total_mb as f64 / 1024.0;
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" ◫ RAM  ", Style::default().fg(pal.fg_dim)),
                Span::styled(
                    format!("{mem_pct:>3}%"),
                    Style::default().fg(mem_color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  {used_gb:.1}/{tot_gb:.1}G"),
                    Style::default().fg(pal.fg_muted),
                ),
            ])),
            hdr,
        );
        let data: Vec<u64> = app.telemetry.mem_history.iter().copied().collect();
        frame.render_widget(
            Sparkline::default()
                .data(&data)
                .max(100)
                .style(Style::default().fg(mem_color).bg(pal.win_alt)),
            spark_rect,
        );
    }

    // Card 3: Disk & Load Telemetry
    let sys_box = shrink_card(cols[2]);
    let sys_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(pal.border_dim))
        .style(Style::default().bg(pal.win_alt));
    let sys_inner = sys_block.inner(sys_box);
    frame.render_widget(sys_block, sys_box);

    let disk_pct = app.telemetry.disk_pct();
    let filled = ((disk_pct as usize) * 10 / 100).min(10);
    let bar = format!("{}{}", "▓".repeat(filled), "░".repeat(10 - filled));
    let (l1, l5, l15) = app.telemetry.load_avg;

    let lines = vec![
        Line::from(vec![
            Span::styled(" ▤ Disk ", Style::default().fg(pal.fg_dim)),
            Span::styled(bar, Style::default().fg(pal.accent)),
            Span::styled(format!(" {disk_pct}%"), Style::default().fg(pal.fg)),
        ]),
        Line::from(vec![
            Span::styled("   ", Style::default()),
            Span::styled(
                format!("{:.0}/{:.0} GB root", app.telemetry.disk_used_gb, app.telemetry.disk_total_gb),
                Style::default().fg(pal.fg_muted),
            ),
        ]),
        Line::from(vec![
            Span::styled(" ◉ Load ", Style::default().fg(pal.fg_dim)),
            Span::styled(format!("{l1:.2} {l5:.2} {l15:.2}"), Style::default().fg(pal.fg)),
        ]),
        Line::from(vec![
            Span::styled("   Up   ", Style::default().fg(pal.fg_muted)),
            Span::styled(app.telemetry.uptime_formatted(), Style::default().fg(pal.fg_dim)),
        ]),
    ];
    frame.render_widget(Paragraph::new(lines), sys_inner);
}

fn draw_monitor_tabs(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    let tabs = [
        (0usize, format!(" ◫ Processes ({}) ", app.telemetry.processes.len())),
        (1usize, format!(" ◉ Open Ports ({}) ", app.telemetry.ports.len())),
    ];
    let mut x = area.x + 1;
    let right_edge = area.x.saturating_add(area.width);
    for (idx, label) in tabs {
        if x >= right_edge {
            break;
        }
        let w = (label.chars().count() as u16).min(right_edge.saturating_sub(x));
        if w == 0 {
            break;
        }
        let rect = Rect::new(x, area.y, w, 1);
        app.hits.monitor_tabs.push((rect, idx));
        let active = app.monitor_tab == idx;
        let style = if active {
            Style::default()
                .bg(pal.pill_bg)
                .fg(pal.pill_fg)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(pal.win_bg).fg(pal.fg_dim)
        };
        frame.render_widget(Paragraph::new(Span::styled(label, style)), rect);
        x += w + 1;
    }

    // Right-aligned live filter badge
    let search_w = 24u16;
    if area.width > x - area.x + search_w + 2 {
        let sr = Rect::new(area.x + area.width - search_w - 1, area.y, search_w, 1);
        let clean_q = crate::notifications::sanitize_ipc_text(&app.monitor_query);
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
        let text = if app.monitor_query.is_empty() && !app.monitor_search_active {
            " / Filter processes...".to_string()
        } else if app.monitor_search_active {
            format!(" / {q_shown}▏")
        } else {
            format!(" / {q_shown}")
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                text,
                Style::default()
                    .bg(pal.win_alt)
                    .fg(if app.monitor_search_active { pal.fg } else { pal.fg_muted }),
            )),
            sr,
        );
    }
}

fn draw_processes_table(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    let q = app.monitor_query.trim().to_ascii_lowercase();
    let filtered: Vec<_> = app
        .telemetry
        .processes
        .iter()
        .filter(|p| {
            q.is_empty()
                || p.name.to_ascii_lowercase().contains(&q)
                || p.pid.to_string().contains(&q)
        })
        .cloned()
        .collect();

    if area.height < 2 {
        return;
    }

    // Column header
    let hdr = Line::from(vec![
        Span::styled(
            format!("   {:<8} {:<24} {:<7} {:<8} {:>9}", "PID", "PROCESS", "STATE", "THREADS", "MEMORY"),
            Style::default().fg(pal.fg_muted).add_modifier(Modifier::BOLD),
        ),
    ]);
    frame.render_widget(Paragraph::new(hdr), Rect::new(area.x, area.y, area.width, 1));

    let max_rows = (area.height - 1) as usize;
    let selected = app.proc_selected.min(filtered.len().saturating_sub(1));
    let start = if selected >= max_rows && max_rows > 0 {
        selected + 1 - max_rows
    } else {
        0
    };

    for (offset, (idx, proc_item)) in filtered.iter().enumerate().skip(start).take(max_rows).enumerate() {
        let y = area.y + 1 + offset as u16;
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.monitor_rows.push((row_rect, idx));

        let is_sel = idx == selected;
        let bg = if is_sel { pal.tb_active_bg } else { pal.win_bg };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let state_color = match proc_item.state {
            'R' => theme::GREEN,
            'Z' => theme::RED,
            _ => pal.fg_muted,
        };
        let name: String = proc_item.name.chars().take(23).collect();
        let line = Line::from(vec![
            Span::styled(if is_sel { "▌ " } else { "  " }, Style::default().fg(pal.accent).bg(bg)),
            Span::styled(format!("{:<8} ", proc_item.pid), Style::default().fg(pal.fg_muted).bg(bg)),
            Span::styled(
                format!("{name:<24} "),
                Style::default()
                    .fg(if is_sel { pal.fg } else { pal.fg_dim })
                    .bg(bg)
                    .add_modifier(if is_sel { Modifier::BOLD } else { Modifier::empty() }),
            ),
            Span::styled(format!("● {:<5} ", proc_item.state), Style::default().fg(state_color).bg(bg)),
            Span::styled(format!("{:<8} ", proc_item.threads), Style::default().fg(pal.fg_muted).bg(bg)),
            Span::styled(format!("{:>6.1} MB", proc_item.mem_mb), Style::default().fg(pal.fg).bg(bg)),
        ]);
        frame.render_widget(Paragraph::new(line), row_rect);

        // Right-aligned Kill button
        let kill_lbl = " ✕ Kill ";
        let kw = kill_lbl.chars().count() as u16;
        if area.width > 64 {
            let kr = Rect::new(area.x + area.width - kw - 1, y, kw, 1);
            app.hits.monitor_kill_btns.push((kr, proc_item.pid));
            frame.render_widget(
                Paragraph::new(Span::styled(
                    kill_lbl,
                    Style::default().bg(pal.keycap_bg).fg(theme::RED),
                )),
                kr,
            );
        }
    }
}

fn draw_ports_table(frame: &mut Frame, app: &mut App, area: Rect) {
    let pal = theme::palette();
    if area.height < 2 {
        return;
    }

    let hdr = Line::from(Span::styled(
        format!("   {:<8} {:<8} {:<20} {:<20} {:<8}", "PROTO", "PORT", "ADDRESS", "PROCESS", "PID"),
        Style::default().fg(pal.fg_muted).add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(Paragraph::new(hdr), Rect::new(area.x, area.y, area.width, 1));

    if app.telemetry.ports.is_empty() {
        frame.render_widget(
            Paragraph::new(Span::styled(
                "   No listening TCP/UDP ports detected.",
                Style::default().fg(pal.fg_muted),
            )),
            Rect::new(area.x, area.y + 1, area.width, 1),
        );
        return;
    }

    let max_rows = (area.height - 1) as usize;
    let selected = app.port_selected.min(app.telemetry.ports.len().saturating_sub(1));

    let start = if selected >= max_rows && max_rows > 0 { selected + 1 - max_rows } else { 0 };
    for (offset, (idx, entry)) in app.telemetry.ports.iter().enumerate().skip(start).take(max_rows).enumerate() {
        let y = area.y + 1 + offset as u16;
        let row_rect = Rect::new(area.x, y, area.width, 1);
        app.hits.monitor_rows.push((row_rect, idx));

        let is_sel = idx == selected;
        let bg = if is_sel { pal.tb_active_bg } else { pal.win_bg };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);

        let pid_str = entry
            .pid
            .map(|p| p.to_string())
            .unwrap_or_else(|| "—".to_string());
        let addr: String = entry.bind_addr.chars().take(19).collect();
        let proc_name: String = entry.process.chars().take(19).collect();

        let line = Line::from(vec![
            Span::styled(if is_sel { "▌ " } else { "  " }, Style::default().fg(pal.accent).bg(bg)),
            Span::styled(format!("{:<8} ", entry.proto), Style::default().fg(pal.fg_muted).bg(bg)),
            Span::styled(
                format!(":{:<7} ", entry.port),
                Style::default().fg(theme::GREEN).bg(bg).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{addr:<20} "), Style::default().fg(pal.fg_dim).bg(bg)),
            Span::styled(format!("{proc_name:<20} "), Style::default().fg(pal.fg).bg(bg)),
            Span::styled(format!("{pid_str:<8}"), Style::default().fg(pal.fg_muted).bg(bg)),
        ]);
        frame.render_widget(Paragraph::new(line), row_rect);

        if let Some(pid) = entry.pid {
            let kill_lbl = " ✕ Kill ";
            let kw = kill_lbl.chars().count() as u16;
            if area.width > 68 {
                let kr = Rect::new(area.x + area.width - kw - 1, y, kw, 1);
                app.hits.monitor_kill_btns.push((kr, pid));
                frame.render_widget(
                    Paragraph::new(Span::styled(
                        kill_lbl,
                        Style::default().bg(pal.keycap_bg).fg(theme::RED),
                    )),
                    kr,
                );
            }
        }
    }
}

fn draw_monitor_footer(frame: &mut Frame, app: &App, area: Rect) {
    let pal = theme::palette();
    frame.render_widget(Block::default().style(Style::default().bg(pal.topbar_bg)), area);
    let hints = [
        ("1/2", "Processes / Ports"),
        ("/", "Filter"),
        ("j/k", "Select"),
        ("x", "Kill PID"),
    ];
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
    if let Some(ref host) = Some(&app.telemetry.hostname) {
        let right = format!("{} · Linux {} ", host, app.telemetry.kernel);
        let used: usize = spans.iter().map(|s| s.content.chars().count()).sum();
        if (area.width as usize) > used + right.chars().count() {
            let pad = (area.width as usize) - used - right.chars().count();
            spans.push(Span::styled(" ".repeat(pad), Style::default().bg(pal.topbar_bg)));
            spans.push(Span::styled(
                right,
                Style::default().bg(pal.topbar_bg).fg(pal.fg_muted),
            ));
        }
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn shrink_card(r: Rect) -> Rect {
    Rect::new(
        r.x + 1,
        r.y,
        r.width.saturating_sub(2),
        r.height,
    )
}

fn draw_hairline(frame: &mut Frame, area: Rect, color: Color) {
    frame.render_widget(
        Paragraph::new(Span::styled(
            "─".repeat(area.width as usize),
            Style::default().fg(color),
        )),
        area,
    );
}
