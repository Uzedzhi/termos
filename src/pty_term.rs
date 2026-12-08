use anyhow::Result;
use crossterm::event::{MouseButton, MouseEventKind};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::Frame;
use std::io::{Read, Write};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};
use std::thread;

pub struct PtyTerminal {
    master: Box<dyn MasterPty + Send>,
    child: Option<Box<dyn Child + Send + Sync>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    parser: Arc<Mutex<vt100::Parser>>,
    cols: u16,
    rows: u16,
    reaped: bool,
    last_exit_success: Option<bool>,
    dirty: Arc<AtomicBool>,
}

#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn getpgid(pid: i32) -> i32;
    fn getpgrp() -> i32;
}

impl Drop for PtyTerminal {
    fn drop(&mut self) {
        if !self.reaped {
            if let Some(mut child) = self.child.take() {
                #[cfg(unix)]
                if let Some(pid) = child.process_id()
                    && pid > 1 && pid <= i32::MAX as u32 {
                        let ipid = pid as i32;
                        unsafe {
                            let pgid = getpgid(ipid);
                            if pgid == ipid && pgid != getpgrp() {
                                kill(-pgid, 1);
                                kill(-pgid, 9);
                            }
                        }
                    }
                let _ = child.kill();
                let mut exited = false;
                for _ in 0..8 {
                    if matches!(child.try_wait(), Ok(Some(_)) | Err(_)) {
                        exited = true;
                        break;
                    }
                    thread::sleep(std::time::Duration::from_millis(5));
                }
                if !exited {
                    thread::spawn(move || {
                        let _ = child.wait();
                    });
                }
            }
            self.reaped = true;
        }
    }
}

impl PtyTerminal {
    pub fn spawn(
        program: &str,
        args: &[&str],
        extra_env: &[(&str, &str)],
        cols: u16,
        rows: u16,
        initial_cmd: Option<&str>,
    ) -> Result<Self> {
        let cols = cols.clamp(10, 500);
        let rows = rows.clamp(4, 200);
        let pty_system = native_pty_system();
        let pair = pty_system.openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })?;

        let mut cmd = CommandBuilder::new(program);
        if let Ok(cwd) = std::env::current_dir() {
            cmd.cwd(cwd);
        }
        for arg in args {
            cmd.arg(arg);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        if let Ok(home) = std::env::var("HOME")
            && std::path::Path::new(&home).is_absolute()
                && !home.contains(':')
                && !home.contains('\0')
            {
                let hx_rt = format!("{home}/.local/share/helix/runtime");
                if std::path::Path::new(&hx_rt).is_dir() {
                    cmd.env("HELIX_RUNTIME", hx_rt);
                }
                let path = std::env::var("PATH").unwrap_or_default();
                let extra = format!(
                    "{home}/.local/bin:{home}/.cargo/bin:{home}/.bun/bin:{home}/go/bin:{home}/.opencode/bin:{home}/.npm-global/bin"
                );
                let new_path = if path.is_empty() {
                    format!("{extra}:/usr/bin:/bin")
                } else {
                    format!("{extra}:{path}")
                };
                cmd.env("PATH", new_path);
            }
        let mut child = pair.slave.spawn_command(cmd)?;

        let mut reader = match pair.master.try_clone_reader() {
            Ok(r) => r,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        let writer = match pair.master.take_writer() {
            Ok(w) => Arc::new(Mutex::new(w)),
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(e);
            }
        };
        let parser = Arc::new(Mutex::new(vt100::Parser::new(rows, cols, 200)));
        let dirty = Arc::new(AtomicBool::new(true));
        let dirty_bg = Arc::clone(&dirty);

        let parser_bg = Arc::clone(&parser);
        let writer_bg = Arc::downgrade(&writer);

        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            let mut last_reply = std::time::Instant::now()
                .checked_sub(std::time::Duration::from_secs(1))
                .unwrap_or_else(std::time::Instant::now);
            loop {
                match reader.read(&mut buf) {
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Ok(0) | Err(_) => break,
                    Ok(n) => {
                        let chunk = &buf[..n];
                        let want_da1 = chunk.windows(3).any(|w| w == b"\x1b[c")
                            || chunk.windows(4).any(|w| w == b"\x1b[0c");
                        let dsr_reply = if let Ok(mut p) = parser_bg.lock() {
                            p.process(chunk);
                            dirty_bg.store(true, Ordering::Release);
                            if chunk.windows(4).any(|w| w == b"\x1b[6n") {
                                let (r, c) = p.screen().cursor_position();
                                Some(format!("\x1b[{};{}R", r.saturating_add(1), c.saturating_add(1)))
                            } else {
                                None
                            }
                        } else {
                            None
                        };
                        if (want_da1 || dsr_reply.is_some())
                            && last_reply.elapsed() >= std::time::Duration::from_millis(250)
                            && let Some(w_arc) = writer_bg.upgrade()
                                && let Ok(mut w) = w_arc.try_lock() {
                                    last_reply = std::time::Instant::now();
                                    if want_da1 {
                                        let _ = w.write_all(b"\x1b[?62;c");
                                    }
                                    if let Some(reply) = dsr_reply {
                                        let _ = w.write_all(reply.as_bytes());
                                    }
                                    let _ = w.flush();
                                }
                    }
                }
            }
        });

        if let Some(init) = initial_cmd
            && let Ok(mut w) = writer.lock() {
                let _ = w.write_all(init.as_bytes());
                let _ = w.write_all(b"\r");
                let _ = w.flush();
            }

        Ok(Self {
            master: pair.master,
            child: Some(child),
            writer,
            parser,
            cols,
            rows,
            reaped: false,
            last_exit_success: None,
            dirty,
        })
    }

    pub fn take_dirty(&self) -> bool {
        self.dirty.swap(false, Ordering::AcqRel)
    }

    pub fn resize(&mut self, cols: u16, rows: u16) {
        let c = cols.clamp(10, 500);
        let r = rows.clamp(4, 200);
        if c == self.cols && r == self.rows {
            return;
        }
        self.cols = c;
        self.rows = r;
        let _ = self.master.resize(PtySize {
            rows: r,
            cols: c,
            pixel_width: 0,
            pixel_height: 0,
        });
        if let Ok(mut p) = self.parser.lock() {
            p.set_size(r, c);
        }
    }

    pub fn application_cursor(&self) -> bool {
        self.parser
            .lock()
            .map(|p| p.screen().application_cursor())
            .unwrap_or(false)
    }

    pub fn has_exited(&mut self) -> bool {
        if self.reaped {
            return true;
        }
        if let Some(ref mut child) = self.child {
            if let Ok(Some(status)) = child.try_wait() {
                self.reaped = true;
                self.last_exit_success = Some(status.success());
                return true;
            }
            false
        } else {
            self.reaped = true;
            true
        }
    }

    pub fn exit_success(&mut self) -> Option<bool> {
        let _ = self.has_exited();
        self.last_exit_success
    }

    pub fn paste_text(&mut self, text: &str) {
        let safe = sanitize_paste_payload(text);
        let bracketed = self
            .parser
            .lock()
            .map(|p| p.screen().bracketed_paste())
            .unwrap_or(false);
        if bracketed {
            let wrapped = format!("\x1b[200~{safe}\x1b[201~");
            self.write_bytes(wrapped.as_bytes());
        } else {
            self.write_bytes(safe.as_bytes());
        }
    }

    pub fn write_bytes(&mut self, bytes: &[u8]) {
        if let Ok(mut w) = self.writer.lock() {
            let _ = w.write_all(bytes);
            let _ = w.flush();
        }
    }

    /// Forward translated mouse events respecting the embedded app's protocol mode and encoding.
    pub fn send_mouse(&mut self, kind: MouseEventKind, local_col: u16, local_row: u16) {
        let (mode, enc) = self
            .parser
            .lock()
            .map(|p| {
                let s = p.screen();
                (s.mouse_protocol_mode(), s.mouse_protocol_encoding())
            })
            .unwrap_or((
                vt100::MouseProtocolMode::None,
                vt100::MouseProtocolEncoding::Default,
            ));
        if mode == vt100::MouseProtocolMode::None {
            return;
        }
        if matches!(kind, MouseEventKind::Up(_)) && mode == vt100::MouseProtocolMode::Press {
            return;
        }
        if matches!(kind, MouseEventKind::Drag(_))
            && !matches!(
                mode,
                vt100::MouseProtocolMode::ButtonMotion | vt100::MouseProtocolMode::AnyMotion
            )
        {
            return;
        }
        let x = local_col.saturating_add(1).min(self.cols);
        let y = local_row.saturating_add(1).min(self.rows);
        let (cb, is_release): (u8, bool) = match kind {
            MouseEventKind::Down(MouseButton::Left) => (0, false),
            MouseEventKind::Up(MouseButton::Left) => (0, true),
            MouseEventKind::Down(MouseButton::Right) => (2, false),
            MouseEventKind::Up(MouseButton::Right) => (2, true),
            MouseEventKind::Drag(MouseButton::Left) => (32, false),
            MouseEventKind::ScrollUp => (64, false),
            MouseEventKind::ScrollDown => (65, false),
            _ => return,
        };
        match enc {
            vt100::MouseProtocolEncoding::Sgr => {
                let term_ch = if is_release { 'm' } else { 'M' };
                let seq = format!("\x1b[<{cb};{x};{y}{term_ch}");
                self.write_bytes(seq.as_bytes());
            }
            vt100::MouseProtocolEncoding::Default if x <= 223 && y <= 223 => {
                let b = if is_release { 3u8 } else { cb };
                let bytes = [
                    0x1b,
                    b'[',
                    b'M',
                    b.saturating_add(32),
                    (x as u8).saturating_add(32),
                    (y as u8).saturating_add(32),
                ];
                self.write_bytes(&bytes);
            }
            _ => {}
        }
    }

    /// Render the vt100 screen with refined truecolor/ANSI styles directly into a ratatui Frame.
    pub fn render(&mut self, frame: &mut Frame, area: Rect, default_fg: Color, default_bg: Color, focused: bool) {
        self.resize(area.width, area.height);
        let Ok(p) = self.parser.lock() else {
            return;
        };
        let screen = p.screen();
        let buf = frame.buffer_mut();

        for row in 0..area.height {
            for col in 0..area.width {
                let Some(cell) = screen.cell(row, col) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    if let Some(dst) = buf.cell_mut((area.x + col, area.y + row)) {
                        dst.set_skip(true);
                    }
                    continue;
                }
                let mut fg = map_vt_color(cell.fgcolor(), default_fg);
                let mut bg = map_vt_color(cell.bgcolor(), default_bg);
                if cell.inverse() {
                    std::mem::swap(&mut fg, &mut bg);
                }

                let mut style = Style::default().fg(fg).bg(bg);
                if cell.bold() {
                    style = style.add_modifier(Modifier::BOLD);
                }
                if cell.italic() {
                    style = style.add_modifier(Modifier::ITALIC);
                }
                if cell.underline() {
                    style = style.add_modifier(Modifier::UNDERLINED);
                }

                let contents = cell.contents();
                let symbol = if contents.is_empty() || (cell.is_wide() && col + 1 >= area.width) {
                    " "
                } else {
                    &contents
                };
                if let Some(dst) = buf.cell_mut((area.x + col, area.y + row)) {
                    dst.set_symbol(symbol).set_style(style);
                }
            }
        }
        if focused && !screen.hide_cursor() && area.width > 0 && area.height > 0 {
            let (cr, cc) = screen.cursor_position();
            let cx = area.x + cc.min(area.width - 1);
            let cy = area.y + cr.min(area.height - 1);
            frame.set_cursor_position((cx, cy));
        }
    }
}

fn map_vt_color(c: vt100::Color, fallback: Color) -> Color {
    match c {
        vt100::Color::Default => fallback,
        vt100::Color::Idx(0) => Color::Rgb(20, 22, 27),
        vt100::Color::Idx(1) => Color::Rgb(214, 112, 118),
        vt100::Color::Idx(2) => Color::Rgb(112, 186, 144),
        vt100::Color::Idx(3) => Color::Rgb(216, 180, 112),
        vt100::Color::Idx(4) => Color::Rgb(124, 152, 198),
        vt100::Color::Idx(5) => Color::Rgb(168, 148, 198),
        vt100::Color::Idx(6) => Color::Rgb(126, 178, 188),
        vt100::Color::Idx(7) => Color::Rgb(216, 220, 228),
        vt100::Color::Idx(8) => Color::Rgb(96, 102, 114),
        vt100::Color::Idx(9) => Color::Rgb(228, 132, 138),
        vt100::Color::Idx(10) => Color::Rgb(136, 206, 164),
        vt100::Color::Idx(11) => Color::Rgb(232, 198, 134),
        vt100::Color::Idx(12) => Color::Rgb(148, 176, 220),
        vt100::Color::Idx(13) => Color::Rgb(188, 168, 218),
        vt100::Color::Idx(14) => Color::Rgb(148, 198, 208),
        vt100::Color::Idx(15) => Color::Rgb(242, 245, 250),
        vt100::Color::Idx(i) => Color::Indexed(i),
        vt100::Color::Rgb(r, g, b) => Color::Rgb(r, g, b),
    }
}

pub fn sanitize_paste_payload(text: &str) -> String {
    text.chars()
        .filter(|&c| {
            if c == '\x1b' || c == '\u{009b}' {
                return false;
            }
            if c.is_control() && !matches!(c, '\t' | '\n' | '\r') {
                return false;
            }
            true
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_paste_blocks_nested_bracketed_paste_and_c1() {
        let nested = "hello\x1b[20\x1b[201~1~world\u{009b}201~!\n\t";
        let clean = sanitize_paste_payload(nested);
        assert!(!clean.contains('\x1b'));
        assert!(!clean.contains('\u{009b}'));
        assert!(clean.contains("hello"));
        assert!(clean.ends_with("\n\t"));
    }
}
