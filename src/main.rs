//! ascii-shiba — terminal port of the ascii-shibainu engine.
//! First slice: the live Tokyo sky (stars, wash, clouds, hills, grass, sun/moon)
//! drawn into a truecolor cell grid, diffed at 30fps.

use crossterm::event::{self, Event, KeyCode, MouseButton, MouseEventKind};
use crossterm::{cursor, execute, terminal};
use std::io::{self, Write};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

mod coats;
mod matcher;
mod shiba;
mod weather;

type Rgb = (u8, u8, u8);

const YARD_TOP: f64 = 0.45;
const CELL_ASPECT: f64 = 0.5;

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

fn lerp_rgb(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let c = clamp(t, 0.0, 1.0);
    (
        (a.0 as f64 + (b.0 as f64 - a.0 as f64) * c).round() as u8,
        (a.1 as f64 + (b.1 as f64 - a.1 as f64) * c).round() as u8,
        (a.2 as f64 + (b.2 as f64 - a.2 as f64) * c).round() as u8,
    )
}

struct Palette {
    is_dark: bool,
    bg: Rgb,
    sky_top: Rgb,
    sky_mid: Rgb,
    sky_horizon: Rgb,
    cloud_light: Rgb,
    cloud_shade: Rgb,
    celestial: Rgb,
    hill_far: Rgb,
    hill_near: Rgb,
    ground: Rgb,
    mote: Rgb,
}

fn palette(theme: &str) -> Palette {
    match theme {
        "night" => Palette {
            is_dark: true,
            bg: (9, 12, 20),
            sky_top: (32, 44, 76),
            sky_mid: (42, 60, 102),
            sky_horizon: (64, 90, 138),
            cloud_light: (108, 132, 168),
            cloud_shade: (44, 58, 86),
            celestial: (244, 242, 222),
            hill_far: (40, 56, 86),
            hill_near: (28, 40, 62),
            ground: (56, 70, 94),
            mote: (238, 224, 148),
        },
        "sunset" => Palette {
            is_dark: true,
            bg: (24, 16, 30),
            sky_top: (88, 56, 128),
            sky_mid: (186, 78, 102),
            sky_horizon: (244, 138, 78),
            cloud_light: (254, 182, 114),
            cloud_shade: (124, 58, 96),
            celestial: (255, 210, 116),
            hill_far: (106, 48, 78),
            hill_near: (68, 32, 54),
            ground: (112, 64, 78),
            mote: (252, 192, 144),
        },
        "morning" => Palette {
            is_dark: false,
            bg: (245, 240, 232),
            sky_top: (98, 148, 198),
            sky_mid: (168, 162, 182),
            sky_horizon: (232, 148, 96),
            cloud_light: (234, 190, 152),
            cloud_shade: (144, 162, 186),
            celestial: (232, 134, 56),
            hill_far: (146, 166, 188),
            hill_near: (116, 142, 136),
            ground: (168, 156, 138),
            mote: (224, 168, 126),
        },
        _ => Palette {
            is_dark: false,
            bg: (244, 246, 243),
            sky_top: (62, 132, 204),
            sky_mid: (108, 164, 216),
            sky_horizon: (160, 196, 222),
            cloud_light: (196, 214, 228),
            cloud_shade: (124, 160, 196),
            celestial: (234, 188, 72),
            hill_far: (128, 166, 188),
            hill_near: (104, 148, 114),
            ground: (144, 164, 138),
            mote: (228, 156, 170),
        },
    }
}

// ── astronomy ────────────────────────────────────────────────────────────

const DEG: f64 = std::f64::consts::PI / 180.0;
const SYNODIC: f64 = 29.530588853;

fn norm_deg(d: f64) -> f64 {
    let m = d % 360.0;
    if m < 0.0 {
        m + 360.0
    } else {
        m
    }
}

fn to_jd(epoch_ms: f64) -> f64 {
    epoch_ms / 86_400_000.0 + 2_440_587.5
}

fn eq_to_hor(ra: f64, dec: f64, jd: f64, lat: f64, lon: f64) -> (f64, f64) {
    let d = jd - 2_451_545.0;
    let gmst = norm_deg(280.460_618_37 + 360.985_647_366_29 * d);
    let lst = norm_deg(gmst + lon) * DEG;
    let ha = lst - ra;
    let sin_lat = lat.sin();
    let cos_lat = lat.cos();
    let sin_dec = dec.sin();
    let cos_dec = dec.cos();
    let cos_ha = ha.cos();
    let sin_ha = ha.sin();
    let sin_alt = clamp(sin_lat * sin_dec + cos_lat * cos_dec * cos_ha, -1.0, 1.0);
    let alt = sin_alt.asin() / DEG;
    let az_south = (sin_ha).atan2(cos_ha * sin_lat - dec.tan() * cos_lat);
    (alt, norm_deg(az_south / DEG + 180.0))
}

struct Body {
    alt: f64,
    x: f64,
    y: f64,
    visible: bool,
}

fn project(alt: f64, az: f64) -> Body {
    let mut ds = az - 180.0;
    if ds > 180.0 {
        ds -= 360.0;
    }
    if ds < -180.0 {
        ds += 360.0;
    }
    let x = clamp(0.5 + (ds / 115.0) * 0.44, -0.1, 1.1);
    let norm = alt / 76.0;
    let y = if alt >= 0.0 {
        0.96 - clamp(norm, 0.0, 1.15).powf(0.78) * 0.84
    } else {
        0.96 - (alt / 20.0) * 0.35
    };
    Body {
        alt,
        x,
        y,
        visible: alt > -5.5 && (-0.04..=1.04).contains(&x),
    }
}

struct Astro {
    sun: Body,
    moon: Body,
    moon_phase: f64,
    moon_illum: f64,
    moon_age: f64,
    night: f64,
    twilight: f64,
    theme: &'static str,
    time_label: String,
}

fn compute_astro(epoch_ms: f64, lat_deg: f64, lon_deg: f64, tz_min: f64) -> Astro {
    let jd = to_jd(epoch_ms);
    let d = jd - 2_451_545.0;
    let t = d / 36_525.0;
    let lat = lat_deg * DEG;
    let eps = (23.439_291 - 0.013_004_2 * t) * DEG;

    let l0 = norm_deg(280.466_46 + 36_000.769_83 * t);
    let m = norm_deg(357.529_11 + 35_999.050_29 * t) * DEG;
    let c = (1.914_602 - 0.004_817 * t) * m.sin()
        + 0.019_993 * (2.0 * m).sin()
        + 0.000_289 * (3.0 * m).sin();
    let sun_lon = norm_deg(l0 + c) * DEG;
    let sun_ra = (eps.cos() * sun_lon.sin()).atan2(sun_lon.cos());
    let sun_dec = (eps.sin() * sun_lon.sin()).asin();
    let (sun_alt, sun_az) = eq_to_hor(sun_ra, sun_dec, jd, lat, lon_deg);
    let refract = if (-2.0..15.0).contains(&sun_alt) {
        0.56 / ((sun_alt + 7.31 / (sun_alt + 4.4)) * DEG).tan() / 60.0
    } else {
        0.0
    };
    let sun = project(sun_alt + refract, sun_az);

    let moon_l = norm_deg(218.316_447_7 + 13.176_396_48 * d);
    let moon_d = norm_deg(297.850_192_1 + 12.190_749_12 * d) * DEG;
    let moon_m = norm_deg(134.963_396_4 + 13.064_992_95 * d) * DEG;
    let moon_f = norm_deg(93.272_095 + 13.229_350_24 * d) * DEG;
    let moon_lon_deg = moon_l
        + 6.288_774 * moon_m.sin()
        + 1.274_027 * (2.0 * moon_d - moon_m).sin()
        + 0.658_314 * (2.0 * moon_d).sin()
        + 0.213_618 * (2.0 * moon_m).sin()
        - 0.185_116 * m.sin()
        - 0.114_332 * (2.0 * moon_f).sin();
    let moon_lat_deg = 5.128_122 * moon_f.sin()
        + 0.280_602 * (moon_m + moon_f).sin()
        + 0.277_693 * (moon_m - moon_f).sin()
        + 0.173_237 * (2.0 * moon_d - moon_f).sin();
    let mlon = norm_deg(moon_lon_deg) * DEG;
    let mlat = moon_lat_deg * DEG;
    let moon_ra = (mlon.sin() * eps.cos() - mlat.tan() * eps.sin()).atan2(mlon.cos());
    let moon_dec = (mlat.sin() * eps.cos() + mlat.cos() * eps.sin() * mlon.sin()).asin();
    let (moon_alt0, moon_az) = eq_to_hor(moon_ra, moon_dec, jd, lat, lon_deg);
    let moon_alt = moon_alt0 - 0.95 * (moon_alt0 * DEG).cos();
    let moon = project(moon_alt, moon_az);

    let elong = norm_deg(moon_lon_deg - (l0 + c));
    let moon_phase = elong / 360.0;
    let moon_age = moon_phase * SYNODIC;
    let moon_illum = (1.0 - (elong * DEG).cos()) * 0.5;

    let theme = if sun.alt < -5.5 {
        "night"
    } else if sun.alt < 13.0 {
        if sun_az < 180.0 {
            "morning"
        } else {
            "sunset"
        }
    } else {
        "day"
    };
    let twilight = clamp(1.0 - (sun.alt - 2.0).abs() / 11.0, 0.0, 1.0);
    let night = clamp((-sun.alt - 1.0) / 9.0, 0.0, 1.0);

    let local_min = (epoch_ms / 60_000.0 + tz_min).rem_euclid(1440.0) as i64;
    let time_label = format!("{:02}:{:02}", local_min / 60, local_min % 60);

    Astro {
        sun,
        moon,
        moon_phase,
        moon_illum,
        moon_age,
        night,
        twilight,
        theme,
        time_label,
    }
}

// ── grid ─────────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
struct Cell {
    ch: char,
    fg: Rgb,
    depth: f64,
}

struct Grid {
    cols: usize,
    rows: usize,
    cells: Vec<Cell>,
}

impl Grid {
    fn new(cols: usize, rows: usize) -> Self {
        Grid {
            cols,
            rows,
            cells: vec![
                Cell {
                    ch: ' ',
                    fg: (0, 0, 0),
                    depth: f64::INFINITY
                };
                cols * rows
            ],
        }
    }

    fn clear(&mut self) {
        for c in &mut self.cells {
            c.ch = ' ';
            c.fg = (0, 0, 0);
            c.depth = f64::INFINITY;
        }
    }

    fn write(&mut self, col: i64, row: i64, ch: char, fg: Rgb, depth: f64) {
        if col < 0 || row < 0 || col as usize >= self.cols || row as usize >= self.rows {
            return;
        }
        let i = row as usize * self.cols + col as usize;
        let c = &mut self.cells[i];
        if depth <= c.depth {
            c.ch = ch;
            c.fg = fg;
            c.depth = depth;
        }
    }
}

fn diff_frame(grid: &Grid, prev: &Grid, out: &mut String) {
    for row in 0..grid.rows {
        let mut first: Option<usize> = None;
        let mut last = 0usize;
        for col in 0..grid.cols {
            let i = row * grid.cols + col;
            let a = grid.cells[i];
            let b = prev.cells[i];
            if a.ch != b.ch || a.fg != b.fg {
                if first.is_none() {
                    first = Some(col);
                }
                last = col;
            }
        }
        let Some(start) = first else { continue };
        out.push_str(&format!("\x1b[{};{}H", row + 1, start + 1));
        let mut cur: Option<Rgb> = None;
        for col in start..=last {
            let a = grid.cells[row * grid.cols + col];
            if cur != Some(a.fg) {
                out.push_str(&format!("\x1b[38;2;{};{};{}m", a.fg.0, a.fg.1, a.fg.2));
                cur = Some(a.fg);
            }
            out.push(a.ch);
        }
    }
}

fn full_frame(grid: &Grid, out: &mut String, bg: Rgb) {
    out.push_str(&format!("\x1b[48;2;{};{};{}m\x1b[2J", bg.0, bg.1, bg.2));
    let mut cur: Option<Rgb> = None;
    for row in 0..grid.rows {
        out.push_str(&format!("\x1b[{};1H", row + 1));
        for col in 0..grid.cols {
            let a = grid.cells[row * grid.cols + col];
            if cur != Some(a.fg) {
                out.push_str(&format!("\x1b[38;2;{};{};{}m", a.fg.0, a.fg.1, a.fg.2));
                cur = Some(a.fg);
            }
            out.push(a.ch);
        }
    }
}

// ── sky ──────────────────────────────────────────────────────────────────

struct Sky {
    stars: Vec<(f64, f64, f64, f64)>,
    seed: u32,
    snow: Vec<(f64, f64, f64)>,
    ripples: Vec<(f64, f64, f64)>,
    spawn: f64,
}

fn xorshift(state: &mut u32) -> f64 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *state = x;
    (x as f64) / (u32::MAX as f64)
}

fn new_sky() -> Sky {
    let mut s: u32 = 0x9e37_79b9;
    let mut stars = Vec::new();
    for _ in 0..42 {
        let x = xorshift(&mut s);
        let y = xorshift(&mut s) * 0.44;
        let phase = xorshift(&mut s) * std::f64::consts::TAU;
        let bright = 0.35 + xorshift(&mut s) * 0.65;
        stars.push((x, y, phase, bright));
    }
    Sky { stars, seed: 0x51ed_270b, snow: Vec::new(), ripples: Vec::new(), spawn: 0.0 }
}

impl Sky {
    fn tick(&mut self, dt: f64, kind: weather::Kind) {
        for p in &mut self.snow { p.2 += dt; }
        self.snow.retain(|p| p.2 < 9.0);
        for r in &mut self.ripples { r.2 += dt; }
        self.ripples.retain(|r| r.2 < 0.7);
        self.spawn -= dt;
        if self.spawn > 0.0 { return; }
        match kind {
            weather::Kind::Snow => {
                self.spawn = 0.18;
                if self.snow.len() < 70 {
                    let x = hash_cell(self.snow.len() as i64 + 3, 7);
                    let z = hash_cell(self.snow.len() as i64 + 11, 13);
                    self.snow.push((x, z, 0.0));
                }
            }
            weather::Kind::Rain => {
                self.spawn = 0.22;
                if self.ripples.len() < 12 {
                    let x = hash_cell(self.ripples.len() as i64 + 5, 17);
                    let z = hash_cell(self.ripples.len() as i64 + 23, 29);
                    self.ripples.push((x, z, 0.0));
                }
            }
            _ => { self.spawn = 0.4; }
        }
    }
}

fn hash_cell(x: i64, y: i64) -> f64 {
    let mut h = (x + 1).wrapping_mul(374_761_393) + (y + 1).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) as u32 as f64) / 4_294_967_296.0
}

const BAYER: [f64; 16] = [
    -0.5, 0.0, -0.375, 0.125, 0.25, -0.25, 0.375, -0.125, -0.3125, 0.1875, -0.4375, 0.0625, 0.4375,
    -0.0625, 0.3125, -0.1875,
];

const WASH: &[char] = &[' ', '.', '\'', ':', ';', '-', '~', '='];
const CLOUD: &[char] = &[' ', '.', ':', '-', '=', '+', '*', '#', '%', '@'];

fn wash_glyph(density: f64, col: usize, row: usize) -> char {
    let bayer = BAYER[((row & 3) << 2) | (col & 3)];
    let h = ((((col as i64) * 73_856_093) ^ ((row as i64) * 19_349_663)) & 15) as f64 / 16.0 - 0.5;
    let max = (WASH.len() - 1) as f64;
    let idx = (density * max + bayer * 0.68 + h * 0.42).round();
    if idx <= 0.0 {
        ' '
    } else {
        WASH[(idx as usize).min(WASH.len() - 1)]
    }
}

fn cloud_density(nx: f64, ny: f64, t: f64, stretch: f64) -> f64 {
    let x1 = nx * stretch - t * 0.014;
    let y1 = ny * 4.4;
    let n1 = (x1 * 1.9 + (y1 * 1.25).cos()).sin() * (y1 * 1.45 - x1 * 0.6).cos();
    let n2 = (x1 * 4.3 + y1 * 2.1 + 1.4).sin() * 0.45;
    let n3 = (x1 * 8.1 - y1 * 3.8 + 0.7).cos() * 0.2;
    (n1 + n2 + n3) * 0.48 + 0.38
}

fn sky_row_color(p: &Palette, ny: f64) -> Rgb {
    if ny < 0.5 {
        lerp_rgb(p.sky_top, p.sky_mid, ny * 2.0)
    } else {
        lerp_rgb(p.sky_mid, p.sky_horizon, (ny - 0.5) * 2.0)
    }
}

fn p_celestial(p: &Palette) -> Rgb {
    p.celestial
}

fn render_sky(grid: &mut Grid, p: &Palette, a: &Astro, sky: &Sky, t: f64, w: &weather::Weather) {
    let cols = grid.cols as f64;
    let rows = grid.rows as f64;
    let horizon = ((rows * YARD_TOP).round() as i64).max(4).min(grid.rows as i64 - 4);
    let theme = a.theme;

    // 1. stars
    if theme == "night" || theme == "sunset" || a.night > 0.2 {
        let vis = if theme == "night" {
            a.night.max(0.75)
        } else {
            a.night.max(0.32)
        };
        let limit = (sky.stars.len() as f64 * vis).round() as usize;
        for (i, st) in sky.stars.iter().enumerate().take(limit) {
            if theme == "sunset" && st.1 > 0.24 {
                continue;
            }
            let col = (st.0 * cols).floor() as i64;
            let row = (st.1 * rows).floor() as i64;
            if row >= horizon - 1 {
                continue;
            }
            let tw = 0.5 + 0.5 * (t * (0.65 + st.3 * 0.45) + st.2).sin();
            let ch = if tw * st.3 > 0.8 {
                '*'
            } else if tw * st.3 > 0.55 {
                '+'
            } else if tw * st.3 > 0.28 {
                '.'
            } else {
                '\''
            };
            let dim = (0.45 + 0.55 * tw) * if theme == "night" { 1.0 } else { 0.72 };
            let c = (
                (p.celestial.0 as f64 * dim) as u8,
                (p.celestial.1 as f64 * dim) as u8,
                (p.celestial.2 as f64 * dim) as u8,
            );
            grid.write(col, row, ch, c, 96.0);
        }
    }

    // 2. sky wash + clouds
    let stretch = if theme == "sunset" || theme == "morning" {
        1.55
    } else {
        2.2
    };
    let base_threshold = match theme {
        "day" => 0.46,
        "sunset" => 0.53,
        "morning" => 0.54,
        _ => 0.68,
    };
    let shift = match w.kind {
        weather::Kind::Rain => -0.22,
        weather::Kind::Cloudy => -0.17,
        weather::Kind::Snow => -0.15,
        weather::Kind::Clear => (0.25 - w.cloud) * 0.12,
    };
    let threshold = (base_threshold + shift).clamp(0.24, 0.76);
    let overcast = w.kind != weather::Kind::Clear;
    for row in 0..horizon {
        let ny = row as f64 / (horizon - 1).max(1) as f64;
        let band = (ny.min(1.0) * 1.12 * std::f64::consts::PI).sin().max(0.0);
        let row_rgb = sky_row_color(p, ny);
        let mut density = 0.0;
        match theme {
            "day" => density = 0.66 * (1.0 - ny).powf(0.72) + 0.08,
            "morning" => {
                density = if ny < 0.45 {
                    0.46 * (1.0 - ny * 1.35) + 0.08
                } else {
                    0.12 + ((ny - 0.45) / 0.55).powf(1.15) * 0.48
                }
            }
            "sunset" => density = 0.08 + ny.powf(1.35) * 0.72,
            _ => {
                density = if ny > 0.45 {
                    ((ny - 0.45) / 0.55).powf(1.35) * 0.3
                } else {
                    0.0
                }
            }
        }
        for col in 0..grid.cols {
            let nx = col as f64 / cols;
            let raw = cloud_density(nx, ny, t, stretch) * (0.62 + 0.38 * band.max(0.2));
            if raw > threshold && (band >= 0.14 || overcast) {
                let strength = ((raw - threshold) / (1.0 - threshold)).min(1.0);
                let max_w = match theme {
                    "sunset" => 0.66,
                    "day" | "morning" => 0.34,
                    _ => 0.36,
                };
                let bayer = BAYER[((row as usize & 3) << 2) | (col & 3)];
                let idx = (strength * max_w * 9.0 + bayer * 0.8).round();
                if idx > 0.0 {
                    let ch = CLOUD[(idx as usize).min(CLOUD.len() - 1)];
                    let shade = if ny > 0.55 {
                        p.cloud_shade
                    } else {
                        p.cloud_light
                    };
                    grid.write(col as i64, row, ch, shade, 97.0);
                    continue;
                }
            }
            if density > 0.03 {
                let ch = wash_glyph(density, col, row as usize);
                if ch != ' ' {
                    grid.write(col as i64, row, ch, row_rgb, 99.5);
                }
            }
        }
    }

    // 3. hills
    for col in 0..grid.cols {
        let nx = col as f64 / cols;
        let far_h = (nx * 5.2 + 0.6).sin() * 0.036 + (nx * 11.4 + 2.1).sin() * 0.015 + 0.072;
        let near_h = (nx * 3.8 + 2.4).sin() * 0.024 + (nx * 8.6 + 0.5).cos() * 0.011 + 0.044;
        let far_top = (((YARD_TOP - far_h) * rows).floor() as i64).max(2);
        let near_top = (((YARD_TOP - near_h) * rows).floor() as i64).max(2);
        for row in far_top..horizon {
            let is_near = row >= near_top;
            let hc = if is_near { p.hill_near } else { p.hill_far };
            let ch = if row == near_top || row == far_top {
                if col % 3 == 0 {
                    '^'
                } else {
                    '~'
                }
            } else if is_near {
                if (row + col as i64) % 2 == 0 {
                    ':'
                } else {
                    ';'
                }
            } else {
                '.'
            };
            grid.write(col as i64, row, ch, hc, if is_near { 92.0 } else { 95.0 });
        }
    }

    // 4. grass on the yard
    let last_row = (rows * 0.9) as i64;
    for row in horizon + 1..last_row {
        let ny = (row as f64 / rows - YARD_TOP) / (0.9 - YARD_TOP);
        if ny <= 0.0 {
            continue;
        }
        let density = 0.006 + ny.powf(1.25) * 0.055;
        for col in 0..grid.cols {
            if hash_cell(col as i64, row) > density {
                continue;
            }
            let r = hash_cell(col as i64 + 37, row + 19);
            let ch = if r > 0.94 {
                '*'
            } else if r > 0.58 {
                '\''
            } else if r > 0.3 {
                '"'
            } else if r > 0.14 {
                '.'
            } else {
                ','
            };
            let fg = if ch == '*' { p.mote } else { p.ground };
            grid.write(col as i64, row, ch, fg, 96.0);
        }
    }

    // 5. precipitation
    match w.kind {
        weather::Kind::Rain => {
            let col_rgb = if p.is_dark { p.celestial } else { p.cloud_shade };
            let drops = (grid.cols as f64 * 0.14).max(10.0) as usize;
            for i in 0..drops {
                let seed = (i as u32).wrapping_mul(2_654_435_761);
                let speed = 0.3 + ((seed & 63) as f64 / 63.0) * 0.18;
                let x0 = ((seed >> 6) & 1023) as f64 / 1024.0;
                let y0 = ((seed >> 16) & 1023) as f64 / 1024.0;
                let fall = (y0 + t * speed) % 1.0;
                let fx = (x0 - fall * 0.06 + 1.0) % 1.0;
                let col = (fx * cols).floor() as i64;
                let row = (fall * rows).floor() as i64;
                let front = i % 5 == 0;
                grid.write(col, row, if front { '/' } else { '\'' }, col_rgb, if front { 4.0 } else { 88.0 });
            }
        }
        weather::Kind::Snow => {
            let col_rgb = if p.is_dark { p.celestial } else { p.cloud_shade };
            let flakes = (grid.cols as f64 * 0.24).max(16.0) as usize;
            for i in 0..flakes {
                let seed = (i as u32).wrapping_mul(1_597_334_677);
                let speed = 0.065 + ((seed & 63) as f64 / 63.0) * 0.05;
                let x0 = ((seed >> 6) & 1023) as f64 / 1024.0;
                let y0 = ((seed >> 16) & 1023) as f64 / 1024.0;
                let phase = ((seed >> 24) & 255) as f64 / 40.0;
                let fall = (y0 + t * speed) % 1.0;
                let sway = (t * 0.65 + phase).sin() * 0.026;
                let col = (((x0 + sway + 1.0) % 1.0) * cols).floor() as i64;
                let row = (fall * rows).floor() as i64;
                let front = i % 4 == 0;
                let ch = if front { '*' } else if i % 3 == 0 { '+' } else { '.' };
                grid.write(col, row, ch, col_rgb, if front { 4.0 } else { 88.0 });
            }
            // settled patches
            for i in 0..60 {
                let h = hash_cell(i as i64 * 7, 13);
                let x = hash_cell(i as i64, 29);
                let z = hash_cell(i as i64, 41);
                if h > 0.55 {
                    continue;
                }
                let col = (x * cols).floor() as i64;
                let row = ((YARD_TOP + z * (0.9 - YARD_TOP)) * rows).floor() as i64;
                grid.write(col, row, if h > 0.25 { '*' } else { '.' }, p.celestial, 90.0);
            }
        }
        _ => {}
    }

    // Settled snow and rain ripples persist between frames.
    for sp in &sky.snow {
        let col = (sp.0 * cols).floor() as i64;
        let row = ((YARD_TOP + sp.1 * (0.9 - YARD_TOP)) * rows).floor() as i64;
        let ch = if sp.2 < 4.0 { '*' } else if sp.2 < 7.0 { ':' } else { '.' };
        grid.write(col, row, ch, p.celestial, 90.0);
    }
    for r in &sky.ripples {
        let col = (r.0 * cols).floor() as i64;
        let row = ((YARD_TOP + r.1 * (0.9 - YARD_TOP)) * rows).floor() as i64;
        let t = r.2 / 0.7;
        let ch = if t < 0.3 { '.' } else if t < 0.68 { 'o' } else { '~' };
        grid.write(col, row, ch, if p.is_dark { p.celestial } else { p.cloud_shade }, 89.0);
    }

    // 6. sun & moon
    if theme != "light" && a.sun.visible && a.sun.alt > -4.5 {
        draw_sun(grid, p, a, cols, rows, horizon);
    }
    if a.moon.visible && a.moon.alt > 0.0 {
        draw_moon(grid, p, a, cols, rows, horizon);
    }
}

fn draw_sun(grid: &mut Grid, p: &Palette, a: &Astro, cols: f64, rows: f64, horizon: i64) {
    let aspect = (cols * CELL_ASPECT) / rows;
    let cx = a.sun.x;
    let cy = a.sun.y * YARD_TOP;
    let low = clamp(1.0 - a.sun.alt / 18.0, 0.0, 1.0);
    let rad = 0.048 + low * 0.032;
    let glow = rad * (1.85 + low * 0.65);
    let min_col = ((cx - glow / aspect) * cols).floor() as i64;
    let max_col = ((cx + glow / aspect) * cols).ceil() as i64;
    let min_row = ((cy - glow) * rows).floor() as i64;
    let max_row = (((cy + glow) * rows).ceil() as i64).min(horizon - 1);
    for row in min_row..=max_row {
        let ny = (row as f64 + 0.5) / rows;
        for col in min_col..=max_col {
            let nx = (col as f64 + 0.5) / cols;
            let dx = (nx - cx) * aspect;
            let dy = ny - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= rad {
                let t = clamp(1.0 - dist / rad, 0.0, 1.0);
                let ch = if t > 0.72 {
                    '@'
                } else if t > 0.45 {
                    '8'
                } else {
                    'o'
                };
                grid.write(col, row, ch, p.celestial, 95.0);
            } else if dist <= glow && (col + row) % 2 == 0 {
                let g = 1.0 - (dist - rad) / (glow - rad);
                if g > 0.25 {
                    grid.write(col, row, if g > 0.6 { ':' } else { '.' }, p.celestial, 97.5);
                }
            }
        }
    }
}

fn draw_moon(grid: &mut Grid, p: &Palette, a: &Astro, cols: f64, rows: f64, horizon: i64) {
    let aspect = (cols * CELL_ASPECT) / rows;
    let cx = a.moon.x;
    let cy = a.moon.y * YARD_TOP;
    let rad = 0.05;
    let glow = rad * 1.8;
    let elong = a.moon_phase * std::f64::consts::TAU;
    let min_col = ((cx - glow / aspect) * cols).floor() as i64;
    let max_col = ((cx + glow / aspect) * cols).ceil() as i64;
    let min_row = ((cy - glow) * rows).floor() as i64;
    let max_row = (((cy + glow) * rows).ceil() as i64).min(horizon - 1);
    for row in min_row..=max_row {
        let ny = (row as f64 + 0.5) / rows;
        for col in min_col..=max_col {
            let nx = (col as f64 + 0.5) / cols;
            let dx = (nx - cx) * aspect;
            let dy = ny - cy;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= rad {
                let sx = dx / rad;
                let sy = dy / rad;
                let sz = (1.0 - sx * sx - sy * sy).max(0.0).sqrt();
                let lit = sx * elong.sin() - sz * elong.cos();
                if lit > 0.04 {
                    let ch = if lit > 0.62 {
                        '@'
                    } else if lit > 0.34 {
                        '8'
                    } else if lit > 0.16 {
                        'S'
                    } else {
                        'o'
                    };
                    grid.write(col, row, ch, p.celestial, 95.0);
                } else if dist > rad * 0.78 && (col + row) % 2 == 0 {
                    grid.write(col, row, '.', p.celestial, 97.5);
                }
            } else if dist <= glow && a.moon_illum > 0.12 && (col + row) % 2 == 0 {
                let g = 1.0 - (dist - rad) / (glow - rad);
                if g > 0.28 {
                    grid.write(col, row, if g > 0.58 { ':' } else { '.' }, p.celestial, 97.5);
                }
            }
        }
    }
}

// ── main ─────────────────────────────────────────────────────────────────

struct Config {
    still: bool,
    plain: bool,
    theme: Option<String>,
    time: Option<String>,
    lat: f64,
    lon: f64,
    tz: f64,
    size: Option<(usize, usize)>,
    dog_only: bool,
    coat: String,
    behavior: Option<String>,
    toss: Option<(f64, f64)>,
    sim: f64,
    weather: Option<String>,
    weather_report: bool,
    seed: u32,
}

fn parse_args() -> Config {
    let mut cfg = Config {
        still: false,
        plain: false,
        theme: None,
        time: None,
        lat: 35.6762,
        lon: 139.6503,
        tz: 540.0,
        size: None,
        dog_only: false,
        coat: "aka".to_string(),
        behavior: None,
        toss: None,
        sim: 0.0,
        weather: None,
        weather_report: false,
        seed: 1,
    };
    for arg in std::env::args().skip(1) {
        if arg == "--still" {
            cfg.still = true;
        } else if arg == "--weather-report" {
            cfg.weather_report = true;
        } else if arg == "--plain" {
            cfg.plain = true;
        } else if let Some(v) = arg.strip_prefix("--theme=") {
            cfg.theme = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--time=") {
            cfg.time = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--lat=") {
            cfg.lat = v.parse().unwrap_or(cfg.lat);
        } else if let Some(v) = arg.strip_prefix("--lon=") {
            cfg.lon = v.parse().unwrap_or(cfg.lon);
        } else if let Some(v) = arg.strip_prefix("--tz=") {
            cfg.tz = v.parse().unwrap_or(cfg.tz);
        } else if arg == "--dog" {
            cfg.dog_only = true;
        } else if let Some(v) = arg.strip_prefix("--coat=") {
            cfg.coat = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--behavior=") {
            cfg.behavior = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--toss=") {
            let p: Vec<&str> = v.split(',').collect();
            if p.len() == 2 {
                if let (Ok(x), Ok(z)) = (p[0].parse(), p[1].parse()) {
                    cfg.toss = Some((x, z));
                }
            }
        } else if let Some(v) = arg.strip_prefix("--seed=") {
            cfg.seed = v.parse().unwrap_or(1);
        } else if let Some(v) = arg.strip_prefix("--weather=") {
            cfg.weather = Some(v.to_string());
        } else if let Some(v) = arg.strip_prefix("--sim=") {
            cfg.sim = v.parse().unwrap_or(0.0);
        } else if let Some(v) = arg.strip_prefix("--size=") {
            let parts: Vec<&str> = v.split('x').collect();
            if parts.len() == 2 {
                if let (Ok(c), Ok(r)) = (parts[0].parse(), parts[1].parse()) {
                    cfg.size = Some((c, r));
                }
            }
        }
    }
    cfg
}

fn now_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as f64
}

fn apply_time(mut ms: f64, time: &str, tz: f64) -> f64 {
    let parts: Vec<&str> = time.split(':').collect();
    if parts.len() != 2 {
        return ms;
    }
    let (Ok(h), Ok(m)) = (parts[0].parse::<i64>(), parts[1].parse::<i64>()) else {
        return ms;
    };
    let target = (h * 60 + m) as f64;
    let current = (ms / 60_000.0 + tz).rem_euclid(1440.0);
    let mut delta = target - current;
    if delta > 720.0 {
        delta -= 1440.0;
    }
    if delta < -720.0 {
        delta += 1440.0;
    }
    ms += delta * 60_000.0;
    ms
}

fn plain_frame(grid: &Grid, out: &mut String) {
    for row in 0..grid.rows {
        for col in 0..grid.cols {
            out.push(grid.cells[row * grid.cols + col].ch);
        }
        out.push('\n');
    }
}

fn main() -> io::Result<()> {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!(
            "ascii-shiba — terminal shiba on a live Tokyo sky\n\n\
             USAGE: ascii-shiba [options]\n\n\
             OPTIONS:\n\
             \x20 --theme=night|sunset|day|morning   pin the palette\n\
             \x20 --time=HH:MM                        pin the local clock\n\
             \x20 --weather=auto|clear|cloudy|rain|snow\n\
             \x20 --coat=aka|kuro|shiro|goma          coat colour\n\
             \x20 --lat= --lon= --tz=                 another location\n\
             \x20 --size=COLSxROWS                    explicit grid size\n\
             \x20 --still [--plain] [--dog] [--behavior=stand|sit|nap|sniff]\n\
             \x20 --toss=x,z --sim=SECONDS            scripted fetch in a still\n\n\
             KEYS: q/Esc quit, t theme, w weather, v visitor\n\
             MOUSE: click ground to throw, click the dog to pet"
        );
        return Ok(());
    }
    let cfg = parse_args();
    if cfg.weather_report {
        match weather::fetch(cfg.lat, cfg.lon) {
            Some(w) => println!(
                "live kind={:?} cloud={:.2} temp={:?}",
                w.kind, w.cloud, w.temp
            ),
            None => println!("fetch failed"),
        }
        return Ok(());
    }
    let base_ms = match &cfg.time {
        Some(t) => apply_time(now_ms(), t, cfg.tz),
        None => now_ms(),
    };
    let astro = compute_astro(base_ms, cfg.lat, cfg.lon, cfg.tz);
    let theme = cfg.theme.clone().unwrap_or_else(|| astro.theme.to_string());
    let light_dir = {
        let body = if astro.sun.alt > -4.0 {
            Some(&astro.sun)
        } else if astro.moon.alt > 0.0 {
            Some(&astro.moon)
        } else {
            None
        };
        match body {
            Some(b) => {
                let horiz = ((b.x - 0.5) * 1.9).clamp(-0.88, 0.88);
                let elev = (b.alt / 65.0).clamp(0.14, 0.92);
                let forward = 0.48;
                let len = (horiz * horiz + elev * elev + forward * forward).sqrt();
                [horiz / len, elev / len, forward / len]
            }
            None => [-0.34, 0.72, 0.6],
        }
    };
    let pal = palette(&theme);
    let mut sky = new_sky();

    let mut weather = weather::manual(weather::Kind::Clear);
    let mut weather_rx: Option<std::sync::mpsc::Receiver<Option<weather::Weather>>> = None;
    match cfg.weather.as_deref() {
        Some(k) if k != "auto" => {
            if let Some(kind) = weather::parse_kind(k) {
                weather = weather::manual(kind);
            }
        }
        _ => {
            let (tx, rx) = std::sync::mpsc::channel();
            let (lat, lon) = (cfg.lat, cfg.lon);
            std::thread::spawn(move || {
                let _ = tx.send(weather::fetch(lat, lon));
            });
            weather_rx = Some(rx);
        }
    }

    if std::env::var("ASCII_SHIBA_DEBUG_LIGHT").is_ok() {
        eprintln!(
            "sun alt {:.2} x {:.4} | moon alt {:.2} x {:.4} | light {:?}",
            astro.sun.alt, astro.sun.x, astro.moon.alt, astro.moon.x, light_dir
        );
    }
    let (cols, rows) = match cfg.size {
        Some(s) => s,
        None => match terminal::size() {
            Ok((c, r)) => (c as usize, r as usize),
            Err(_) => (100, 40),
        },
    };
    let (mut cols, mut rows) = (if cols < 20 { 100 } else { cols }, if rows < 8 { 40 } else { rows });
    let mut grid = Grid::new(cols, rows);
    let mut sky_grid = Grid::new(cols, rows);
    let mut sky_tick: u32 = 0;
    let mut actor = shiba::Actor::new(0.78, 0.6, std::f64::consts::PI - 0.22);
    let seed_state = shiba::seed_state(cfg.seed);
    actor.time = seed_state.0;
    actor.cruise = seed_state.1;
    actor.blink_timer = seed_state.2;
    actor.timer = seed_state.4;
    if let Ok(v) = std::env::var("ASCII_SHIBA_ACTOR_TIME") {
        if let Ok(t) = v.parse() {
            actor.time = t;
        }
    }
    if theme == "night" {
        actor.behavior = shiba::Behavior::Nap;
        actor.timer = 30.0;
    }
    if let Some((x, z)) = cfg.toss {
        actor.ball.toss(x, z);
        actor.fetch = shiba::Fetch::Alert;
        actor.fetch_timer = 0.35;
        for _ in 0..((cfg.sim.max(0.1) * 30.0) as usize) {
            actor.update(1.0 / 30.0, &theme, cols as f64, rows as f64);
        }
        if std::env::var("ASCII_SHIBA_DEBUG").is_ok() {
            let p = actor.pose();
            eprintln!(
                "sim {:.1}s x {:.3} z {:.3} ball=({:.2},{:.2}) heading {:.2} fetch {:?} speed {:.2} paws fr=({:.2},{:.2}) fl=({:.2},{:.2}) hr=({:.2},{:.2}) hl=({:.2},{:.2})",
                cfg.sim, actor.x, actor.z, actor.ball.x, actor.ball.z, actor.heading, actor.fetch, actor.speed,
                p.front_right.paw.x, p.front_right.paw.z,
                p.front_left.paw.x, p.front_left.paw.z,
                p.hind_right.paw.x, p.hind_right.paw.z,
                p.hind_left.paw.x, p.hind_left.paw.z
            );
            let fw = actor.feet_world();
            eprintln!(
                "  feet w: fr=({:.3},{:.3},{:.2}) fl=({:.3},{:.3},{:.2}) hr=({:.3},{:.3},{:.2}) hl=({:.3},{:.3},{:.2})",
                fw[0].0, fw[0].1, fw[0].2, fw[1].0, fw[1].1, fw[1].2,
                fw[2].0, fw[2].1, fw[2].2, fw[3].0, fw[3].1, fw[3].2
            );
        }
    } else if let Some(b) = &cfg.behavior {
        match b.as_str() {
            "sit" => {
                actor.behavior = shiba::Behavior::Sit;
                actor.sit = 1.0;
            }
            "nap" => {
                actor.behavior = shiba::Behavior::Nap;
                actor.nap = 1.0;
            }
            "sniff" => {
                actor.behavior = shiba::Behavior::Sniff;
                actor.sniff = 1.0;
            }
            _ => {
                actor.behavior = shiba::Behavior::Trot;
                actor.speed = 0.0;
            }
        }
        actor.snap_still();
    } else {
        // Settle the pose blends before the first frame.
        for _ in 0..90 {
            actor.update(1.0 / 30.0, &theme, cols as f64, rows as f64);
        }
    }
    if !cfg.dog_only {
        render_sky(&mut sky_grid, &pal, &astro, &sky, 0.0, &weather);
        grid.cells.clone_from_slice(&sky_grid.cells);
    }
    shiba::render_dog(&mut grid, &actor, cols, rows, &theme, &cfg.coat, light_dir, 1.0);

    if cfg.still {
        let mut out = String::new();
        if cfg.plain {
            plain_frame(&grid, &mut out);
        } else {
            full_frame(&grid, &mut out, pal.bg);
        }
        print!("{}", out);
        return Ok(());
    }

    let mut stdout = io::stdout();
    terminal::enable_raw_mode()?;
    stdout.write_all(b"\x1b[?7l")?;
    execute!(
        stdout,
        terminal::EnterAlternateScreen,
        cursor::Hide,
        event::EnableMouseCapture,
        terminal::Clear(terminal::ClearType::All)
    )?;

    let mut visitor: Option<shiba::Actor> = None;
    let mut visitor_cooldown = 60.0;
    let mut visitor_life = 0.0;
    let mut visitor_phase: u8 = 0;
    let mut visitor_timer = 0.0;
    let mut last_weather_fetch = Instant::now();

    let mut prev = Grid::new(cols, rows);
    let mut buf = String::new();
    full_frame(&grid, &mut buf, pal.bg);
    stdout.write_all(buf.as_bytes())?;
    stdout.flush()?;
    prev.cells.clone_from_slice(&grid.cells);

    let start = Instant::now();
    let mut last = Instant::now();
    let mut dirty_theme = false;

    loop {
        if let Some(rx) = &weather_rx {
            if let Ok(Some(w)) = rx.try_recv() {
                weather = w;
                weather_rx = None;
                sky_tick = 0;
            }
        }
        if weather_rx.is_none() && last_weather_fetch.elapsed() > Duration::from_secs(900) {
            let (tx, rx) = std::sync::mpsc::channel();
            let (lat, lon) = (cfg.lat, cfg.lon);
            std::thread::spawn(move || {
                let _ = tx.send(weather::fetch(lat, lon));
            });
            weather_rx = Some(rx);
            last_weather_fetch = Instant::now();
        }
        if event::poll(Duration::from_millis(8))? {
            match event::read()? {
                Event::Key(k) => match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('t') => dirty_theme = true,
                    KeyCode::Char('v') => {
                        if visitor.is_none() {
                            let mut a = shiba::Actor::new(0.12, 0.5, 0.0);
                            a.behavior = shiba::Behavior::Trot;
                            a.target_x = 0.5;
                            a.target_z = 0.62;
                            visitor = Some(a);
                            visitor_life = 25.0;
                            visitor_phase = 0;
                            visitor_timer = 4.0;
                        }
                    }
                    KeyCode::Char('w') => {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (lat, lon) = (cfg.lat, cfg.lon);
                        std::thread::spawn(move || {
                            let _ = tx.send(weather::fetch(lat, lon));
                        });
                        weather_rx = Some(rx);
                    }
                    _ => {}
                },
                Event::Mouse(m) => match m.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        let nx = m.column as f64 / cols as f64;
                        let ny = m.row as f64 / rows as f64;
                        let scale = shiba::scale_px(
                            cols as f64 * shiba::CELL_W,
                            rows as f64 * shiba::CELL_H,
                            actor.z,
                            1.0,
                        ) / shiba::CELL_H;
                        let gx = actor.x * cols as f64;
                        let gy = shiba::yard_z_to_row(actor.z, rows as f64) - scale * 0.45;
                        let dx = m.column as f64 - gx;
                        let dy = m.row as f64 - gy;
                        if dx * dx + dy * dy < (scale * 0.9) * (scale * 0.9) {
                            actor.pet_timer = 1.4;
                        } else {
                            let z = shiba::row_to_yard_z(m.row as f64, rows as f64);
                            actor.ball.toss(nx, z);
                            actor.fetch = shiba::Fetch::Alert;
                            actor.fetch_timer = 0.35;
                        }
                        actor.pointer = Some((nx, ny));
                    }
                    MouseEventKind::Moved => {
                        actor.pointer = Some((
                            m.column as f64 / cols as f64,
                            m.row as f64 / rows as f64,
                        ));
                    }
                    _ => {}
                },
                Event::Resize(w, h) => {
                    let (w, h) = (w as usize, h as usize);
                    cols = w;
                    rows = h;
                    grid = Grid::new(w, h);
                    prev = Grid::new(w, h);
                    sky_grid = Grid::new(w, h);
                    render_sky(&mut sky_grid, &pal, &astro, &sky, start.elapsed().as_secs_f64(), &weather);
                    grid.cells.clone_from_slice(&sky_grid.cells);
                    let mut cast: Vec<(&shiba::Actor, &str)> = vec![(&actor, cfg.coat.as_str())];
                    if let Some(v) = &visitor {
                        cast.push((v, "kuro"));
                    }
                    cast.sort_by(|a, b| a.0.z.partial_cmp(&b.0.z).unwrap_or(std::cmp::Ordering::Equal));
                    for (a, coat) in cast {
                        shiba::render_dog(&mut grid, a, w, h, &theme, coat, light_dir, 1.0);
                    }
                    buf.clear();
                    full_frame(&grid, &mut buf, pal.bg);
                    stdout.write_all(buf.as_bytes())?;
                    stdout.flush()?;
                    prev.cells.clone_from_slice(&grid.cells);
                    last = Instant::now();
                }
                _ => {}
            }
        }

        // Some terminals/tmux setups drop SIGWINCH; poll the size as a fallback.
        if let Ok((c, r)) = terminal::size() {
            let (c, r) = (c as usize, r as usize);
            if c != cols || r != rows {
                cols = c;
                rows = r;
                grid = Grid::new(c, r);
                prev = Grid::new(c, r);
                sky_grid = Grid::new(c, r);
                render_sky(&mut sky_grid, &pal, &astro, &sky, start.elapsed().as_secs_f64(), &weather);
                grid.cells.clone_from_slice(&sky_grid.cells);
                shiba::render_dog(&mut grid, &actor, c, r, &theme, &cfg.coat, light_dir, 1.0);
                buf.clear();
                full_frame(&grid, &mut buf, pal.bg);
                stdout.write_all(buf.as_bytes())?;
                stdout.flush()?;
                prev.cells.clone_from_slice(&grid.cells);
                last = Instant::now();
            }
        }

        if last.elapsed() >= Duration::from_millis(33) {
            if dirty_theme {
                dirty_theme = false;
                sky_grid.clear();
                render_sky(&mut sky_grid, &pal, &astro, &sky, start.elapsed().as_secs_f64(), &weather);
                grid.cells.clone_from_slice(&sky_grid.cells);
                buf.clear();
                full_frame(&grid, &mut buf, pal.bg);
                stdout.write_all(buf.as_bytes())?;
                prev.cells.clone_from_slice(&grid.cells);
            }
            let t = start.elapsed().as_secs_f64();
            let dt = last.elapsed().as_secs_f64();
            actor.update(dt, &theme, cols as f64, rows as f64);
            if let Some(v) = &mut visitor {
                v.update(dt, &theme, cols as f64, rows as f64);
                visitor_life -= dt;
                visitor_timer -= dt;
                if visitor_phase == 1 {
                    v.target_x = (actor.x + 0.12).clamp(0.15, 0.85);
                    v.target_z = (actor.z + 0.05).clamp(0.3, 0.85);
                }
                if visitor_timer <= 0.0 {
                    match visitor_phase {
                        0 => {
                            visitor_phase = 1;
                            visitor_timer = 12.0;
                            v.target_x = 0.35 + (v.z * 37.0).fract() * 0.3;
                            v.target_z = 0.45 + (v.x * 53.0).fract() * 0.25;
                        }
                        1 => {
                            visitor_phase = 2;
                            visitor_timer = 5.0;
                            v.target_x = 0.98;
                            v.target_z = 0.55;
                        }
                        _ => {
                            visitor = None;
                        }
                    }
                }
                if visitor_life <= 0.0 {
                    visitor = None;
                }
            }
            if visitor.is_none() {
                visitor_cooldown -= dt;
                if visitor_cooldown <= 0.0 {
                    let mut a = shiba::Actor::new(0.12, 0.5, 0.0);
                    a.behavior = shiba::Behavior::Trot;
                    a.target_x = 0.5;
                    a.target_z = 0.62;
                    visitor = Some(a);
                    visitor_life = 25.0;
                    visitor_phase = 0;
                    visitor_timer = 4.0;
                    visitor_cooldown = 300.0;
                }
            }
            sky.tick(dt, weather.kind);
            sky_tick = sky_tick.wrapping_add(1);
            if sky_tick % 6 == 0 {
                sky_grid.clear();
                render_sky(&mut sky_grid, &pal, &astro, &sky, t, &weather);
            }
            if let Some(v) = &mut visitor {
                shiba::resolve_overlap(&mut actor, v, cols as f64, rows as f64);
            }
            grid.cells.clone_from_slice(&sky_grid.cells);
            let mut cast: Vec<(&shiba::Actor, &str)> = vec![(&actor, cfg.coat.as_str())];
            if let Some(v) = &visitor {
                cast.push((v, "kuro"));
            }
            cast.sort_by(|a, b| a.0.z.partial_cmp(&b.0.z).unwrap_or(std::cmp::Ordering::Equal));
            for (a, coat) in cast {
                shiba::render_dog(&mut grid, a, cols, rows, &theme, coat, light_dir, 1.0);
            }
            buf.clear();
            diff_frame(&grid, &prev, &mut buf);
            if !buf.is_empty() {
                stdout.write_all(buf.as_bytes())?;
                stdout.flush()?;
                prev.cells.clone_from_slice(&grid.cells);
            }
            last = Instant::now();
        }
    }

    stdout.write_all(b"\x1b[?7h")?;
    execute!(
        stdout,
        cursor::Show,
        event::DisableMouseCapture,
        terminal::LeaveAlternateScreen
    )?;
    terminal::disable_raw_mode()?;
    Ok(())
}
