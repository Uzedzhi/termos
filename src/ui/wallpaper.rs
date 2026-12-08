use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::Frame;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static ANIMATION_FRAME: AtomicU64 = AtomicU64::new(0);

/// Advances the 20 FPS wallpaper animation clock by one frame.
pub fn advance_animation_frame() -> u64 {
    ANIMATION_FRAME.fetch_add(1, Ordering::Relaxed) + 1
}

/// Returns the current 20 FPS wallpaper animation frame counter.
pub fn animation_frame() -> u64 {
    ANIMATION_FRAME.load(Ordering::Relaxed)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WallpaperKind {
    Alpine,
    Matrix,
    Nebula,
    Contour,
    Starfield,
    Minimal,
    Custom(PathBuf),
}

impl WallpaperKind {
    pub fn is_animated(&self) -> bool {
        matches!(
            self,
            WallpaperKind::Alpine
                | WallpaperKind::Matrix
                | WallpaperKind::Nebula
                | WallpaperKind::Contour
                | WallpaperKind::Starfield
        )
    }

    pub fn try_from_spec(spec: &str, custom_files: &[PathBuf]) -> Option<Self> {
        match spec.to_lowercase().as_str() {
            "matrix" => Some(WallpaperKind::Matrix),
            "nebula" => Some(WallpaperKind::Nebula),
            "alpine" => Some(WallpaperKind::Alpine),
            "contour" => Some(WallpaperKind::Contour),
            "starfield" => Some(WallpaperKind::Starfield),
            "minimal" => Some(WallpaperKind::Minimal),
            other => custom_files
                .iter()
                .find(|p| {
                    p.file_name()
                        .and_then(|s| s.to_str())
                        .map(|n| n.to_lowercase() == other)
                        .unwrap_or(false)
                })
                .map(|found| WallpaperKind::Custom(found.clone())),
        }
    }

    pub fn from_spec(spec: &str, custom_files: &[PathBuf]) -> Self {
        Self::try_from_spec(spec, custom_files).unwrap_or(WallpaperKind::Alpine)
    }

    pub fn id_string(&self) -> String {
        match self {
            WallpaperKind::Alpine => "alpine".to_string(),
            WallpaperKind::Matrix => "matrix".to_string(),
            WallpaperKind::Nebula => "nebula".to_string(),
            WallpaperKind::Contour => "contour".to_string(),
            WallpaperKind::Starfield => "starfield".to_string(),
            WallpaperKind::Minimal => "minimal".to_string(),
            WallpaperKind::Custom(p) => p
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "alpine".to_string()),
        }
    }

    pub fn label(&self) -> String {
        match self {
            WallpaperKind::Alpine => "Alpine".to_string(),
            WallpaperKind::Matrix => "Matrix".to_string(),
            WallpaperKind::Nebula => "Nebula".to_string(),
            WallpaperKind::Contour => "Contour".to_string(),
            WallpaperKind::Starfield => "Starfield".to_string(),
            WallpaperKind::Minimal => "Minimal".to_string(),
            WallpaperKind::Custom(p) => p
                .file_stem()
                .map(|s| {
                    crate::notifications::sanitize_ipc_text(&s.to_string_lossy())
                        .chars()
                        .take(10)
                        .collect()
                })
                .filter(|s: &String| !s.is_empty())
                .unwrap_or_else(|| "Image".to_string()),
        }
    }

    pub fn next(&self, custom_files: &[PathBuf]) -> Self {
        let mut cycle = vec![
            WallpaperKind::Contour,
            WallpaperKind::Starfield,
            WallpaperKind::Minimal,
            WallpaperKind::Alpine,
            WallpaperKind::Matrix,
            WallpaperKind::Nebula,
        ];
        for p in custom_files {
            cycle.push(WallpaperKind::Custom(p.clone()));
        }
        let pos = cycle.iter().position(|w| w == self).unwrap_or(0);
        cycle[(pos + 1) % cycle.len()].clone()
    }
}

const MAX_WALLPAPER_BYTES: u64 = 16 * 1024 * 1024;
const MAX_CUSTOM_WALLPAPERS: usize = 64;

pub fn discover_custom_wallpapers() -> Vec<PathBuf> {
    let Some(base) = dirs::config_dir() else { return Vec::new(); };
    let root_dir = base.join("termos");
    let dir = root_dir.join("wallpapers");
    if crate::config::ensure_private_dir(&root_dir, &dir).is_err() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(&dir) else {
        return out;
    };
    for entry in rd.flatten().take(1024) {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if !meta.file_type().is_file() || meta.len() > MAX_WALLPAPER_BYTES {
            continue;
        }
        #[cfg(unix)]
        if std::os::unix::fs::MetadataExt::uid(&meta) != crate::config::current_uid() {
            continue;
        }
        if matches!(
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .as_deref(),
            Some("png" | "jpg" | "jpeg" | "webp")
        ) {
            out.push(path);
        }
    }
    out.sort();
    out.truncate(MAX_CUSTOM_WALLPAPERS);
    out
}

#[derive(Clone, Copy)]
struct CachedCell {
    ch: char,
    fg: Color,
    bg: Color,
}

#[derive(Default)]
struct WallpaperCellCache {
    key: (String, usize, usize, u64, u16),
    alpine_base_size: (usize, usize),
    alpine_base_pixels: Vec<Vec<Color>>,
    alpine_obs_pos: Option<(usize, usize)>,
    pixels: Vec<Vec<Color>>,
    cells: Vec<CachedCell>,
}

/// Living monochrome pixel-art wallpapers + custom image loader rendered via cached cells at 20 FPS.
pub fn draw_pixel_wallpaper(
    frame: &mut Frame,
    area: Rect,
    kind: &WallpaperKind,
    anim_frame: u64,
    cpu_pct: u16,
) {
    const MAX_WP_W: usize = 1024;
    const MAX_WP_H: usize = 512;
    let w = area.width as usize;
    let h = area.height as usize;
    if w < 10 || h < 6 {
        return;
    }
    if w > MAX_WP_W || h > MAX_WP_H || w.saturating_mul(h).saturating_mul(2) > 524_288 {
        frame.render_widget(
            ratatui::widgets::Block::default().style(Style::default().bg(SKY_TOP)),
            area,
        );
        return;
    }

    // Native Kitty Graphics Protocol for custom PNG/JPG/WebP wallpapers on Kitty/Ghostty/WezTerm
    if supports_kitty_graphics() {
        if let WallpaperKind::Custom(path) = kind {
            if try_emit_kitty_wallpaper(path, area) {
                let buf = frame.buffer_mut();
                for row in 0..h {
                    for col in 0..w {
                        if let Some(cell) = buf.cell_mut((area.x + col as u16, area.y + row as u16)) {
                            cell.set_symbol(" ").set_style(Style::default().bg(Color::Reset));
                        }
                    }
                }
                return;
            }
        } else {
            reset_kitty_wallpaper_cache_and_clear();
        }
    }

    // Unified cell cache across ALL presets (Braille, Matrix, Quadrant, Custom) at 20 FPS so
    // mouse moves, window drags, typing, and PTY bursts between frames hit the cache directly.
    static CELL_CACHE: std::sync::OnceLock<std::sync::Mutex<WallpaperCellCache>> =
        std::sync::OnceLock::new();

    let frame_key = match kind {
        WallpaperKind::Minimal | WallpaperKind::Custom(_) => 0,
        WallpaperKind::Alpine
        | WallpaperKind::Nebula
        | WallpaperKind::Contour
        | WallpaperKind::Starfield
        | WallpaperKind::Matrix => anim_frame,
    };
    let cpu_key = match kind {
        WallpaperKind::Alpine => u16::from(cpu_pct > 40),
        WallpaperKind::Matrix => u16::from(cpu_pct >= 65),
        _ => 0,
    };
    let key = (kind.id_string(), w, h, frame_key, cpu_key);

    let cache = CELL_CACHE.get_or_init(|| std::sync::Mutex::new(WallpaperCellCache::default()));
    let Ok(mut qc_guard) = cache.lock() else { return; };
    let qc = &mut *qc_guard;

    if qc.key != key || qc.cells.len() != w * h {
        qc.cells.clear();
        qc.cells.reserve(w * h);

        if !matches!(kind, WallpaperKind::Custom(_)) {
            if let Some(wc) = WALLPAPER_CACHE.get()
                && let Ok(mut g) = wc.lock()
            {
                *g = None;
            }
        }
        if matches!(
            kind,
            WallpaperKind::Contour | WallpaperKind::Starfield | WallpaperKind::Matrix
        ) {
            if !qc.pixels.is_empty() {
                qc.pixels.clear();
                qc.pixels.shrink_to_fit();
            }
            if !qc.alpine_base_pixels.is_empty() {
                qc.alpine_base_pixels.clear();
                qc.alpine_base_pixels.shrink_to_fit();
                qc.alpine_base_size = (0, 0);
            }
        } else if !matches!(kind, WallpaperKind::Alpine | WallpaperKind::Custom(_))
            && !qc.alpine_base_pixels.is_empty()
        {
            qc.alpine_base_pixels.clear();
            qc.alpine_base_pixels.shrink_to_fit();
            qc.alpine_base_size = (0, 0);
        }

        match kind {
            WallpaperKind::Contour => render_braille_contour(&mut qc.cells, w, h, frame_key),
            WallpaperKind::Starfield => render_braille_starfield(&mut qc.cells, w, h, frame_key),
            WallpaperKind::Matrix => {
                render_matrix_wallpaper(&mut qc.cells, w, h, frame_key, cpu_pct)
            }
            WallpaperKind::Alpine
            | WallpaperKind::Minimal
            | WallpaperKind::Nebula
            | WallpaperKind::Custom(_) => {
                let pw = w * 2;
                let ph = h * 2;
                if qc.pixels.len() < ph {
                    qc.pixels.resize_with(ph, Vec::new);
                }
                qc.pixels.truncate(ph);
                for row in &mut qc.pixels {
                    row.resize(pw, SKY_TOP);
                }
                match kind {
                    WallpaperKind::Alpine => {
                        if qc.alpine_base_size != (pw, ph) {
                            if qc.alpine_base_pixels.len() < ph {
                                qc.alpine_base_pixels.resize_with(ph, Vec::new);
                            }
                            qc.alpine_base_pixels.truncate(ph);
                            for row in &mut qc.alpine_base_pixels {
                                row.resize(pw, SKY_TOP);
                            }
                            qc.alpine_obs_pos =
                                paint_alpine_static(&mut qc.alpine_base_pixels, pw, ph);
                            qc.alpine_base_size = (pw, ph);
                        }
                        for (dst, src) in qc.pixels.iter_mut().zip(qc.alpine_base_pixels.iter()) {
                            dst.copy_from_slice(src);
                        }
                        paint_alpine_animated(
                            &mut qc.pixels,
                            pw,
                            ph,
                            frame_key,
                            cpu_pct > 40,
                            qc.alpine_obs_pos,
                        );
                    }
                    WallpaperKind::Minimal => paint_minimal(&mut qc.pixels, pw, ph),
                    WallpaperKind::Nebula => paint_nebula(&mut qc.pixels, pw, ph, frame_key),
                    WallpaperKind::Custom(path) => {
                        if !paint_custom_image(&mut qc.pixels, pw, ph, path) {
                            if qc.alpine_base_size != (pw, ph) {
                                if qc.alpine_base_pixels.len() < ph {
                                    qc.alpine_base_pixels.resize_with(ph, Vec::new);
                                }
                                qc.alpine_base_pixels.truncate(ph);
                                for row in &mut qc.alpine_base_pixels {
                                    row.resize(pw, SKY_TOP);
                                }
                                qc.alpine_obs_pos =
                                    paint_alpine_static(&mut qc.alpine_base_pixels, pw, ph);
                                qc.alpine_base_size = (pw, ph);
                            }
                            for (dst, src) in qc.pixels.iter_mut().zip(qc.alpine_base_pixels.iter())
                            {
                                dst.copy_from_slice(src);
                            }
                            paint_alpine_animated(
                                &mut qc.pixels,
                                pw,
                                ph,
                                anim_frame,
                                cpu_pct > 40,
                                qc.alpine_obs_pos,
                            );
                        }
                    }
                    WallpaperKind::Contour
                    | WallpaperKind::Starfield
                    | WallpaperKind::Matrix => unreachable!(),
                }
                for row in 0..h {
                    let y0 = row * 2;
                    let y1 = (y0 + 1).min(ph - 1);
                    for col in 0..w {
                        let x0 = col * 2;
                        let x1 = (x0 + 1).min(pw - 1);
                        let (ch, fg, bg) = quadrant_cell(
                            qc.pixels[y0][x0],
                            qc.pixels[y0][x1],
                            qc.pixels[y1][x0],
                            qc.pixels[y1][x1],
                        );
                        qc.cells.push(CachedCell { ch, fg, bg });
                    }
                }
            }
        }
        qc.key = key;
    }

    let buf = frame.buffer_mut();
    let mut sym = [0u8; 4];
    for row in 0..h {
        let base = row * w;
        let y = area.y + row as u16;
        for col in 0..w {
            let c = qc.cells[base + col];
            if let Some(cell) = buf.cell_mut((area.x + col as u16, y)) {
                cell.set_symbol(c.ch.encode_utf8(&mut sym))
                    .set_style(Style::default().fg(c.fg).bg(c.bg));
            }
        }
    }
}

struct CachedWallpaper {
    path: PathBuf,
    modified: std::time::SystemTime,
    len: u64,
    #[cfg(unix)]
    dev_ino_ctime: (u64, u64, i64, i64),
    pw: usize,
    ph: usize,
    pixels: Option<Vec<Vec<Color>>>,
}

static WALLPAPER_CACHE: std::sync::OnceLock<std::sync::Mutex<Option<CachedWallpaper>>> =
    std::sync::OnceLock::new();

fn paint_custom_image(pixels: &mut [Vec<Color>], pw: usize, ph: usize, path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.file_type().is_file() || meta.len() > MAX_WALLPAPER_BYTES {
        return false;
    }
    #[cfg(unix)]
    if std::os::unix::fs::MetadataExt::uid(&meta) != crate::config::current_uid() {
        return false;
    }
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let len = meta.len();
    #[cfg(unix)]
    let dev_ino_ctime = {
        use std::os::unix::fs::MetadataExt;
        (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
    };

    let cache = WALLPAPER_CACHE.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(guard) = cache.lock() {
        if let Some(ref entry) = *guard {
            let meta_match = {
                #[cfg(unix)]
                {
                    entry.dev_ino_ctime == dev_ino_ctime
                }
                #[cfg(not(unix))]
                {
                    true
                }
            };
            if entry.path == path
                && entry.modified == modified
                && entry.len == len
                && meta_match
                && entry.pw == pw
                && entry.ph == ph
            {
                if let Some(ref cached) = entry.pixels {
                    for (dst, src) in pixels.iter_mut().zip(cached.iter()).take(ph) {
                        dst[..pw].copy_from_slice(&src[..pw]);
                    }
                    return true;
                }
                return false;
            }
        }
    }

    let decoded = (|| -> Option<Vec<Vec<Color>>> {
        let bytes = crate::config::read_owned_regular_bytes_capped(path, MAX_WALLPAPER_BYTES).ok()?;
        let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(4096);
        limits.max_image_height = Some(4096);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        let img = reader.decode().ok()?;
        if img.width() == 0 || img.height() == 0 {
            return None;
        }
        let resized = img
            .resize_exact(
                pw as u32,
                ph as u32,
                image::imageops::FilterType::Triangle,
            )
            .to_rgb8();
        let mut cached_pixels = vec![vec![SKY_TOP; pw]; ph];
        for (y, row) in cached_pixels.iter_mut().enumerate().take(ph) {
            for (x, px) in row.iter_mut().enumerate().take(pw) {
                let p = resized.get_pixel(x as u32, y as u32);
                *px = Color::Rgb(p[0], p[1], p[2]);
            }
        }
        Some(cached_pixels)
    })();

    let ok = if let Some(ref cached_pixels) = decoded {
        for (dst, src) in pixels.iter_mut().zip(cached_pixels.iter()).take(ph) {
            dst[..pw].copy_from_slice(&src[..pw]);
        }
        true
    } else {
        false
    };

    if let Ok(mut guard) = cache.lock() {
        *guard = Some(CachedWallpaper {
            path: path.to_path_buf(),
            modified,
            len,
            #[cfg(unix)]
            dev_ino_ctime,
            pw,
            ph,
            pixels: decoded,
        });
    }
    ok
}

/// Paints the static geometry of the Alpine wallpaper (sky, moon, ridges, observatory, lake).
/// Returns the observatory beacon pixel coordinate if visible.
fn paint_alpine_static(pixels: &mut [Vec<Color>], pw: usize, ph: usize) -> Option<(usize, usize)> {
    for (y, row) in pixels.iter_mut().enumerate() {
        let t = y as f64 / ph as f64;
        let c = if t < 0.25 {
            SKY_TOP
        } else if t < 0.50 {
            SKY_MID
        } else {
            SKY_LOW
        };
        row.fill(c);
    }

    let moon_cx = (pw * 74 / 100) as isize;
    let moon_cy = (ph * 22 / 100) as isize;
    let moon_r = (ph / 8).clamp(4, 9) as isize;
    for dy in -moon_r..=moon_r {
        for dx in -moon_r..=moon_r {
            let dist2 = dx * dx + dy * dy;
            if dist2 <= moon_r * moon_r {
                let cdx = dx - (moon_r / 2);
                let cdy = dy + (moon_r / 4);
                let cut2 = cdx * cdx + cdy * cdy;
                let px = moon_cx + dx;
                let py = moon_cy + dy;
                if px >= 0
                    && (px as usize) < pw
                    && py >= 0
                    && (py as usize) < ph
                    && cut2 > (moon_r * moon_r * 78) / 100
                {
                    let c = if dist2 > (moon_r * moon_r * 60) / 100 {
                        WHITE
                    } else {
                        SILVER
                    };
                    pixels[py as usize][px as usize] = c;
                }
            }
        }
    }

    let horizon = ph * 68 / 100;

    for x in 0..pw {
        let nx = x as f64 / pw as f64;
        let ridge = horizon as f64
            - (ph as f64 * 0.24) * (nx * 4.5 + 0.4).sin().abs().powf(1.2)
            - (ph as f64 * 0.12) * (nx * 11.0 + 1.2).cos().abs();
        let top_y = (ridge as usize).clamp(4, horizon);
        for (y, row) in pixels.iter_mut().enumerate().take(horizon).skip(top_y) {
            let depth = y - top_y;
            row[x] = if depth <= 1 && top_y < horizon.saturating_sub(ph / 6) {
                SILVER
            } else if depth <= 3 {
                GRAY_LIGHT
            } else {
                RIDGE_FAR
            };
        }
    }

    let mut mid_profile = vec![horizon; pw];
    for (x, slot) in mid_profile.iter_mut().enumerate() {
        let nx = x as f64 / pw as f64;
        let peak_l = (-((nx - 0.26) / 0.16).powi(2)).exp() * (ph as f64 * 0.30);
        let peak_r = (-((nx - 0.66) / 0.18).powi(2)).exp() * (ph as f64 * 0.26);
        let jag = ((nx * 36.0).sin() * 1.4).round();
        let top_y = ((horizon as f64) - peak_l - peak_r + jag) as usize;
        *slot = top_y.clamp(6, horizon);
    }

    for x in 0..pw {
        let top_y = mid_profile[x];
        for (y, row) in pixels.iter_mut().enumerate().take(horizon).skip(top_y) {
            let depth = y - top_y;
            let slope_lit = x + 1 < pw && mid_profile[x + 1] > top_y;
            row[x] = if depth == 0 && slope_lit {
                WHITE
            } else if depth <= 2 && slope_lit {
                GRAY_LIGHT
            } else {
                RIDGE_MID
            };
        }
    }

    // Alpine observatory dome (beacon pixel is animated per-frame)
    let obs_x = pw * 26 / 100;
    let obs_base_y = mid_profile[obs_x];
    let obs_pos = if obs_base_y >= 7 && obs_x >= 4 && obs_x + 5 < pw {
        for dx in 0..=6 {
            let px = obs_x - 3 + dx;
            pixels[obs_base_y - 1][px] = GRAY_LIGHT;
            pixels[obs_base_y - 2][px] = if dx == 3 { WHITE } else { SILVER };
        }
        for dx in 1..=5 {
            let px = obs_x - 3 + dx;
            pixels[obs_base_y - 3][px] = WHITE;
        }
        for dx in 2..=4 {
            let px = obs_x - 3 + dx;
            pixels[obs_base_y - 4][px] = SILVER;
        }
        pixels[obs_base_y - 5][obs_x] = GRAY_LIGHT;
        Some((obs_x, obs_base_y - 6))
    } else {
        None
    };

    for x in 0..pw {
        let nx = x as f64 / pw as f64;
        let fg_l = (-((nx - 0.08) / 0.14).powi(2)).exp() * (ph as f64 * 0.16);
        let fg_r = (-((nx - 0.92) / 0.16).powi(2)).exp() * (ph as f64 * 0.18);
        let top_y = ((horizon as f64) - fg_l - fg_r) as usize;
        for row in pixels.iter_mut().take(horizon).skip(top_y.min(horizon)) {
            row[x] = RIDGE_NEAR;
        }
    }

    // Static lake base and ridge reflection
    let (sky_and_peaks, lake) = pixels.split_at_mut(horizon);
    for (dy, row) in lake.iter_mut().enumerate() {
        let mirror_y = horizon.saturating_sub(1 + (dy * 2 / 3));
        let base = if dy == 0 {
            GRAY_MID
        } else if dy.is_multiple_of(3) {
            LAKE_RIPPLE
        } else {
            LAKE_DARK
        };
        for (x, pixel) in row.iter_mut().enumerate() {
            if mirror_y < horizon && sky_and_peaks[mirror_y][x] == RIDGE_MID && dy < 8 {
                *pixel = LAKE_REFLECT;
            } else {
                *pixel = base;
            }
        }
    }

    obs_pos
}

/// Overlays live animated details (drifting clouds, twinkling stars, shooting star,
/// observatory beacon, and rippling moonlight lake) onto Alpine.
fn paint_alpine_animated(
    pixels: &mut [Vec<Color>],
    pw: usize,
    ph: usize,
    anim_frame: u64,
    cpu_high: bool,
    obs_pos: Option<(usize, usize)>,
) {
    let sky_limit = ph * 52 / 100;

    // 1. Living starfield with smooth monochrome twinkle at 20 FPS
    let star_phase = anim_frame / 3;
    for (y, row) in pixels.iter_mut().enumerate().take(ph * 46 / 100).skip(2) {
        for (x, pixel) in row.iter_mut().enumerate().take(pw.saturating_sub(2)).skip(2) {
            if !matches!(*pixel, SKY_TOP | SKY_MID | SKY_LOW) {
                continue;
            }
            let hash = (x.wrapping_mul(73856093) ^ y.wrapping_mul(19349663)) % 223;
            if hash == 0 {
                let twinkle = (star_phase + x as u64 + y as u64).is_multiple_of(5);
                *pixel = if twinkle { GRAY_MID } else { WHITE };
            } else if hash == 7 {
                let twinkle = (star_phase + x as u64).is_multiple_of(6);
                *pixel = if twinkle { WHITE } else { GRAY_LIGHT };
            } else if hash == 19 {
                let twinkle = (star_phase + y as u64 * 2).is_multiple_of(8);
                *pixel = if twinkle { SILVER } else { GRAY_MID };
            }
        }
    }

    // 2. Drifting high-altitude night clouds gliding smoothly across the sky
    if pw >= 24 && sky_limit >= 10 {
        let cloud_color = Color::Rgb(30, 34, 42);
        let cloud_hi = Color::Rgb(42, 47, 58);
        let clouds: [(usize, usize, usize, usize); 3] = [
            (ph * 14 / 100, pw / 7, 1, 0),
            (ph * 26 / 100, pw / 5, 2, pw / 3),
            (ph * 36 / 100, pw / 6, 1, (pw * 2) / 3),
        ];
        for (cy, half_w, speed_div, offset) in clouds {
            let half_w = half_w.max(6);
            let span = pw + half_w * 2;
            let cx = (((anim_frame as usize / speed_div.max(1)) + offset) % span) as isize
                - half_w as isize;
            for dy in -1isize..=1isize {
                let py = cy as isize + dy;
                if py < 2 || py >= sky_limit as isize {
                    continue;
                }
                let row_w = if dy == 0 { half_w } else { (half_w * 3) / 5 };
                let x0 = (cx - row_w as isize).max(0) as usize;
                let x1 = (cx + row_w as isize).min(pw.saturating_sub(1) as isize) as usize;
                let row = &mut pixels[py as usize];
                for px in row.iter_mut().take(x1 + 1).skip(x0) {
                    if matches!(*px, SKY_TOP | SKY_MID | SKY_LOW) {
                        *px = if dy == -1 { cloud_hi } else { cloud_color };
                    }
                }
            }
        }
    }

    // 3. Periodic shooting star gliding across the upper sky
    let meteor_cycle = anim_frame % 90;
    if meteor_cycle < 18 && pw >= 30 && ph >= 18 {
        let m_idx = (anim_frame / 90) as usize;
        let start_x = (pw * 12 / 100) + ((m_idx.wrapping_mul(37)) % (pw * 45 / 100).max(1));
        let start_y = 3 + (m_idx.wrapping_mul(5) % (ph * 14 / 100).max(1));
        let step = meteor_cycle as usize;
        for tail in 0..4usize {
            if step < tail {
                continue;
            }
            let d = step - tail;
            let mx = start_x + d * 2;
            let my = start_y + d / 2;
            if mx < pw && my < ph * 45 / 100 && matches!(pixels[my][mx], SKY_TOP | SKY_MID | SKY_LOW) {
                pixels[my][mx] = match tail {
                    0 => WHITE,
                    1 => SILVER,
                    2 => GRAY_LIGHT,
                    _ => GRAY_MID,
                };
            }
        }
    }

    // 4. Reactive CPU telemetry beacon on the observatory spire
    if let Some((bx, by)) = obs_pos {
        let blink_period = if cpu_high { 6 } else { 14 };
        pixels[by][bx] = if (anim_frame % blink_period) < (blink_period / 2) {
            WHITE
        } else {
            GRAY_MID
        };
    }

    // 5. Living moonlight lake ripples gliding smoothly across the water at 20 FPS
    let horizon = ph * 68 / 100;
    let moon_cx = (pw * 74 / 100) as isize;
    let wave_phase = anim_frame as usize / 2;
    for (dy, row) in pixels.iter_mut().skip(horizon).enumerate() {
        // Gentle full-width water ripple bands
        if dy > 0 && (dy + wave_phase / 3).is_multiple_of(4) {
            for (x, pixel) in row.iter_mut().enumerate() {
                if *pixel == LAKE_DARK && ((x + wave_phase + dy * 2) % 9 < 3) {
                    *pixel = LAKE_RIPPLE;
                }
            }
        }
        // Bright moonlit shimmer column beneath the crescent moon
        let shimmer_w = 3 + (dy as isize / 2);
        let drift = ((wave_phase + dy) % 5) as isize - 2;
        let x_start = (moon_cx - shimmer_w + drift).max(0) as usize;
        let x_end = (moon_cx + shimmer_w + drift).min(pw.saturating_sub(1) as isize) as usize;
        for (x, pixel) in row.iter_mut().enumerate().take(x_end + 1).skip(x_start) {
            let wave = (x + dy * 3 + wave_phase).is_multiple_of(4);
            if !wave {
                let dist_moon = (x as isize - moon_cx).abs();
                *pixel = if dist_moon <= 2 {
                    WHITE
                } else if dist_moon <= 4 {
                    SILVER
                } else {
                    GRAY_MID
                };
            }
        }
    }
}

fn render_matrix_wallpaper(
    cells: &mut Vec<CachedCell>,
    w: usize,
    h: usize,
    anim_frame: u64,
    cpu_pct: u16,
) {
    const GLYPHS: &[u8] = b"0123456789ABCDEFabcdef.:+*#@$%";
    let boost = if cpu_pct >= 65 { 1 } else { 0 };
    cells.resize(
        w * h,
        CachedCell {
            ch: ' ',
            fg: SKY_TOP,
            bg: SKY_TOP,
        },
    );

    for col in 0..w {
        let seed = (col as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0xbf58_476d_1ce4_e5b9;
        let step_div = (3u64.saturating_sub(seed % 2 + boost)).max(1);
        let len = (6 + (seed >> 8) % 9) as isize;
        let period = h as isize + len + 6 + ((seed >> 16) % 14) as isize;
        let head = ((anim_frame / step_div + (seed >> 24)) % period as u64) as isize;

        let row_start = (head - len + 1).max(0) as usize;
        let row_end = (head + 1).min(h as isize).max(0) as usize;
        for row in row_start..row_end {
            let dist = head - row as isize;
            let (ch, fg) = if dist == 0 {
                let idx = ((anim_frame / 3 + row as u64 + seed) as usize) % GLYPHS.len();
                (GLYPHS[idx] as char, Color::Rgb(182, 240, 196))
            } else {
                let fade = 1.0 - (dist as f32 / len as f32);
                let idx = ((anim_frame / 8 + row as u64 * 3 + seed) as usize) % GLYPHS.len();
                let r = (14.0 + fade * 48.0) as u8;
                let g = (38.0 + fade * 136.0) as u8;
                let b = (22.0 + fade * 76.0) as u8;
                (GLYPHS[idx] as char, Color::Rgb(r, g, b))
            };
            cells[row * w + col] = CachedCell {
                ch,
                fg,
                bg: SKY_TOP,
            };
        }
    }
}

const BAYER4: [[i32; 4]; 4] = [
    [0, 8, 2, 10],
    [12, 4, 14, 6],
    [3, 11, 1, 9],
    [15, 7, 13, 5],
];

fn paint_nebula(pixels: &mut [Vec<Color>], pw: usize, ph: usize, anim_frame: u64) {
    let t = anim_frame as f32 * 0.045;
    let inv_pw = 1.0 / pw.max(1) as f32;
    let inv_ph = 1.0 / ph.max(1) as f32;

    let mut sin_x = Vec::with_capacity(pw);
    let mut x24 = Vec::with_capacity(pw);
    let mut dx2 = Vec::with_capacity(pw);
    for x in 0..pw {
        let fx = x as f32 * inv_pw;
        sin_x.push((fx * 3.8 + t * 0.7).sin());
        x24.push(fx * 2.4 + t * 0.5);
        let dx = fx - 0.5;
        dx2.push(dx * dx);
    }

    for (y, row) in pixels.iter_mut().enumerate().take(ph) {
        let fy = y as f32 * inv_ph;
        let cos_y = (fy * 3.1 - t * 0.4).cos();
        let y32 = fy * 3.2;
        let dy = fy - 0.45;
        let dy2 = dy * dy;
        let bayer_row = &BAYER4[y & 3];
        for (x, px) in row.iter_mut().enumerate().take(pw) {
            let v = sin_x[x] * cos_y
                + 0.65 * (x24[x] - y32).sin()
                + 0.45 * ((dx2[x] + dy2).sqrt() * 6.2 - t * 0.6).cos();
            let n = ((v + 2.1) / 4.2).clamp(0.0, 1.0);
            let d = (bayer_row[x & 3] - 8) as f32 * 0.25;
            *px = Color::Rgb(
                (10.0 + n * n * 38.0 + d).clamp(7.0, 62.0) as u8,
                (11.0 + n * 28.0 + d).clamp(8.0, 52.0) as u8,
                (16.0 + n * 58.0 + d).clamp(12.0, 92.0) as u8,
            );
        }
    }
}

const SKY_TOP: Color = Color::Rgb(11, 12, 15);
const SKY_MID: Color = Color::Rgb(16, 18, 22);
const SKY_LOW: Color = Color::Rgb(24, 27, 33);

const RIDGE_FAR: Color = Color::Rgb(42, 46, 54);
const RIDGE_MID: Color = Color::Rgb(26, 29, 36);
const RIDGE_NEAR: Color = Color::Rgb(14, 16, 20);

const LAKE_DARK: Color = Color::Rgb(12, 14, 18);
const LAKE_RIPPLE: Color = Color::Rgb(18, 20, 26);
const LAKE_REFLECT: Color = Color::Rgb(22, 25, 31);

const GRAY_MID: Color = Color::Rgb(84, 90, 102);
const GRAY_LIGHT: Color = Color::Rgb(142, 148, 160);
const SILVER: Color = Color::Rgb(198, 204, 214);
const WHITE: Color = Color::Rgb(240, 243, 248);

fn color_to_rgb(c: Color) -> (u8, u8, u8) {
    match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (12, 13, 16),
    }
}

/// Choose the optimal 2x2 Unicode quadrant glyph and (fg, bg) colors for 4 subpixels.
fn quadrant_cell(tl: Color, tr: Color, bl: Color, br: Color) -> (char, Color, Color) {
    const QUADS: [char; 16] = [
        ' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛',
        '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█',
    ];
    let c = [
        color_to_rgb(tl),
        color_to_rgb(tr),
        color_to_rgb(bl),
        color_to_rgb(br),
    ];
    if c[0] == c[1] && c[1] == c[2] && c[2] == c[3] {
        return (' ', tl, tl);
    }

    // Fast path: 2 distinct colors -> exact zero-error quadrant mask in O(1).
    let mut second = None;
    let mut two_color = true;
    let mut two_mask = 1usize;
    for (i, &rgb) in c.iter().enumerate().skip(1) {
        if rgb == c[0] {
            two_mask |= 1 << i;
        } else if let Some(s) = second {
            if rgb != s {
                two_color = false;
                break;
            }
        } else {
            second = Some(rgb);
        }
    }
    if two_color
        && let Some(s) = second
    {
        return (
            QUADS[two_mask],
            Color::Rgb(c[0].0, c[0].1, c[0].2),
            Color::Rgb(s.0, s.1, s.2),
        );
    }

    // General path (3-4 distinct colors): masks 1..=7 cover all unique 2-partitions
    // because mask m and (15 - m) are exact fg/bg complements.
    let mut best_mask: usize = 3;
    let mut best_err: u64 = u64::MAX;
    let mut best_fg = c[0];
    let mut best_bg = c[2];

    for mask in 1usize..=7usize {
        let (mut fr, mut fg_sum, mut fb, mut fc) = (0u32, 0u32, 0u32, 0u32);
        let (mut br_sum, mut bg_sum, mut bb, mut bc) = (0u32, 0u32, 0u32, 0u32);
        for (i, &(r, g, b)) in c.iter().enumerate() {
            if (mask & (1 << i)) != 0 {
                fr += r as u32;
                fg_sum += g as u32;
                fb += b as u32;
                fc += 1;
            } else {
                br_sum += r as u32;
                bg_sum += g as u32;
                bb += b as u32;
                bc += 1;
            }
        }
        let fg_avg = ((fr / fc) as u8, (fg_sum / fc) as u8, (fb / fc) as u8);
        let bg_avg = ((br_sum / bc) as u8, (bg_sum / bc) as u8, (bb / bc) as u8);
        let mut err: u64 = 0;
        for (i, &(r, g, b)) in c.iter().enumerate() {
            let (tr, tg, tb) = if (mask & (1 << i)) != 0 { fg_avg } else { bg_avg };
            let dr = r as i32 - tr as i32;
            let dg = g as i32 - tg as i32;
            let db = b as i32 - tb as i32;
            err += (dr * dr + dg * dg + db * db) as u64;
        }
        if err < best_err {
            best_err = err;
            best_mask = mask;
            best_fg = fg_avg;
            best_bg = bg_avg;
        }
    }
    (
        QUADS[best_mask],
        Color::Rgb(best_fg.0, best_fg.1, best_fg.2),
        Color::Rgb(best_bg.0, best_bg.1, best_bg.2),
    )
}

fn paint_minimal(pixels: &mut [Vec<Color>], pw: usize, ph: usize) {
    for (y, row) in pixels.iter_mut().enumerate().take(ph) {
        let fy = y as f32 / ph.max(1) as f32;
        for (x, px) in row.iter_mut().enumerate().take(pw) {
            let fx = x as f32 / pw.max(1) as f32;
            let dither = (BAYER4[y & 3][x & 3] - 8) as f32 * 0.18;
            let glow = (-((fx - 0.5).powi(2) * 3.0 + (fy - 0.35).powi(2) * 4.5)).exp() * 14.0;
            let r = (10.0 + fy * 10.0 + glow * 0.7 + dither).clamp(6.0, 42.0) as u8;
            let g = (11.0 + fy * 12.0 + glow * 0.85 + dither).clamp(7.0, 48.0) as u8;
            let b = (15.0 + fy * 16.0 + glow * 1.15 + dither).clamp(10.0, 62.0) as u8;
            *px = Color::Rgb(r, g, b);
        }
    }
}

/// 2x4 Braille topographic contour map (8 subpixels per character cell), rendered at 20 FPS.
fn render_braille_contour(cells: &mut Vec<CachedCell>, w: usize, h: usize, anim_frame: u64) {
    const DOT_BITS: [[u8; 2]; 4] = [
        [0x01, 0x08],
        [0x02, 0x10],
        [0x04, 0x20],
        [0x40, 0x80],
    ];
    let sub_w = w * 2;
    let sub_h = h * 4;
    let inv_bw = 8.5 / sub_w.max(1) as f32;
    let inv_bh = 5.2 / sub_h.max(1) as f32;
    let phase = (anim_frame as f32) * 0.048;

    let mut sin_x = Vec::with_capacity(sub_w);
    let mut x17 = Vec::with_capacity(sub_w);
    let mut dx2 = Vec::with_capacity(sub_w);
    for sx in 0..sub_w {
        let x = sx as f32 * inv_bw;
        sin_x.push((x * 0.9 + phase * 0.65).sin());
        x17.push(x * 1.7 + phase * 0.45);
        let dx = x - 4.2;
        dx2.push(dx * dx);
    }

    let mut cos_y = Vec::with_capacity(sub_h);
    let mut y13 = Vec::with_capacity(sub_h);
    let mut dy2 = Vec::with_capacity(sub_h);
    for sy in 0..sub_h {
        let y = sy as f32 * inv_bh;
        cos_y.push((y * 1.1 - phase * 0.35).cos());
        y13.push(y * 1.3 - phase * 0.2);
        let dy = y - 2.6;
        dy2.push(dy * dy);
    }

    for row in 0..h {
        let fy_cell = row as f32 / h.max(1) as f32;
        let bg = Color::Rgb(
            (10.0 + fy_cell * 6.0) as u8,
            (11.0 + fy_cell * 7.0) as u8,
            (15.0 + fy_cell * 10.0) as u8,
        );
        let fg = Color::Rgb(
            (46.0 + fy_cell * 24.0) as u8,
            (54.0 + fy_cell * 28.0) as u8,
            (68.0 + fy_cell * 32.0) as u8,
        );
        let sy_base = row * 4;
        for col in 0..w {
            let sx_base = col * 2;
            let mut bits: u8 = 0;
            for (sy_off, dot_row) in DOT_BITS.iter().enumerate() {
                let sy = sy_base + sy_off;
                let cy = cos_y[sy];
                let y13_v = y13[sy];
                let dy2_v = dy2[sy];
                for (sx_off, &dot_bit) in dot_row.iter().enumerate() {
                    let sx = sx_base + sx_off;
                    let elev = sin_x[sx] * cy
                        + 0.55 * (x17[sx] - y13_v).sin()
                        + 0.35 * ((dx2[sx] + dy2_v).sqrt() * 2.1).cos();
                    let band = (elev * 4.2).fract().abs();
                    if band < 0.14 {
                        bits |= dot_bit;
                    }
                }
            }
            let ch = if bits == 0 { ' ' } else { char::from_u32(0x2800 + bits as u32).unwrap_or(' ') };
            cells.push(CachedCell { ch, fg, bg });
        }
    }
}

/// 2x4 Braille crisp starfield with smooth twinkle at 20 FPS.
fn render_braille_starfield(cells: &mut Vec<CachedCell>, w: usize, h: usize, anim_frame: u64) {
    const DOT_BITS: [[u8; 2]; 4] = [
        [0x01, 0x08],
        [0x02, 0x10],
        [0x04, 0x20],
        [0x40, 0x80],
    ];
    let phase = anim_frame / 3;
    let drift_far = anim_frame / 4;
    let drift_near = anim_frame / 2;

    for row in 0..h {
        let fy = row as f32 / h.max(1) as f32;
        let bg = Color::Rgb(
            (8.0 + fy * 10.0) as u8,
            (9.0 + fy * 11.0) as u8,
            (14.0 + fy * 16.0) as u8,
        );
        for col in 0..w {
            let mut bits: u8 = 0;
            let mut bright = false;
            for (sy, dot_row) in DOT_BITS.iter().enumerate() {
                let py = (row * 4 + sy) as u64;
                for (sx, &dot_bit) in dot_row.iter().enumerate() {
                    let base_x = (col * 2 + sx) as u64;
                    // Far star layer (slow drift)
                    let px_far = base_x.wrapping_add(drift_far);
                    let h_far = px_far
                        .wrapping_mul(374_761_393)
                        .wrapping_add(py.wrapping_mul(668_265_263))
                        .wrapping_mul(1_274_126_177);
                    let z_far = h_far ^ (h_far >> 16);
                    if z_far.is_multiple_of(211) && !phase.wrapping_add(z_far % 29).is_multiple_of(8) {
                        bits |= dot_bit;
                    }
                    // Near bright star layer (faster parallax drift)
                    let px_near = base_x.wrapping_add(drift_near);
                    let h_near = px_near
                        .wrapping_mul(668_265_263)
                        .wrapping_add(py.wrapping_mul(2_246_822_519))
                        .wrapping_mul(3_266_489_917);
                    let z_near = h_near ^ (h_near >> 16);
                    if z_near.is_multiple_of(433) && !phase.wrapping_add(z_near % 19).is_multiple_of(7) {
                        bits |= dot_bit;
                        bright = true;
                    }
                }
            }
            let fg = if bright {
                Color::Rgb(178, 192, 214)
            } else {
                Color::Rgb(84, 96, 118)
            };
            let ch = if bits == 0 { ' ' } else { char::from_u32(0x2800 + bits as u32).unwrap_or(' ') };
            cells.push(CachedCell { ch, fg, bg });
        }
    }
}

/// Returns true if the host terminal supports Kitty Graphics Protocol with z=-1 layering.
pub fn supports_kitty_graphics() -> bool {
    if std::env::var_os("KITTY_WINDOW_ID").is_some() {
        return true;
    }
    if let Ok(tp) = std::env::var("TERM_PROGRAM") {
        let low = tp.to_ascii_lowercase();
        if low.contains("ghostty") || low.contains("wezterm") {
            return true;
        }
    }
    if let Ok(term) = std::env::var("TERM")
        && term.to_ascii_lowercase().contains("kitty")
    {
        return true;
    }
    false
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Encode raw PNG bytes into chunked Kitty Graphics Protocol APC sequences (z=-1 behind TUI text).
pub fn encode_kitty_graphics_png(
    png_bytes: &[u8],
    cols: u16,
    rows: u16,
    origin_col: u16,
    origin_row: u16,
) -> String {
    let b64 = base64_encode(png_bytes);
    let mut out = String::with_capacity(b64.len() + 256);
    // Save cursor, move to wallpaper origin (1-indexed), clear previous wallpaper id=77
    out.push_str(&format!(
        "\x1b[s\x1b[{};{}H\x1b_Ga=d,d=i,i=77,q=2\x1b\\",
        origin_row + 1,
        origin_col + 1
    ));
    let bytes = b64.as_bytes();
    let chunk_size = 4096;
    let total_chunks = bytes.len().div_ceil(chunk_size).max(1);
    for (idx, chunk) in bytes.chunks(chunk_size).enumerate() {
        let more = if idx + 1 < total_chunks { 1 } else { 0 };
        let payload = std::str::from_utf8(chunk).unwrap_or("");
        if idx == 0 {
            out.push_str(&format!(
                "\x1b_Ga=T,f=100,i=77,z=-1,q=2,c={cols},r={rows},m={more};{payload}\x1b\\"
            ));
        } else {
            out.push_str(&format!("\x1b_Gm={more};{payload}\x1b\\"));
        }
    }
    out.push_str("\x1b[u");
    out
}

static KITTY_LAST: std::sync::OnceLock<std::sync::Mutex<Option<(PathBuf, u16, u16)>>> =
    std::sync::OnceLock::new();

fn reset_kitty_wallpaper_cache_and_clear() {
    let cell = KITTY_LAST.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(mut g) = cell.lock()
        && g.take().is_some()
    {
        clear_kitty_graphics_wallpaper();
    }
}

fn try_emit_kitty_wallpaper(path: &Path, area: Rect) -> bool {
    let cell = KITTY_LAST.get_or_init(|| std::sync::Mutex::new(None));
    if let Ok(g) = cell.lock()
        && let Some((ref last_p, lw, lh)) = *g
        && last_p == path
        && lw == area.width
        && lh == area.height
    {
        return true;
    }
    let Ok(bytes) = crate::config::read_owned_regular_bytes_capped(path, MAX_WALLPAPER_BYTES)
    else {
        return false;
    };
    let png_bytes = if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        bytes
    } else if let Ok(img) = image::load_from_memory(&bytes) {
        let mut cursor = std::io::Cursor::new(Vec::new());
        if img.write_to(&mut cursor, image::ImageFormat::Png).is_ok() {
            cursor.into_inner()
        } else {
            return false;
        }
    } else {
        return false;
    };
    let seq = encode_kitty_graphics_png(&png_bytes, area.width, area.height, area.x, area.y);
    use std::io::Write;
    let mut out = std::io::stdout();
    if out.write_all(seq.as_bytes()).is_ok() && out.flush().is_ok() {
        if let Ok(mut g) = cell.lock() {
            *g = Some((path.to_path_buf(), area.width, area.height));
        }
        true
    } else {
        false
    }
}

pub fn clear_kitty_graphics_wallpaper() {
    if supports_kitty_graphics() {
        use std::io::Write;
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x1b_Ga=d,d=i,i=77,q=2\x1b\\");
        let _ = out.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quadrant_cell_selects_exact_subpixel_glyphs() {
        let a = Color::Rgb(200, 200, 200);
        let b = Color::Rgb(10, 10, 10);
        let (sym, _, _) = quadrant_cell(a, a, b, b);
        assert!(sym == '▀' || sym == '▄');
        let (sym_tl, _, _) = quadrant_cell(a, b, b, b);
        assert!(sym_tl == '▘' || sym_tl == '▟');
        let (sym_solid, _, _) = quadrant_cell(b, b, b, b);
        assert_eq!(sym_solid, ' ');
    }

    #[test]
    fn kitty_graphics_encoder_emits_valid_chunked_apc() {
        let payload = encode_kitty_graphics_png(&[137, 80, 78, 71, 13, 10, 26, 10], 80, 24, 0, 1);
        assert!(payload.contains("\x1b_Ga=T,f=100,i=77,z=-1,q=2,c=80,r=24,m=0;"));
        assert!(payload.ends_with("\x1b[u"));
    }

    #[test]
    fn matrix_and_nebula_resolve_and_legacy_specs_fallback() {
        assert_eq!(
            WallpaperKind::try_from_spec("matrix", &[]),
            Some(WallpaperKind::Matrix)
        );
        assert_eq!(
            WallpaperKind::try_from_spec("nebula", &[]),
            Some(WallpaperKind::Nebula)
        );
        assert_eq!(WallpaperKind::try_from_spec("skyline", &[]), None);
        assert_eq!(WallpaperKind::try_from_spec("grid", &[]), None);
        assert_eq!(
            WallpaperKind::from_spec("skyline", &[]),
            WallpaperKind::Alpine
        );
    }

    #[test]
    fn all_builtin_wallpapers_render_cleanly_across_sizes() {
        use ratatui::{backend::TestBackend, Terminal};
        for &(w, h) in &[(10u16, 6u16), (80, 24)] {
            let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
            for kind in [
                WallpaperKind::Alpine,
                WallpaperKind::Matrix,
                WallpaperKind::Nebula,
                WallpaperKind::Contour,
                WallpaperKind::Starfield,
                WallpaperKind::Minimal,
            ] {
                term.draw(|f| draw_pixel_wallpaper(f, f.area(), &kind, 42, 75))
                    .unwrap();
                // Second draw with same frame exercises the unified cell cache path.
                term.draw(|f| draw_pixel_wallpaper(f, f.area(), &kind, 42, 75))
                    .unwrap();
            }
        }
    }
}
