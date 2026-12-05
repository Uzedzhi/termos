use crate::app::App;
use crate::theme;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;

/// Draw clickable monochrome desktop notification toasts in the upper-right corner.
pub fn draw_toasts(frame: &mut Frame, app: &mut App, area: Rect) {
    let toasts = app.toasts.clone();
    if toasts.is_empty() || area.width < 20 {
        return;
    }

    let toast_w = 38u16.min(area.width.saturating_sub(4));
    let tx = area.x + area.width.saturating_sub(toast_w + 2);

    for (idx, t) in toasts.into_iter().take(3).enumerate() {
        let ty = area.y + 2 + (idx as u16) * 5;
        if ty + 4 >= area.y + area.height.saturating_sub(4) {
            break;
        }
        let rect = Rect::new(tx, ty, toast_w, 4);
        app.hits.toasts.push((rect, t.id));

        let sh = Rect::new(rect.x + 1, rect.y + 4, rect.width, 1);
        frame.render_widget(Clear, sh);
        frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), sh);

        frame.render_widget(Clear, rect);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(theme::palette().border_active))
            .style(Style::default().bg(theme::palette().win_bg));
        let inner = block.inner(rect);
        frame.render_widget(block, rect);

        let lines = vec![
            Line::from(vec![
                Span::styled(" ● ", Style::default().fg(theme::GREEN)),
                Span::styled(
                    t.title.chars().take((inner.width as usize).saturating_sub(4)).collect::<String>(),
                    Style::default().fg(theme::palette().fg).add_modifier(Modifier::BOLD),
                ),
            ]),
            Line::from(Span::styled(
                format!(
                    "   {}",
                    t.body
                        .chars()
                        .take((inner.width as usize).saturating_sub(4))
                        .collect::<String>()
                ),
                Style::default().fg(theme::palette().fg_dim),
            )),
        ];
        frame.render_widget(Paragraph::new(lines), inner);
    }
}

/// Draw floating OS Clipboard History modal (`Alt+V`).
pub fn draw_clipboard_modal(frame: &mut Frame, app: &mut App, area: Rect) {
    let w = 62u16.min(area.width.saturating_sub(4));
    let h = 14u16.min(area.height.saturating_sub(4));
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let modal = Rect::new(x, y, w, h);
    app.hits.clipboard_modal = Some(modal);

    let r_sh = Rect::new(modal.x + modal.width, modal.y + 1, 1, modal.height);
    let b_sh = Rect::new(modal.x + 1, modal.y + modal.height, modal.width, 1);
    frame.render_widget(Clear, r_sh);
    frame.render_widget(Clear, b_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), r_sh);
    frame.render_widget(Block::default().style(Style::default().bg(theme::WIN_SHADOW)), b_sh);

    frame.render_widget(Clear, modal);
    let block = Block::default()
        .title(" Clipboard History (Alt+V) ")
        .title_style(Style::default().fg(theme::palette().fg).add_modifier(Modifier::BOLD))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::palette().border_active))
        .style(Style::default().bg(theme::palette().win_bg));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let items = app.clipboard_history.clone();
    if !items.is_empty() {
        app.clipboard_selected = app.clipboard_selected.min(items.len() - 1);
    } else {
        app.clipboard_selected = 0;
    }
    let max_items = inner.height.saturating_sub(2) as usize;
    let start = if max_items > 0 && app.clipboard_selected >= max_items {
        app.clipboard_selected + 1 - max_items
    } else {
        0
    };
    for (vis_row, (idx, item)) in items
        .into_iter()
        .enumerate()
        .skip(start)
        .take(max_items)
        .enumerate()
    {
        let row_rect = Rect::new(inner.x + 1, inner.y + vis_row as u16, inner.width.saturating_sub(2), 1);
        app.hits.clipboard_rows.push((row_rect, idx));

        let selected = idx == app.clipboard_selected;
        let bg = if selected { theme::palette().tb_active_bg } else { theme::palette().win_bg };
        let fg = if selected { theme::palette().fg } else { theme::palette().fg_dim };
        frame.render_widget(Block::default().style(Style::default().bg(bg)), row_rect);
        let max_len = row_rect.width.saturating_sub(5) as usize;
        let preview: String = item.chars().take(max_len).collect();

        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(
                    format!(" {:>2} ", idx + 1),
                    Style::default().fg(theme::palette().fg_muted).bg(bg),
                ),
                Span::styled(
                    preview,
                    Style::default()
                        .fg(fg)
                        .bg(bg)
                        .add_modifier(if selected { Modifier::BOLD } else { Modifier::empty() }),
                ),
            ])),
            row_rect,
        );
    }

    let foot_y = inner.y + inner.height.saturating_sub(1);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(" Click / Enter", Style::default().fg(theme::palette().fg)),
            Span::styled(" paste into focused window   ", Style::default().fg(theme::palette().fg_muted)),
            Span::styled("Esc", Style::default().fg(theme::palette().fg)),
            Span::styled(" close", Style::default().fg(theme::palette().fg_muted)),
        ])),
        Rect::new(inner.x, foot_y, inner.width, 1),
    );
}
