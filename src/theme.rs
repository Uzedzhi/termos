use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::Frame;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const TOPBAR_BG: Color = Color::Rgb(12, 13, 16);
pub const DOCK_BG: Color = Color::Rgb(20, 22, 27);
pub const DOCK_BORDER: Color = Color::Rgb(46, 50, 60);

pub const WIN_BG: Color = Color::Rgb(17, 19, 24);
pub const WIN_ALT: Color = Color::Rgb(24, 27, 34);
pub const WIN_SHADOW: Color = Color::Rgb(6, 7, 9);
pub const TB_ACTIVE_BG: Color = Color::Rgb(28, 31, 39);
pub const TB_INACTIVE_BG: Color = Color::Rgb(19, 21, 27);
pub const BORDER_ACTIVE: Color = Color::Rgb(96, 104, 118);
pub const BORDER_DIM: Color = Color::Rgb(42, 46, 56);

pub const FG: Color = Color::Rgb(236, 239, 244);
pub const FG_DIM: Color = Color::Rgb(152, 158, 170);
pub const FG_MUTED: Color = Color::Rgb(96, 102, 114);

pub const PILL_ACTIVE_BG: Color = Color::Rgb(236, 239, 244);
pub const PILL_ACTIVE_FG: Color = Color::Rgb(12, 13, 16);
pub const GREEN: Color = Color::Rgb(104, 184, 138);
pub const AMBER: Color = Color::Rgb(218, 176, 104);
pub const RED: Color = Color::Rgb(214, 112, 118);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreset {
    Graphite = 0,
    Nord = 1,
    Gruvbox = 2,
    Ink = 3,
}

impl ThemePreset {
    pub const ALL: [ThemePreset; 4] = [
        ThemePreset::Graphite,
        ThemePreset::Nord,
        ThemePreset::Gruvbox,
        ThemePreset::Ink,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemePreset::Graphite => "Graphite",
            ThemePreset::Nord => "Nord",
            ThemePreset::Gruvbox => "Gruvbox",
            ThemePreset::Ink => "Ink",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            ThemePreset::Graphite => "monochrome-graphite",
            ThemePreset::Nord => "nord",
            ThemePreset::Gruvbox => "gruvbox",
            ThemePreset::Ink => "ink",
        }
    }

    pub fn from_slug(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "nord" => ThemePreset::Nord,
            "gruvbox" => ThemePreset::Gruvbox,
            "ink" => ThemePreset::Ink,
            _ => ThemePreset::Graphite,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub topbar_bg: Color,
    pub dock_bg: Color,
    pub dock_border: Color,
    pub win_bg: Color,
    pub win_alt: Color,
    pub tb_active_bg: Color,
    pub tb_inactive_bg: Color,
    pub border_active: Color,
    pub border_dim: Color,
    pub fg: Color,
    pub fg_dim: Color,
    pub fg_muted: Color,
    pub pill_bg: Color,
    pub pill_fg: Color,
    pub accent: Color,
    pub keycap_bg: Color,
}

static ACTIVE_PRESET: AtomicUsize = AtomicUsize::new(0);

pub fn set_preset(preset: ThemePreset) {
    ACTIVE_PRESET.store(preset as usize, Ordering::Relaxed);
}

pub fn current_preset() -> ThemePreset {
    match ACTIVE_PRESET.load(Ordering::Relaxed) {
        1 => ThemePreset::Nord,
        2 => ThemePreset::Gruvbox,
        3 => ThemePreset::Ink,
        _ => ThemePreset::Graphite,
    }
}

pub fn palette_for(preset: ThemePreset) -> Palette {
    match preset {
        ThemePreset::Graphite => Palette {
            topbar_bg: TOPBAR_BG,
            dock_bg: DOCK_BG,
            dock_border: DOCK_BORDER,
            win_bg: WIN_BG,
            win_alt: WIN_ALT,
            tb_active_bg: TB_ACTIVE_BG,
            tb_inactive_bg: TB_INACTIVE_BG,
            border_active: BORDER_ACTIVE,
            border_dim: BORDER_DIM,
            fg: FG,
            fg_dim: FG_DIM,
            fg_muted: FG_MUTED,
            pill_bg: PILL_ACTIVE_BG,
            pill_fg: PILL_ACTIVE_FG,
            accent: Color::Rgb(236, 239, 244),
            keycap_bg: Color::Rgb(30, 34, 42),
        },
        ThemePreset::Nord => Palette {
            topbar_bg: Color::Rgb(22, 26, 34),
            dock_bg: Color::Rgb(28, 33, 43),
            dock_border: Color::Rgb(59, 68, 86),
            win_bg: Color::Rgb(26, 31, 41),
            win_alt: Color::Rgb(34, 40, 52),
            tb_active_bg: Color::Rgb(42, 49, 64),
            tb_inactive_bg: Color::Rgb(30, 36, 48),
            border_active: Color::Rgb(136, 192, 208),
            border_dim: Color::Rgb(54, 63, 80),
            fg: Color::Rgb(236, 239, 244),
            fg_dim: Color::Rgb(166, 178, 196),
            fg_muted: Color::Rgb(106, 119, 138),
            pill_bg: Color::Rgb(136, 192, 208),
            pill_fg: Color::Rgb(22, 26, 34),
            accent: Color::Rgb(136, 192, 208),
            keycap_bg: Color::Rgb(42, 49, 64),
        },
        ThemePreset::Gruvbox => Palette {
            topbar_bg: Color::Rgb(24, 22, 21),
            dock_bg: Color::Rgb(34, 31, 29),
            dock_border: Color::Rgb(68, 62, 57),
            win_bg: Color::Rgb(30, 28, 26),
            win_alt: Color::Rgb(40, 37, 34),
            tb_active_bg: Color::Rgb(48, 44, 40),
            tb_inactive_bg: Color::Rgb(34, 31, 29),
            border_active: Color::Rgb(215, 153, 33),
            border_dim: Color::Rgb(64, 58, 53),
            fg: Color::Rgb(235, 219, 178),
            fg_dim: Color::Rgb(189, 174, 147),
            fg_muted: Color::Rgb(124, 111, 100),
            pill_bg: Color::Rgb(235, 219, 178),
            pill_fg: Color::Rgb(24, 22, 21),
            accent: Color::Rgb(215, 153, 33),
            keycap_bg: Color::Rgb(50, 46, 42),
        },
        ThemePreset::Ink => Palette {
            topbar_bg: Color::Rgb(11, 14, 20),
            dock_bg: Color::Rgb(18, 22, 32),
            dock_border: Color::Rgb(46, 56, 76),
            win_bg: Color::Rgb(15, 19, 28),
            win_alt: Color::Rgb(22, 27, 39),
            tb_active_bg: Color::Rgb(28, 35, 50),
            tb_inactive_bg: Color::Rgb(18, 23, 34),
            border_active: Color::Rgb(124, 152, 198),
            border_dim: Color::Rgb(42, 50, 68),
            fg: Color::Rgb(226, 232, 240),
            fg_dim: Color::Rgb(148, 163, 184),
            fg_muted: Color::Rgb(92, 106, 128),
            pill_bg: Color::Rgb(226, 232, 240),
            pill_fg: Color::Rgb(11, 14, 20),
            accent: Color::Rgb(124, 152, 198),
            keycap_bg: Color::Rgb(28, 35, 50),
        },
    }
}

pub fn palette() -> Palette {
    palette_for(current_preset())
}

pub struct WindowFrameHits {
    pub frame: Rect,
    pub inner: Rect,
    pub titlebar_drag: Rect,
    pub min_btn: Rect,
    pub max_btn: Rect,
    pub close_btn: Rect,
    pub resize_handle: Rect,
}

/// Draw a floating OS window with draggable titlebar, [─] [□] [×] buttons, and bottom-right resize grip.
pub fn draw_os_window(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    focused: bool,
    maximized: bool,
) -> WindowFrameHits {
    let pal = palette();
    if area.width < 14 || area.height < 6 {
        return WindowFrameHits {
            frame: area,
            inner: area,
            titlebar_drag: Rect::default(),
            min_btn: Rect::default(),
            max_btn: Rect::default(),
            close_btn: Rect::default(),
            resize_handle: Rect::default(),
        };
    }

    let win = if maximized {
        area
    } else {
        let w = Rect::new(area.x, area.y, area.width - 1, area.height - 1);
        let bounds = frame.area();
        let r_sh = Rect::new(w.x + w.width, w.y + 1, 1, w.height).intersection(bounds);
        let b_sh = Rect::new(w.x + 1, w.y + w.height, w.width, 1).intersection(bounds);
        frame.render_widget(Clear, r_sh);
        frame.render_widget(Clear, b_sh);
        frame.render_widget(Block::default().style(Style::default().bg(WIN_SHADOW)), r_sh);
        frame.render_widget(Block::default().style(Style::default().bg(WIN_SHADOW)), b_sh);
        w
    };

    frame.render_widget(Clear, win);
    frame.render_widget(
        Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(if focused {
                pal.border_active
            } else {
                pal.border_dim
            }))
            .style(Style::default().bg(pal.win_bg).fg(pal.fg)),
        win,
    );

    let tb = Rect::new(win.x + 1, win.y + 1, win.width.saturating_sub(2), 1);
    let tb_bg = if focused {
        pal.tb_active_bg
    } else {
        pal.tb_inactive_bg
    };
    frame.render_widget(Block::default().style(Style::default().bg(tb_bg)), tb);

    let title_line = Line::from(vec![
        Span::styled(
            " ● ",
            Style::default()
                .fg(if focused { pal.accent } else { pal.fg_muted })
                .bg(tb_bg),
        ),
        Span::styled(
            title,
            Style::default()
                .fg(if focused { pal.fg } else { pal.fg_dim })
                .bg(tb_bg)
                .add_modifier(if focused {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
    ]);
    let controls_w = 11u16;
    let cx = tb.x + tb.width.saturating_sub(controls_w);
    let min_btn = Rect::new(cx, tb.y, 3, 1);
    let max_btn = Rect::new(cx + 4, tb.y, 3, 1);
    let close_btn = Rect::new(cx + 8, tb.y, 3, 1);
    let titlebar_drag = Rect::new(tb.x, tb.y, tb.width.saturating_sub(controls_w), 1);

    frame.render_widget(Paragraph::new(title_line), titlebar_drag);

    let ctrl_fg = if focused { pal.fg_dim } else { pal.fg_muted };
    let close_fg = if focused { RED } else { pal.fg_muted };
    frame.render_widget(
        Paragraph::new(Span::styled(" ─ ", Style::default().fg(ctrl_fg).bg(tb_bg))),
        min_btn,
    );
    frame.render_widget(
        Paragraph::new(Span::styled(" □ ", Style::default().fg(ctrl_fg).bg(tb_bg))),
        max_btn,
    );
    frame.render_widget(
        Paragraph::new(Span::styled(" × ", Style::default().fg(close_fg).bg(tb_bg))),
        close_btn,
    );

    let resize_handle = if maximized {
        Rect::default()
    } else {
        let rh = Rect::new(
            win.x + win.width.saturating_sub(2),
            win.y + win.height.saturating_sub(1),
            2,
            1,
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                "⌟",
                Style::default()
                    .fg(if focused {
                        pal.border_active
                    } else {
                        pal.fg_muted
                    })
                    .bg(pal.win_bg),
            )),
            Rect::new(win.x + win.width - 1, win.y + win.height - 1, 1, 1),
        );
        rh
    };

    let inner = Rect::new(
        win.x + 1,
        win.y + 2,
        win.width.saturating_sub(2),
        win.height.saturating_sub(3),
    );

    WindowFrameHits {
        frame: win,
        inner,
        titlebar_drag,
        min_btn,
        max_btn,
        close_btn,
        resize_handle,
    }
}
