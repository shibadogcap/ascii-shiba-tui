//! Shiba SDF, pose rig and cell renderer — ported from the TypeScript engine.

use crate::{Grid, Rgb};

#[derive(Clone, Copy, Default)]
pub struct V3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

fn v3(x: f64, y: f64, z: f64) -> V3 {
    V3 { x, y, z }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

const PAW_Y: f64 = 0.035;
const YARD_TOP: f64 = 0.45;
const YARD_BOT: f64 = 0.89;
const PERSP: f64 = 1.38;
const CAM_PITCH: f64 = 0.31;
const CAM_COS: f64 = 0.95233;
const CAM_SIN: f64 = 0.30506;

#[derive(Clone, Copy)]
pub struct Coat {
    pub primary: Rgb,
    pub highlight: Rgb,
    pub shadow: Rgb,
    pub urajiro: Rgb,
    pub ear_inner: Rgb,
    pub ink: Rgb,
    pub brow: Rgb,
    pub collar: Rgb,
    pub bell: Rgb,
    pub tongue: Rgb,
}

pub struct Light {
    pub is_dark: bool,
    pub dir: [f64; 3],
    pub rim: Rgb,
    pub rim_strength: f64,
    pub mono_ink: Rgb,
}


pub fn light_for(theme: &str) -> Light {
    match theme {
        "night" => Light {
            is_dark: true,
            dir: [-0.46, 0.68, 0.56],
            rim: (174, 208, 248),
            rim_strength: 0.45,
            mono_ink: (228, 232, 240),
        },
        "sunset" => Light {
            is_dark: true,
            dir: [-0.56, 0.28, 0.32],
            rim: (255, 174, 96),
            rim_strength: 0.52,
            mono_ink: (248, 224, 200),
        },
        "morning" => Light {
            is_dark: false,
            dir: [0.68, 0.42, 0.6],
            rim: (248, 184, 112),
            rim_strength: 0.3,
            mono_ink: (38, 36, 42),
        },
        _ => Light {
            is_dark: false,
            dir: [-0.34, 0.78, 0.52],
            rim: (255, 250, 238),
            rim_strength: 0.2,
            mono_ink: (28, 36, 46),
        },
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Eye {
    Open,
    Blink,
    Happy,
    Sleep,
}

pub struct FrontLeg {
    pub root: V3,
    pub elbow: V3,
    pub paw: V3,
}

pub struct HindLeg {
    pub root: V3,
    pub stifle: V3,
    pub hock: V3,
    pub paw: V3,
}

pub struct Pose {
    pub heading: f64,
    pub hip: V3,
    pub waist: V3,
    pub chest: V3,
    pub neck_mid: V3,
    pub head: V3,
    pub head_pitch: f64,
    pub head_yaw: f64,
    pub ear_tilt: f64,
    pub ear_twitch: f64,
    pub tail_base: V3,
    pub tail_pitch: f64,
    pub tail_wag: f64,
    pub tail_curl: f64,
    pub front_right: FrontLeg,
    pub front_left: FrontLeg,
    pub hind_right: HindLeg,
    pub hind_left: HindLeg,
    pub eye: Eye,
    pub tongue: f64,
    pub cheek_squish: f64,
    pub breath: f64,
    pub nap: f64,
    pub sit: f64,
}

#[derive(Clone, Copy)]
pub struct Foot {
    sock_x: f64,
    sock_z: f64,
    wx: f64,
    wz: f64,
    wy: f64,
    start_x: f64,
    start_z: f64,
    target_x: f64,
    target_z: f64,
    step: f64,
    dur: f64,
    lift: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fetch {
    Idle,
    Alert,
    Chasing,
    Pickup,
    Returning,
    Presenting,
}

#[derive(Clone, Copy)]
pub struct Ball {
    pub active: bool,
    pub x: f64,
    pub z: f64,
    pub h: f64,
    pub vx: f64,
    pub vz: f64,
    pub vh: f64,
    pub caught: bool,
}

impl Ball {
    pub fn new() -> Self {
        Ball { active: false, x: 0.5, z: 0.9, h: 0.0, vx: 0.0, vz: 0.0, vh: 0.0, caught: false }
    }
    pub fn toss(&mut self, x: f64, z: f64) {
        let (sx, sz, t, g) = (0.5, 0.98, 0.52, 1.65);
        // Keep the landing spot inside the yard so the ball does not hit the back wall
        // and fire back toward the camera mid-fetch.
        let x = x.clamp(0.15, 0.85);
        let z = z.clamp(0.24, 0.85);
        self.active = true;
        self.caught = false;
        self.x = sx;
        self.z = sz;
        self.h = 0.16;
        self.vx = (x - sx) / t;
        self.vz = (z - sz) / t;
        self.vh = (0.5 * g * t * t - 0.16) / t;
    }
    pub fn update(&mut self, dt: f64) {
        if !self.active || self.caught {
            return;
        }
        self.vh -= 1.65 * dt;
        self.x += self.vx * dt;
        self.z += self.vz * dt;
        self.h += self.vh * dt;
        if self.x < 0.08 { self.x = 0.08; self.vx = self.vx.abs() * 0.55; }
        if self.x > 0.92 { self.x = 0.92; self.vx = -self.vx.abs() * 0.55; }
        if self.z < 0.08 { self.z = 0.08; self.vz = self.vz.abs() * 0.3; }
        if self.z > 0.94 { self.z = 0.94; self.vz = -self.vz.abs() * 0.55; }
        if self.h <= 0.0 {
            self.h = 0.0;
            self.vh = self.vh.abs() * 0.48;
            let drag = (-3.4 * dt).exp();
            self.vx *= drag;
            self.vz *= drag;
            if self.vh < 0.06 { self.vh = 0.0; }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Behavior {
    Trot,
    Sit,
    Nap,
    Sniff,
    Stretch,
}

/// mulberry32, matching the engine's createRng.
pub fn mulberry32(seed: u32) -> impl FnMut() -> f64 {
    let mut s = seed;
    move || {
        s = s.wrapping_add(0x6d2b_79f5);
        let mut t = s;
        t = (t ^ (t >> 15)).wrapping_mul(1 | t);
        t = (t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t))) ^ t;
        ((t ^ (t >> 14)) as f64) / 4_294_967_296.0
    }
}

/// The engine's rng consumption before the actor (createSkyState + one call),
/// then the actor constructor's order: cruise, time, behavior, blink, ear.
pub fn seed_state(seed: u32) -> (f64, f64, f64, f64, f64) {
    let mut next = mulberry32(seed);
    for _ in 0..289 {
        next();
    }
    let cruise = 0.55 + next() * 0.28;
    let time = next() * 10.0;
    let behavior = 5.5 + next() * 5.5;
    let blink = 2.4 + next() * 4.0;
    let ear = 3.5 + next() * 5.5;
    (time, cruise, blink, ear, behavior)
}

pub struct Actor {
    pub x: f64,
    pub z: f64,
    pub world_x: f64,
    pub world_z: f64,
    pub heading: f64,
    pub speed: f64,
    pub turn_rate: f64,
    pub gait_phase: f64,
    feet: [Foot; 4],
    pub behavior: Behavior,
    pub timer: f64,
    pub gait: f64,
    pub time: f64,
    pub sit: f64,
    pub nap: f64,
    pub sniff: f64,
    pub stretch: f64,
    pub run: f64,
    pub look_yaw: f64,
    pub look_pitch: f64,
    pub wag: f64,
    pub blink: f64,
    pub blink_timer: f64,
    pub target_x: f64,
    pub target_z: f64,
    pub cruise: f64,
    pub fetch: Fetch,
    pub fetch_timer: f64,
    pub ball: Ball,
    pub pet_timer: f64,
    pub pointer: Option<(f64, f64)>,
    pub particles: Vec<(f64, f64, char, f64, f64)>,
    particle_timer: f64,
    rng: u32,
}

impl Actor {
    pub fn new(x: f64, z: f64, heading: f64) -> Self {
        Actor {
            x,
            z,
            world_x: 0.0,
            world_z: 0.0,
            heading,
            speed: 0.0,
            turn_rate: 0.0,
            gait_phase: 0.0,
            feet: {
                let ch = heading.cos();
                let sh = heading.sin();
                let mk = |sx: f64, sz: f64| Foot {
                    sock_x: sx,
                    sock_z: sz,
                    wx: sx * ch - sz * sh,
                    wz: sx * sh + sz * ch,
                    wy: PAW_Y,
                    start_x: sx * ch - sz * sh,
                    start_z: sx * sh + sz * ch,
                    target_x: sx * ch - sz * sh,
                    target_z: sx * sh + sz * ch,
                    step: 1.0,
                    dur: 0.26,
                    lift: 0.06,
                };
                [mk(0.305, 0.088), mk(0.305, -0.088), mk(-0.31, 0.092), mk(-0.31, -0.092)]
            },
            behavior: Behavior::Trot,
            timer: 4.0,
            gait: 0.0,
            time: 0.0,
            sit: 0.0,
            nap: 0.0,
            sniff: 0.0,
            stretch: 0.0,
            run: 0.0,
            look_yaw: 0.0,
            look_pitch: 0.0,
            wag: 0.4,
            blink: 0.0,
            blink_timer: 3.0,
            target_x: x,
            target_z: z,
            cruise: 0.6,
            fetch: Fetch::Idle,
            fetch_timer: 0.0,
            ball: Ball::new(),
            pet_timer: 0.0,
            pointer: None,
            particles: Vec::new(),
            particle_timer: 0.0,
            rng: 0x1234_5678,
        }
    }

    fn rand(&mut self) -> f64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f64) / (u32::MAX as f64)
    }

    fn pick_behavior(&mut self, theme: &str) {
        let r = self.rand();
        self.timer = 5.0 + self.rand() * 6.0;
        match theme {
            "night" => {
                if r < 0.7 {
                    self.behavior = Behavior::Nap;
                    self.timer = 9.0 + self.rand() * 8.0;
                } else if r < 0.85 {
                    self.behavior = Behavior::Sit;
                } else {
                    self.behavior = Behavior::Trot;
                    self.cruise = 0.42 + self.rand() * 0.18;
                }
            }
            "sunset" => {
                if r < 0.45 {
                    self.behavior = Behavior::Trot;
                    self.cruise = 0.5 + self.rand() * 0.2;
                } else if r < 0.8 {
                    self.behavior = Behavior::Sit;
                } else {
                    self.behavior = Behavior::Nap;
                }
            }
            _ => {
                if r < 0.55 {
                    self.behavior = Behavior::Trot;
                    self.cruise = 0.62 + self.rand() * 0.4;
                } else if r < 0.75 {
                    self.behavior = Behavior::Sniff;
                } else if r < 0.9 {
                    self.behavior = Behavior::Sit;
                } else {
                    self.behavior = Behavior::Nap;
                }
            }
        }
        if self.behavior == Behavior::Trot {
            self.target_x = 0.12 + self.rand() * 0.76;
            self.target_z = 0.3 + self.rand() * 0.45;
        }
    }

    pub fn update(&mut self, dt: f64, theme: &str, cols: f64, rows: f64) {
        self.time += dt;
        self.ball.update(dt);
        self.pet_timer = (self.pet_timer - dt).max(0.0);
        self.fetch_timer -= dt;
        self.particle_timer -= dt;

        // Pointer gaze (never during a nap)
        if let Some((px, py)) = self.pointer {
            if self.nap < 0.5 {
                let ptr_z = row_to_yard_z(py * rows, rows);
                let dx = (px - self.x) * cols;
                let dz = (ptr_z - self.z) * rows * (YARD_BOT - YARD_TOP);
                if dx * dx + dz * dz > 1.0 {
                    let world = dz.atan2(dx);
                    let target = clamp(angle_diff(world, self.heading) * 0.6, -0.58, 0.58);
                    self.look_yaw = lerp(self.look_yaw, target, 1.0 - (-6.0 * dt).exp());
                }
                let dy = py * rows - yard_z_to_row(self.z, rows);
                let target = clamp(dy / (rows * 1.8), -0.3, 0.3);
                self.look_pitch = lerp(self.look_pitch, target, 1.0 - (-6.0 * dt).exp());
            }
        }

        let mut desired_speed = 0.0;
        let mut desired_heading = self.heading;
        let mut steer = false;
        let css_w = cols * CELL_W;
        let css_h = rows * CELL_H;
        let arrival_scale = scale_px(css_w, css_h, self.z, 1.0);

        if self.fetch != Fetch::Idle {
            let bx = (self.ball.x - self.x) * css_w;
            let z_slope = (PERSP * self.z.max(0.04).powf(PERSP - 1.0)).max(0.32);
            let bz = ((self.ball.z - self.z) * css_h * (YARD_BOT - YARD_TOP) * z_slope) / 0.68;
            let dist = (bx * bx + bz * bz).sqrt();
            match self.fetch {
                Fetch::Alert => {
                    desired_heading = bz.atan2(bx);
                    steer = true;
                    desired_speed = 0.0;
                    if self.fetch_timer <= 0.0 {
                        self.fetch = Fetch::Chasing;
                    }
                }
                Fetch::Chasing if self.ball.h >= 0.01
                    || (self.ball.vx * self.ball.vx + self.ball.vz * self.ball.vz).sqrt() >= 0.08 =>
                {
                    // Watch the ball until it has settled.
                    desired_heading = bz.atan2(bx);
                    steer = true;
                    desired_speed = 0.0;
                }
                Fetch::Chasing => {
                    // Aim where the ball will be, not where it is, so a bouncing
                    // ball does not keep swinging the bearing to the side.
                    let pred_x = (self.ball.x + self.ball.vx * 0.25).clamp(0.08, 0.92);
                    let pred_z = (self.ball.z + self.ball.vz * 0.25).clamp(0.1, 0.92);
                    let pdx = (pred_x - self.x) * css_w;
                    let pdz = ((pred_z - self.z) * css_h * (YARD_BOT - YARD_TOP) * z_slope) / 0.68;
                    let pdist = (pdx * pdx + pdz * pdz).sqrt();
                    desired_heading = pdz.atan2(pdx);
                    steer = true;
                    desired_speed = 1.7 * clamp(pdist / (arrival_scale * 1.2), 0.5, 1.0);
                    if dist < arrival_scale * 0.44 && self.ball.h < 0.1
                    {
                        self.fetch = Fetch::Pickup;
                        self.fetch_timer = 0.26;
                    }
                }
                Fetch::Pickup => {
                    if self.fetch_timer <= 0.1 && !self.ball.caught {
                        self.ball.caught = true;
                    }
                    if self.fetch_timer <= 0.0 {
                        self.fetch = Fetch::Returning;
                        self.target_x = 0.5;
                        self.target_z = 0.72;
                    }
                }
                Fetch::Returning => {
                    let dx = (self.target_x - self.x) * css_w;
                    let dz = (self.target_z - self.z) * css_h * (YARD_BOT - YARD_TOP);
                    let d = (dx * dx + dz * dz).sqrt();
                    desired_heading = dz.atan2(dx);
                    steer = true;
                    desired_speed = 0.95 * clamp(d / (arrival_scale * 1.4), 0.35, 1.0);
                    if d < arrival_scale * 0.42 {
                        self.fetch = Fetch::Presenting;
                        self.fetch_timer = 4.0;
                    }
                }
                Fetch::Presenting => {
                    let face = std::f64::consts::FRAC_PI_2;
                    self.heading += clamp(angle_diff(face, self.heading), -2.2 * dt, 2.2 * dt);
                    if self.fetch_timer <= 0.0 {
                        self.fetch = Fetch::Idle;
                        self.ball.active = false;
                        self.ball.caught = false;
                    }
                }
                Fetch::Idle => {}
            }
            // Turn first when the target is far off the nose, then run.
            if angle_diff(desired_heading, self.heading).abs() > 1.0 {
                desired_speed = 0.0;
            }
            if self.ball.caught {
                self.ball.x = self.x + self.heading.cos() * 0.05;
                self.ball.z = self.z + self.heading.sin() * 0.05;
                self.ball.h = 0.42;
            }
            self.behavior = Behavior::Trot;
        } else {
            self.timer -= dt;
            if self.timer <= 0.0 {
                self.pick_behavior(theme);
            }
            if self.behavior == Behavior::Trot {
                let dx = (self.target_x - self.x) * css_w;
                let dz = (self.target_z - self.z) * css_h * (YARD_BOT - YARD_TOP);
                let dist = (dx * dx + dz * dz).sqrt();
                if dist < arrival_scale * 0.42 {
                    let r = self.rand();
                    if r < 0.4 {
                        self.behavior = Behavior::Sniff;
                        self.timer = 3.0 + self.rand() * 3.0;
                    } else if r < 0.7 {
                        self.behavior = Behavior::Sit;
                        self.timer = 4.0 + self.rand() * 4.0;
                    } else {
                        self.target_x = 0.12 + self.rand() * 0.76;
                        self.target_z = 0.3 + self.rand() * 0.45;
                    }
                } else {
                    desired_heading = dz.atan2(dx);
                    desired_speed = self.cruise * clamp(dist / (arrival_scale * 1.4), 0.35, 1.0);
                    steer = true;
                }
            }
        }

        if self.nap > 0.75 && self.particle_timer <= 0.0 {
            self.particle_timer = 1.45 + self.rand() * 0.85;
            let gx = self.x * cols + self.heading.cos() * 5.0;
            let gy = yard_z_to_row(self.z, rows) - 8.0;
            self.particles.push((gx, gy, 'z', 0.0, 1.9));
        }
        for p in &mut self.particles {
            p.3 += dt;
            p.1 -= dt * 10.0;
        }
        self.particles.retain(|p| p.3 < p.4);

        let err = angle_diff(desired_heading, self.heading);
        // Bicycle-arc steering: the turn rate is bounded by the current speed and
        // the turn radius, so the body never spins on planted paws.
        let min_turn_radius = if self.fetch == Fetch::Chasing { 0.62 } else { 0.88 };
        // A dog pivots briskly even when it is barely moving, so the body faces the
        // target before it travels; otherwise it slides sideways along its old heading.
        let max_curvature = (self.speed / min_turn_radius).max(1.6);
        let target_turn = clamp(err * 2.1, -max_curvature, max_curvature);
        self.turn_rate = lerp(self.turn_rate, target_turn, 1.0 - (-4.8 * dt).exp());
        self.heading += self.turn_rate * dt;

        self.speed = lerp(self.speed, desired_speed, 1.0 - (-4.0 * dt).exp());
        let scale = arrival_scale;
        let yard_w = css_w.max(1.0);
        let yard_h = (css_h * (YARD_BOT - YARD_TOP)).max(1.0);
        let z_slope = (PERSP * self.z.max(0.04).powf(PERSP - 1.0)).max(0.32);
        let prev_x = self.x;
        let prev_z = self.z;
        let travel = self.speed * dt;
        let dist_px = travel * scale;
        self.x += self.heading.cos() * dist_px / yard_w;
        self.z += self.heading.sin() * dist_px * 0.68 / (yard_h * z_slope);
        self.x = clamp(self.x, 0.08, 0.92);
        self.z = clamp(self.z, 0.12, 0.92);

        let actual_dx = self.x - prev_x;
        let actual_dz = self.z - prev_z;
        let dx_bl = if actual_dx.abs() < 0.5 {
            actual_dx * yard_w / scale
        } else {
            self.heading.cos() * travel
        };
        let dz_bl = actual_dz * yard_h * z_slope / (scale * 0.68);
        self.world_x += dx_bl;
        self.world_z += dz_bl;
        let moved_bl = (dx_bl * dx_bl + dz_bl * dz_bl).sqrt();
        let resting = self.sit > 0.5 || self.nap > 0.5 || self.stretch > 0.5;
        self.update_feet(dt, moved_bl, resting);

        let blend = 1.0 - (-4.6 * dt).exp();
        self.sit = lerp(self.sit, if self.behavior == Behavior::Sit { 1.0 } else { 0.0 }, blend);
        self.nap = lerp(self.nap, if self.behavior == Behavior::Nap { 1.0 } else { 0.0 }, blend);
        self.sniff = lerp(self.sniff, if self.behavior == Behavior::Sniff { 1.0 } else { 0.0 }, blend);
        self.stretch = lerp(self.stretch, if self.behavior == Behavior::Stretch { 1.0 } else { 0.0 }, blend);
        self.run = lerp(self.run, clamp((self.speed - 0.8) / 0.6, 0.0, 1.0), 1.0 - (-5.0 * dt).exp());

        // Resting dogs turn toward the viewer instead of showing their back.
        let resting = matches!(self.behavior, Behavior::Nap | Behavior::Sit | Behavior::Sniff);
        if resting && self.speed < 0.3 && !steer {
            let back = -std::f64::consts::FRAC_PI_2;
            let off = angle_diff(self.heading, back);
            let limit = 1.1;
            if off.abs() < limit {
                let toward = if off >= 0.0 { back + limit } else { back - limit };
                self.heading += clamp(angle_diff(toward, self.heading), -2.6 * dt, 2.6 * dt);
            }
        }

        self.look_yaw = lerp(self.look_yaw, 0.0, 1.0 - (-3.0 * dt).exp());
        self.look_pitch = lerp(self.look_pitch, if self.behavior == Behavior::Nap { -0.2 } else { 0.0 }, 1.0 - (-3.0 * dt).exp());
        self.wag = lerp(self.wag, 0.35 + self.speed * 0.2, 1.0 - (-2.0 * dt).exp());

        self.blink_timer -= dt;
        if self.blink_timer <= 0.0 {
            self.blink = 0.14;
            self.blink_timer = 2.8 + self.rand() * 4.4;
        }
        if self.blink > 0.0 {
            self.blink = (self.blink - dt).max(0.0);
        }
    }

    /// The engine's `still: true` stride snapshot (snapBlendsToBehavior).
    pub fn snap_still(&mut self) {
        let ch = self.heading.cos();
        let sh = self.heading.sin();
        let trot = self.behavior == Behavior::Trot;
        let offsets: [f64; 4] = if trot {
            [0.09, -0.05, -0.06, 0.09]
        } else {
            [0.02, -0.02, -0.02, 0.02]
        };
        for i in 0..4 {
            let f = &self.feet[i];
            let lx = f.sock_x + offsets[i];
            let wx = self.world_x + lx * ch - f.sock_z * sh;
            let wz = self.world_z + lx * sh + f.sock_z * ch;
            let wy = if i == 1 && trot { PAW_Y + 0.045 } else { PAW_Y };
            let f = &mut self.feet[i];
            f.wx = wx;
            f.wz = wz;
            f.wy = wy;
            f.step = 1.0;
        }
    }

    fn launch_step(&mut self, idx: usize, settle: bool, cycle_dist: f64, swing_duty: f64, foot_travel: f64) {
        let dur = if settle {
            0.2
        } else {
            clamp((cycle_dist * swing_duty) / self.speed.max(0.34), 0.16, 0.32)
        };
        let lift = if settle {
            0.036
        } else {
            lerp(0.062, 0.135, clamp(self.speed / 1.95, 0.0, 1.0))
        };
        let reach = if settle {
            0.0
        } else {
            (foot_travel * 0.52 + if idx < 2 { 0.018 } else { 0.0 }).min(0.23)
        };
        let pred_h = self.heading + self.turn_rate * dur;
        let mid_h = self.heading + self.turn_rate * dur * 0.5;
        let travel = if settle { 0.0 } else { self.speed * dur };
        let pred_x = self.world_x + mid_h.cos() * travel;
        let pred_z = self.world_z + mid_h.sin() * travel;
        let f = &mut self.feet[idx];
        f.start_x = f.wx;
        f.start_z = f.wz;
        let sx = f.sock_x + reach;
        f.target_x = pred_x + sx * pred_h.cos() - f.sock_z * pred_h.sin();
        f.target_z = pred_z + sx * pred_h.sin() + f.sock_z * pred_h.cos();
        f.step = 0.0;
        f.dur = dur;
        f.lift = lift;
    }

    fn update_feet(&mut self, dt: f64, moved_bl: f64, resting: bool) {
        let ch = self.heading.cos();
        let sh = self.heading.sin();

        for f in &mut self.feet {
            if f.step < 1.0 {
                f.step = (f.step + dt / f.dur).min(1.0);
                let t = smoothstep(f.step);
                f.wx = lerp(f.start_x, f.target_x, t);
                f.wz = lerp(f.start_z, f.target_z, t);
                let arc = (f.step.powf(0.78) * std::f64::consts::PI).sin();
                f.wy = PAW_Y + arc * f.lift;
                if f.step >= 1.0 {
                    f.wx = f.target_x;
                    f.wz = f.target_z;
                    f.wy = PAW_Y;
                }
            }
        }

        if resting {
            let k = 1.0 - (-5.0 * dt).exp();
            for f in &mut self.feet {
                let ix = self.world_x + f.sock_x * ch - f.sock_z * sh;
                let iz = self.world_z + f.sock_x * sh + f.sock_z * ch;
                f.wx = lerp(f.wx, ix, k);
                f.wz = lerp(f.wz, iz, k);
                f.wy = PAW_Y;
                f.step = 1.0;
            }
            return;
        }

        let moving = self.speed > 0.08 || self.turn_rate.abs() > 0.14;
        let trot_mix = clamp((self.speed - 0.62) / 0.42, 0.0, 1.0);
        let swing_duty = lerp(0.32, 0.44, trot_mix);
        let foot_travel = clamp(0.28 + self.speed * 0.09, 0.3, 0.44);
        let cycle_dist = foot_travel / (1.0 - swing_duty);

        let prev_phase = self.gait_phase;
        let advance = (moved_bl + self.turn_rate.abs() * 0.1 * dt) / cycle_dist;
        self.gait_phase = (self.gait_phase + advance) % 1.0;

        let crossed = |target: f64| -> bool {
            if advance <= 1e-5 {
                return false;
            }
            let t = target.rem_euclid(1.0);
            if prev_phase <= self.gait_phase {
                t > prev_phase && t <= self.gait_phase
            } else {
                t > prev_phase || t <= self.gait_phase
            }
        };
        let triggers = [
            (0.75 + 0.25 * trot_mix) % 1.0,
            0.25 + 0.25 * trot_mix,
            0.5,
            0.0,
        ];
        let opposite = [1usize, 0, 3, 2];
        let flags = [
            crossed(triggers[0]),
            crossed(triggers[1]),
            crossed(triggers[2]),
            crossed(triggers[3]),
        ];

        if moving {
            for i in 0..4 {
                if self.feet[i].step < 1.0 {
                    continue;
                }
                let opp = opposite[i];
                if self.feet[opp].step < 0.62 && self.speed < 1.55 {
                    continue;
                }
                let ideal_x = self.world_x + self.feet[i].sock_x * ch - self.feet[i].sock_z * sh;
                let ideal_z = self.world_z + self.feet[i].sock_x * sh + self.feet[i].sock_z * ch;
                let err = ((self.feet[i].wx - ideal_x).powi(2) + (self.feet[i].wz - ideal_z).powi(2)).sqrt();
                let gate = if self.speed < 0.1 { foot_travel * 0.45 } else { foot_travel * 0.85 };
                if flags[i] || err > gate {
                    self.launch_step(i, false, cycle_dist, swing_duty, foot_travel);
                }
            }
        } else {
            let airborne = self.feet.iter().any(|f| f.step < 1.0);
            if !airborne {
                let mut worst_idx = -1i32;
                let mut worst_err = 0.065;
                for i in 0..4 {
                    let ideal_x = self.world_x + self.feet[i].sock_x * ch - self.feet[i].sock_z * sh;
                    let ideal_z = self.world_z + self.feet[i].sock_x * sh + self.feet[i].sock_z * ch;
                    let err = ((self.feet[i].wx - ideal_x).powi(2) + (self.feet[i].wz - ideal_z).powi(2)).sqrt();
                    if err > worst_err {
                        worst_err = err;
                        worst_idx = i as i32;
                    }
                }
                if worst_idx != -1 {
                    self.launch_step(worst_idx as usize, true, cycle_dist, swing_duty, foot_travel);
                }
            }
        }

        for f in &mut self.feet {
            let ideal_x = self.world_x + f.sock_x * ch - f.sock_z * sh;
            let ideal_z = self.world_z + f.sock_x * sh + f.sock_z * ch;
            let dx = f.wx - ideal_x;
            let dz = f.wz - ideal_z;
            let d = (dx * dx + dz * dz).sqrt();
            if d > 0.32 {
                f.wx = ideal_x + (dx / d) * 0.32;
                f.wz = ideal_z + (dz / d) * 0.32;
            }
        }
    }

    pub fn feet_world(&self) -> [(f64, f64, f64); 4] {
        let mut out = [(0.0, 0.0, 0.0); 4];
        for i in 0..4 {
            out[i] = (self.feet[i].wx, self.feet[i].wz, self.feet[i].step);
        }
        out
    }

    pub fn pose(&self) -> Pose {
        let breath = (self.time * if self.nap > 0.5 { 1.8 } else { 2.8 }).sin();
        let run = self.run;

        let mut hip_x = -0.3;
        let front_lift = (self.feet[0].wy - PAW_Y).max(self.feet[1].wy - PAW_Y);
        let hind_lift = (self.feet[2].wy - PAW_Y).max(self.feet[3].wy - PAW_Y);
        let bounce_f = front_lift * 0.14;
        let bounce_h = hind_lift * 0.12;
        let mut hip_y = 0.46 + bounce_h - run * 0.028;
        let mut chest_x = 0.22;
        let mut chest_y = 0.5 + bounce_f - run * 0.028;
        let mut head_x = 0.38 + run * 0.03;
        let mut head_y = 0.76 + bounce_f * 0.85 - run * 0.03 + breath * 0.005;
        let mut head_pitch = self.look_pitch + 0.03 - run * 0.05;

        if self.sit > 0.001 {
            let s = self.sit;
            hip_x = lerp(hip_x, -0.25, s);
            hip_y = lerp(hip_y, 0.19, s);
            chest_x = lerp(chest_x, 0.09, s);
            chest_y = lerp(chest_y, 0.46, s);
            head_x = lerp(head_x, 0.22, s);
            head_y = lerp(head_y, 0.74 + breath * 0.007, s);
            head_pitch = lerp(head_pitch, self.look_pitch + 0.05, s);
        }
        if self.nap > 0.001 {
            let n = self.nap;
            hip_x = lerp(hip_x, -0.26, n);
            hip_y = lerp(hip_y, 0.16 + breath * 0.008, n);
            chest_x = lerp(chest_x, 0.18, n);
            chest_y = lerp(chest_y, 0.18 + breath * 0.01, n);
            head_x = lerp(head_x, 0.37, n);
            head_y = lerp(head_y, 0.24 + breath * 0.006, n);
            head_pitch = lerp(head_pitch, -0.14, n);
        }
        if self.sniff > 0.001 {
            let sn = self.sniff;
            let bob = (self.time * 9.5).sin() * 0.01;
            chest_x = lerp(chest_x, 0.25, sn);
            chest_y = lerp(chest_y, 0.42, sn);
            head_x = lerp(head_x, 0.48, sn);
            head_y = lerp(head_y, 0.24 + bob, sn);
            head_pitch = lerp(head_pitch, -0.56 + bob * 1.5, sn);
        }
        if self.stretch > 0.001 {
            let st = self.stretch;
            hip_x = lerp(hip_x, -0.32, st);
            hip_y = lerp(hip_y, 0.53 + breath * 0.006, st);
            chest_x = lerp(chest_x, 0.18, st);
            chest_y = lerp(chest_y, 0.24, st);
            head_x = lerp(head_x, 0.38, st);
            head_y = lerp(head_y, 0.36 + breath * 0.008, st);
            head_pitch = lerp(head_pitch, 0.22, st);
        }

        let hip = v3(hip_x, hip_y, 0.0);
        let chest = v3(chest_x, chest_y, 0.0);
        let head = v3(head_x, head_y, 0.0);
        let waist = v3(
            (hip_x + chest_x) * 0.5,
            (hip_y + chest_y) * 0.5 + 0.014 - self.nap * 0.01,
            0.0,
        );
        let neck_mid = v3(
            lerp(chest_x, head_x, 0.52),
            lerp(chest_y, head_y, 0.52),
            0.0,
        );

        let ch = self.heading.cos();
        let sh = self.heading.sin();
        let foot_local = |idx: usize, front: bool, zsign: f64| -> V3 {
            let f = &self.feet[idx];
            let dwx = f.wx - self.world_x;
            let dwz = f.wz - self.world_z;
            let mut lx = dwx * ch + dwz * sh;
            let mut lz = -dwx * sh + dwz * ch;
            let mut ly = f.wy;
            if self.sit > 0.001 {
                let sx = if front { 0.21 + zsign * 0.012 } else { -0.03 + zsign * 0.012 };
                lx = lerp(lx, sx, self.sit);
                ly = lerp(ly, PAW_Y, self.sit);
                lz = lerp(lz, f.sock_z, self.sit);
            }
            if self.nap > 0.001 {
                let nx = if front { 0.35 + zsign * 0.02 } else { -0.14 };
                lx = lerp(lx, nx, self.nap);
                ly = lerp(ly, PAW_Y + 0.01, self.nap);
                lz = lerp(lz, f.sock_z, self.nap);
            }
            if self.stretch > 0.001 {
                let stx = if front { 0.51 + zsign * 0.015 } else { -0.34 + zsign * 0.015 };
                lx = lerp(lx, stx, self.stretch);
                ly = lerp(ly, PAW_Y, self.stretch);
                lz = lerp(lz, f.sock_z, self.stretch);
            }
            v3(lx, ly, lz)
        };

        let fr_t = foot_local(0, true, 1.0);
        let fl_t = foot_local(1, true, -1.0);
        let hr_t = foot_local(2, false, 1.0);
        let hl_t = foot_local(3, false, -1.0);

        let rest_gate = 1.0 - self.sit.max(self.nap).max(self.stretch);
        let fr_pro = clamp((fr_t.x - (chest_x + 0.08)) * 0.2, -0.032, 0.048) * rest_gate;
        let fl_pro = clamp((fl_t.x - (chest_x + 0.08)) * 0.2, -0.032, 0.048) * rest_gate;
        let hr_pro = clamp((hr_t.x - hip_x) * 0.14, -0.025, 0.03) * rest_gate;
        let hl_pro = clamp((hl_t.x - hip_x) * 0.14, -0.025, 0.03) * rest_gate;

        let fr_root = v3(chest_x + 0.075 + fr_pro, chest_y - 0.035, 0.088);
        let fl_root = v3(chest_x + 0.075 + fl_pro, chest_y - 0.035, -0.088);
        let hr_root = v3(hip_x - 0.01 + hr_pro, hip_y - 0.02, 0.092);
        let hl_root = v3(hip_x - 0.01 + hl_pro, hip_y - 0.02, -0.092);

        let fr = solve2(fr_root, fr_t, 0.23, 0.245);
        let fl = solve2(fl_root, fl_t, 0.23, 0.245);
        let hr = solve_canine_hind_leg(hr_root, hr_t, self.sit, self.nap);
        let hl = solve_canine_hind_leg(hl_root, hl_t, self.sit, self.nap);

        let eye = if self.nap > 0.55 {
            Eye::Sleep
        } else if self.stretch > 0.55 || self.pet_timer > 0.1 || self.fetch == Fetch::Presenting {
            Eye::Happy
        } else if self.blink > 0.0 {
            Eye::Blink
        } else {
            Eye::Open
        };

        let head_yaw = clamp(self.look_yaw, -0.72, 0.72);
        let ear_tilt = 0.06 - run * 0.26 - self.nap * 0.22 + if self.stretch > 0.5 { -0.22 } else { 0.0 };
        let tail_pitch = 0.06 + self.sniff * 0.12 + self.stretch * 0.14 - self.nap * 0.5;
        let tail_curl = lerp(1.0, 0.22, self.nap);
        let wag_freq = if self.pet_timer > 0.1 {
            9.5
        } else if self.stretch > 0.5 {
            5.2
        } else if self.sit > 0.5 {
            4.2
        } else {
            3.2
        };
        let wag_amp = (1.0 - self.nap * 0.9) * 0.05;
        let tail_wag = (self.time * wag_freq).sin() * wag_amp;
        let tail_base = v3(hip_x - 0.13, hip_y + 0.07 - self.sit * 0.02 + self.stretch * 0.03, 0.0);

        Pose {
            heading: self.heading,
            hip,
            waist,
            chest,
            neck_mid,
            head,
            head_pitch,
            head_yaw,
            ear_tilt,
            ear_twitch: 0.0,
            tail_base,
            tail_pitch,
            tail_wag,
            tail_curl,
            front_right: FrontLeg { root: fr.0, elbow: fr.1, paw: fr.2 },
            front_left: FrontLeg { root: fl.0, elbow: fl.1, paw: fl.2 },
            hind_right: hr,
            hind_left: hl,
            eye,
            tongue: if run > 0.45 { 1.0 } else { 0.0 },
            cheek_squish: 0.0,
            breath,
            nap: self.nap,
            sit: self.sit,
        }
    }
}

fn angle_diff(target: f64, current: f64) -> f64 {
    let mut d = (target - current) % std::f64::consts::TAU;
    if d > std::f64::consts::PI {
        d -= std::f64::consts::TAU;
    }
    if d < -std::f64::consts::PI {
        d += std::f64::consts::TAU;
    }
    d
}

/// Two-bone IK in the XY plane (ported from the TypeScript rig).
fn solve2(root: V3, target: V3, l1: f64, l2: f64) -> (V3, V3, V3) {
    let dx = target.x - root.x;
    let dy = target.y - root.y;
    let raw_dist = (dx * dx + dy * dy).sqrt();
    let max_reach = ((l1 + l2) * 0.99).max(0.001);
    let min_reach = (l1 - l2).abs() + 0.015;
    let dist = clamp(raw_dist, min_reach, max_reach);
    let base_angle = dy.atan2(dx);
    let cos_a = clamp((l1 * l1 + dist * dist - l2 * l2) / (2.0 * l1 * dist), -1.0, 1.0);
    let joint_angle = base_angle - cos_a.acos();
    let mid = v3(
        root.x + joint_angle.cos() * l1,
        (root.y + joint_angle.sin() * l1).max(0.055),
        lerp(root.z, target.z, 0.5),
    );
    let scale = if raw_dist > max_reach && raw_dist > 1e-4 { max_reach / raw_dist } else { 1.0 };
    let paw = v3(
        root.x + dx * scale,
        (root.y + dy * scale).max(0.032),
        target.z,
    );
    (root, mid, paw)
}

fn solve_canine_hind_leg(hip: V3, paw_target: V3, sit: f64, nap: f64) -> HindLeg {
    let fold = sit.max(nap);
    let paw_rel_x = paw_target.x - hip.x;
    let lift = (paw_target.y - PAW_Y).max(0.0);
    let femur_len = lerp(0.195, 0.165, fold);
    let femur_angle = lerp(-1.24, -0.58, fold)
        + clamp(paw_rel_x * 1.45 + lift * 1.5, -0.44, 0.56) * (1.0 - fold * 0.75);
    let stifle = v3(
        hip.x + femur_angle.cos() * femur_len,
        (hip.y + femur_angle.sin() * femur_len).max(0.1),
        hip.z * 1.03,
    );
    let lower = solve2(stifle, paw_target, 0.185, 0.195);
    HindLeg { root: hip, stifle, hock: lower.1, paw: lower.2 }
}

fn smoothstep(t: f64) -> f64 {
    let c = clamp(t, 0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

// ── SDF ──────────────────────────────────────────────────────────────────

const MAT_PRIMARY: u8 = 0;
const MAT_URAJIRO: u8 = 1;
const MAT_EAR_INNER: u8 = 2;
const MAT_INK: u8 = 3;
const MAT_BROW: u8 = 4;
const MAT_COLLAR: u8 = 5;
const MAT_BELL: u8 = 6;
const MAT_TONGUE: u8 = 7;

fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn sd_round_cone(p: V3, a: V3, b: V3, ra: f64, rb: f64) -> f64 {
    let bax = b.x - a.x;
    let bay = b.y - a.y;
    let baz = b.z - a.z;
    let pax = p.x - a.x;
    let pay = p.y - a.y;
    let paz = p.z - a.z;
    let l2 = bax * bax + bay * bay + baz * baz;
    let mut h = if l2 > 1e-6 {
        (pax * bax + pay * bay + paz * baz) / l2
    } else {
        0.0
    };
    h = clamp(h, 0.0, 1.0);
    let dx = pax - bax * h;
    let dy = pay - bay * h;
    let dz = paz - baz * h;
    (dx * dx + dy * dy + dz * dz).sqrt() - (ra + (rb - ra) * h)
}

fn sd_ellipsoid(p: V3, c: V3, rx: f64, ry: f64, rz: f64) -> f64 {
    let dx = (p.x - c.x) / rx;
    let dy = (p.y - c.y) / ry;
    let dz = (p.z - c.z) / rz;
    let k0 = (dx * dx + dy * dy + dz * dz).sqrt();
    if k0 < 1e-6 {
        return -rx.min(ry).min(rz);
    }
    let wx = dx / rx;
    let wy = dy / ry;
    let wz = dz / rz;
    let k1 = (wx * wx + wy * wy + wz * wz).sqrt();
    (k0 * (k0 - 1.0)) / k1
}

const TAIL_SEGMENTS: usize = 7;

pub struct Prepared {
    pose: Pose,
    cos_yaw: f64,
    sin_yaw: f64,
    cos_hp: f64,
    sin_hp: f64,
    cos_hy: f64,
    sin_hy: f64,
    cos_ear: f64,
    sin_ear: f64,
    tail: [(f64, f64, f64, f64); TAIL_SEGMENTS + 1],
    tail_cx: f64,
    tail_cy: f64,
    bound_x: f64,
    bound_y: f64,
    bound_r: f64,
    collar_a: V3,
    collar_b: V3,
    bell: V3,
}

pub fn prepare(pose: Pose) -> Prepared {
    let cos_yaw = pose.heading.cos();
    let sin_yaw = pose.heading.sin();
    let cos_hp = (-pose.head_pitch).cos();
    let sin_hp = (-pose.head_pitch).sin();
    let cos_hy = (-pose.head_yaw).cos();
    let sin_hy = (-pose.head_yaw).sin();
    let ear_rot = pose.ear_tilt + pose.ear_twitch;
    let cos_ear = ear_rot.cos();
    let sin_ear = ear_rot.sin();

    let mut tail = [(0.0, 0.0, 0.0, 0.0); TAIL_SEGMENTS + 1];
    let curl = pose.tail_curl;
    let rx = 0.16 * curl;
    let ry = 0.16 * curl;
    let cx = pose.tail_base.x - 0.05;
    let cy = pose.tail_base.y + 0.19 * curl;
    let cos_tp = pose.tail_pitch.cos();
    let sin_tp = pose.tail_pitch.sin();
    for i in 0..=TAIL_SEGMENTS {
        let t = i as f64 / TAIL_SEGMENTS as f64;
        let ang = -std::f64::consts::PI * 0.42 - t * std::f64::consts::PI * 1.56;
        let shrink = 1.0 - t * 0.28;
        let lx = ang.cos() * rx * shrink;
        let ly = ang.sin() * ry * shrink;
        let rxp = lx * cos_tp - ly * sin_tp;
        let ryp = lx * sin_tp + ly * cos_tp;
        let lz = (0.04 + pose.tail_wag * 0.2) * t;
        let rad = 0.062 - t * 0.024;
        tail[i] = (cx + rxp, cy + ryp, pose.tail_base.z + lz, rad);
    }

    let ndx = pose.head.x - pose.chest.x;
    let ndy = pose.head.y - pose.chest.y;
    let ndz = pose.head.z - pose.chest.z;
    let n_len = (ndx * ndx + ndy * ndy + ndz * ndz).sqrt().max(1e-6);
    let ux = ndx / n_len;
    let uy = ndy / n_len;
    let uz = ndz / n_len;
    let collar_a = v3(
        pose.neck_mid.x - ux * 0.032,
        pose.neck_mid.y - uy * 0.032,
        pose.neck_mid.z - uz * 0.032,
    );
    let collar_b = v3(
        pose.neck_mid.x + ux * 0.032,
        pose.neck_mid.y + uy * 0.032,
        pose.neck_mid.z + uz * 0.032,
    );
    let bell = v3(
        pose.neck_mid.x + uy * 0.135,
        pose.neck_mid.y - ux * 0.135,
        pose.neck_mid.z,
    );

    let mid_x = (pose.hip.x + pose.head.x) * 0.5;
    let mid_y = 0.46 - pose.nap * 0.16;
    let mid_z = pose.waist.z;
    let world_mid_x = mid_x * cos_yaw - mid_z * sin_yaw;
    let world_mid_z = mid_x * sin_yaw + mid_z * cos_yaw;

    Prepared {
        pose,
        cos_yaw,
        sin_yaw,
        cos_hp,
        sin_hp,
        cos_hy,
        sin_hy,
        cos_ear,
        sin_ear,
        tail,
        tail_cx: cx,
        tail_cy: cy,
        bound_x: world_mid_x,
        bound_y: mid_y * CAM_COS - world_mid_z * CAM_SIN,
        bound_r: 0.96,
        collar_a,
        collar_b,
        bell,
    }
}

fn eval_sdf(s: &Prepared, p: V3) -> f64 {
    let pose = &s.pose;
    let d_back = sd_round_cone(p, pose.hip, pose.waist, 0.15, 0.145);
    let d_chest = sd_round_cone(p, pose.waist, pose.chest, 0.148, 0.175);
    let mut d = smin(d_back, d_chest, 0.11);
    let brisket = v3(pose.chest.x + 0.07, pose.chest.y - 0.04, pose.chest.z);
    d = smin(d, sd_ellipsoid(p, brisket, 0.14, 0.145, 0.14), 0.09);
    let neck_a = v3(pose.chest.x + 0.02, pose.chest.y + 0.02, pose.chest.z);
    let neck_b = v3(pose.head.x - 0.02, pose.head.y - 0.04, pose.head.z);
    d = smin(d, sd_round_cone(p, neck_a, neck_b, 0.145, 0.118), 0.09);

    let hx0 = p.x - pose.head.x;
    let hy0 = p.y - pose.head.y;
    let hz0 = p.z - pose.head.z;
    if hx0 * hx0 + hy0 * hy0 + hz0 * hz0 < 0.34 {
        let hx1 = hx0 * s.cos_hy - hz0 * s.sin_hy;
        let hz = hx0 * s.sin_hy + hz0 * s.cos_hy;
        let hx = hx1 * s.cos_hp - hy0 * s.sin_hp;
        let hy = hx1 * s.sin_hp + hy0 * s.cos_hp;
        let az = hz.abs();

        let cheek_w = 0.165 * (1.0 + pose.cheek_squish * 0.16);
        let d_skull = sd_ellipsoid(v3(hx, hy, hz), v3(-0.01, 0.01, 0.0), 0.162, 0.142, cheek_w);
        let d_cheek = sd_ellipsoid(v3(hx, hy, az), v3(0.01, -0.045, 0.092), 0.105, 0.088, 0.094);
        let mut d_head = smin(d_skull, d_cheek, 0.075);

        let d_snout = sd_round_cone(
            v3(hx, hy, hz),
            v3(0.06, -0.028, 0.0),
            v3(0.265, -0.036, 0.0),
            0.092,
            0.045,
        );
        let d_jaw = sd_round_cone(
            v3(hx, hy, hz),
            v3(0.07, -0.068, 0.0),
            v3(0.225, -0.072, 0.0),
            0.062,
            0.034,
        );
        d_head = smin(d_head, smin(d_snout, d_jaw, 0.035), 0.052);

        let ex0 = hx + 0.015;
        let ey0 = hy - 0.1;
        let ez0 = az - 0.106;
        let ex = ex0 * s.cos_ear - ey0 * s.sin_ear;
        let ey = ex0 * s.sin_ear + ey0 * s.cos_ear;
        let d_ear = sd_round_cone(
            v3(ex * 1.4, ey, ez0),
            v3(0.0, 0.0, 0.0),
            v3(0.035, 0.145, 0.04),
            0.072,
            0.018,
        ) / 1.4;
        let d_scoop = sd_ellipsoid(
            v3(ex - 0.038, ey - 0.058, ez0 - 0.008),
            v3(0.0, 0.0, 0.0),
            0.028,
            0.062,
            0.034,
        );
        d_head = smin(d_head, d_ear.max(-d_scoop), 0.028);
        d_head = d_head.min(sd_ellipsoid(
            v3(hx, hy, hz),
            v3(0.285, -0.024, 0.0),
            0.034,
            0.026,
            0.034,
        ));
        if pose.tongue > 0.1 {
            let t_len = 0.072 * pose.tongue;
            d_head = d_head.min(sd_round_cone(
                v3(hx, hy, hz),
                v3(0.18, -0.075, 0.0),
                v3(0.225, -0.09 - t_len, 0.0),
                0.024,
                0.02,
            ));
        }
        d = smin(d, d_head, 0.055);
    }

    let nx0 = p.x - pose.neck_mid.x;
    let ny0 = p.y - pose.neck_mid.y;
    if nx0 * nx0 + ny0 * ny0 < 0.09 {
        let d_collar = sd_round_cone(p, s.collar_a, s.collar_b, 0.132, 0.132);
        let d_bell = ((p.x - s.bell.x).powi(2) + (p.y - s.bell.y).powi(2) + (p.z - s.bell.z).powi(2)).sqrt() - 0.032;
        d = d.min(d_collar.min(d_bell));
    }

    let tx0 = p.x - s.tail_cx;
    let ty0 = p.y - s.tail_cy;
    if tx0 * tx0 + ty0 * ty0 < 0.16 {
        let mut d_tail = 1e6;
        for i in 0..TAIL_SEGMENTS {
            let a = s.tail[i];
            let b = s.tail[i + 1];
            let seg = sd_round_cone(
                p,
                v3(a.0, a.1, a.2),
                v3(b.0, b.1, b.2),
                a.3,
                b.3,
            );
            if seg < d_tail {
                d_tail = seg;
            }
        }
        d = smin(d, d_tail, 0.045);
    }

    if p.y < pose.chest.y + 0.12 {
        let mut d_legs = 1e6_f64;
        let fr = &pose.front_right;
        let fl = &pose.front_left;
        let hr = &pose.hind_right;
        let hl = &pose.hind_left;
        if p.x > pose.waist.x - 0.12 {
            for leg in [fr, fl] {
                d_legs = d_legs.min(sd_round_cone(p, leg.root, leg.elbow, 0.068, 0.048));
                d_legs = d_legs.min(sd_round_cone(p, leg.elbow, leg.paw, 0.046, 0.036));
                d_legs = d_legs.min(sd_ellipsoid(
                    p,
                    v3(leg.paw.x + 0.025, leg.paw.y, leg.paw.z),
                    0.052,
                    0.032,
                    0.038,
                ));
            }
        }
        if p.x < pose.chest.x + 0.08 {
            for leg in [hr, hl] {
                d_legs = d_legs.min(sd_round_cone(p, leg.root, leg.stifle, 0.095, 0.064));
                d_legs = d_legs.min(sd_round_cone(p, leg.stifle, leg.hock, 0.058, 0.042));
                d_legs = d_legs.min(sd_round_cone(p, leg.hock, leg.paw, 0.04, 0.034));
                d_legs = d_legs.min(sd_ellipsoid(
                    p,
                    v3(leg.paw.x + 0.025, leg.paw.y, leg.paw.z),
                    0.052,
                    0.032,
                    0.038,
                ));
            }
        }
        if d_legs < 1e5 {
            d = smin(d, d_legs, 0.05);
        }
    }
    d
}

fn classify(s: &Prepared, p: V3) -> u8 {
    let pose = &s.pose;
    let d_bell = ((p.x - s.bell.x).powi(2) + (p.y - s.bell.y).powi(2) + (p.z - s.bell.z).powi(2)).sqrt() - 0.038;
    if d_bell < 0.012 {
        return MAT_BELL;
    }
    if sd_round_cone(p, s.collar_a, s.collar_b, 0.136, 0.136) < 0.01 {
        return MAT_COLLAR;
    }

    let hx0 = p.x - pose.head.x;
    let hy0 = p.y - pose.head.y;
    let hz0 = p.z - pose.head.z;
    if hx0 * hx0 + hy0 * hy0 + hz0 * hz0 < 0.3 {
        let hx1 = hx0 * s.cos_hy - hz0 * s.sin_hy;
        let hz = hx0 * s.sin_hy + hz0 * s.cos_hy;
        let hx = hx1 * s.cos_hp - hy0 * s.sin_hp;
        let hy = hx1 * s.sin_hp + hy0 * s.cos_hp;
        let az = hz.abs();

        if sd_ellipsoid(v3(hx, hy, hz), v3(0.285, -0.024, 0.0), 0.042, 0.034, 0.042) < 0.006 {
            return MAT_INK;
        }
        if pose.tongue > 0.1 {
            let t_len = 0.072 * pose.tongue;
            if sd_round_cone(
                v3(hx, hy, hz),
                v3(0.18, -0.075, 0.0),
                v3(0.225, -0.09 - t_len, 0.0),
                0.03,
                0.026,
            ) < 0.008
            {
                return MAT_TONGUE;
            }
        }
        match pose.eye {
            Eye::Open => {
                if sd_ellipsoid(v3(hx, hy, az), v3(0.118, 0.024, 0.084), 0.034, 0.034, 0.036) < 0.006 {
                    return MAT_INK;
                }
            }
            Eye::Happy => {
                let dx = hx - 0.112;
                let arch = 0.028 - dx * dx * 9.5;
                if dx.abs() < 0.045 && (hy - arch).abs() < 0.018 && az > 0.05 {
                    return MAT_INK;
                }
            }
            _ => {
                if (hx - 0.115).abs() < 0.042 && (hy - 0.018).abs() < 0.014 && az > 0.05 {
                    return MAT_INK;
                }
            }
        }
        if hx > 0.14 && hx < 0.25 && (hy + 0.068 - (hx - 0.19) * 0.12).abs() < 0.012 && az > 0.03 {
            return MAT_INK;
        }
        let brow_r = 0.024;
        if sd_ellipsoid(v3(hx, hy, az), v3(0.098, 0.074, 0.066), brow_r, brow_r * 0.72, brow_r) < 0.006 {
            return MAT_BROW;
        }
        let ex0 = hx + 0.015;
        let ey0 = hy - 0.1;
        let ez0 = az - 0.106;
        let ex = ex0 * s.cos_ear - ey0 * s.sin_ear;
        let ey = ex0 * s.sin_ear + ey0 * s.cos_ear;
        if ey > 0.015 && ey < 0.13 && ex > 0.002 && ez0.abs() < 0.045 {
            return MAT_EAR_INNER;
        }
        let cheek_cut = -0.008 + (hx - 0.05) * 0.04;
        if hy < cheek_cut && hx > -0.08 {
            return MAT_URAJIRO;
        }
    }

    let spine_t = clamp((p.x - pose.hip.x) / (pose.chest.x - pose.hip.x).max(0.05), 0.0, 1.0);
    let spine_y = pose.hip.y + (pose.chest.y - pose.hip.y) * spine_t;
    if p.y < 0.18 && pose.nap < 0.6 {
        return MAT_URAJIRO;
    }
    if p.x > pose.chest.x + 0.04 && p.y < pose.head.y - 0.05 && p.y > 0.14 {
        return MAT_URAJIRO;
    }
    if p.x > pose.hip.x - 0.04 && p.x < pose.chest.x + 0.14 && p.y < spine_y - 0.065 {
        return MAT_URAJIRO;
    }
    if p.x < pose.hip.x + 0.04 && p.y > pose.hip.y + 0.06 {
        let mut d_surf = 1e6_f64;
        for i in 0..TAIL_SEGMENTS {
            let a = s.tail[i];
            let b = s.tail[i + 1];
            let seg = sd_round_cone(
                p,
                v3(a.0, a.1, a.2),
                v3(b.0, b.1, b.2),
                a.3,
                b.3,
            );
            if seg < d_surf {
                d_surf = seg;
            }
        }
        let d_base = ((p.x - pose.tail_base.x).powi(2) + (p.y - pose.tail_base.y).powi(2)).sqrt();
        if d_surf < 0.02 && d_base > 0.14 {
            let d_tail = ((p.x - s.tail_cx).powi(2) + (p.y - s.tail_cy).powi(2)).sqrt();
            return if d_tail >= 0.14 * pose.tail_curl {
                MAT_URAJIRO
            } else {
                MAT_PRIMARY
            };
        }
    }
    MAT_PRIMARY
}

pub struct Hit {
    pub hit: bool,
    pub l: V3,
    pub n: V3,
    pub mat: u8,
    pub depth: f64,
    pub min_dist: f64,
}

fn new_hit() -> Hit {
    Hit {
        hit: false,
        l: v3(0.0, 0.0, 0.0),
        n: v3(0.0, 0.0, 1.0),
        mat: MAT_PRIMARY,
        depth: 999.0,
        min_dist: 999.0,
    }
}

fn trace(s: &Prepared, wx: f64, wy: f64, shading: bool) -> Hit {
    let mut out = new_hit();
    let bdx = wx - s.bound_x;
    let bdy = wy - s.bound_y;
    let r2 = s.bound_r * s.bound_r;
    let d2 = bdx * bdx + bdy * bdy;
    if d2 > r2 {
        out.min_dist = d2.sqrt() - s.bound_r + 0.2;
        return out;
    }
    let z_half = (r2 - d2).sqrt();
    let cy = s.cos_yaw;
    let sy = s.sin_yaw;
    let mut wz = z_half + 0.04;
    let wz_min = -z_half - 0.04;
    let mut min_dist = 1e6;

    for _ in 0..16 {
        let ry = wy * CAM_COS + wz * CAM_SIN;
        let rz = -wy * CAM_SIN + wz * CAM_COS;
        let lx = wx * cy + rz * sy;
        let lz = -wx * sy + rz * cy;
        let p = v3(lx, ry, lz);
        let dist = eval_sdf(s, p);
        if dist < min_dist {
            min_dist = dist;
        }
        if dist < 0.007 {
            out.hit = true;
            out.l = p;
            out.depth = 1.2 - wz;
            out.min_dist = 0.0;
            if !shading {
                return out;
            }
            let e = 0.0065;
            let d1 = eval_sdf(s, v3(lx + e, ry - e, lz - e));
            let d2s = eval_sdf(s, v3(lx - e, ry - e, lz + e));
            let d3 = eval_sdf(s, v3(lx - e, ry + e, lz - e));
            let d4 = eval_sdf(s, v3(lx + e, ry + e, lz + e));
            let nlx = d1 - d2s - d3 + d4;
            let nly = -d1 - d2s + d3 + d4;
            let nlz = -d1 + d2s - d3 + d4;
            let inv = 1.0 / (nlx * nlx + nly * nly + nlz * nlz).sqrt().max(1e-6);
            let ulx = nlx * inv;
            let uly = nly * inv;
            let ulz = nlz * inv;
            let wnx = ulx * cy - ulz * sy;
            let wny = uly;
            let wnz = ulx * sy + ulz * cy;
            out.n = v3(wnx, wny * CAM_COS - wnz * CAM_SIN, wny * CAM_SIN + wnz * CAM_COS);
            out.mat = classify(s, p);
            return out;
        }
        wz -= dist.max(0.014);
        if wz < wz_min {
            break;
        }
    }
    out.hit = false;
    out.depth = 999.0;
    out.min_dist = min_dist;
    out
}

fn shade(hit: &Hit, coat: &Coat, light: &Light, dir: [f64; 3]) -> (f64, Rgb) {
    let ndl = hit.n.x * dir[0] + hit.n.y * dir[1] + hit.n.z * dir[2];
    let diff = clamp(ndl * 0.56 + 0.44, 0.0, 1.0);
    let fresnel = (1.0 - hit.n.z.max(0.0)).powf(2.1);
    let rim = fresnel * (hit.n.y * 0.45 + 0.55);
    let ao = 0.74 + 0.26 * (hit.l.y / 0.55).min(1.0);
    let lit = (diff * ao * 0.92 + rim * (0.28 + light.rim_strength * 0.35)).min(1.0);

    let mut base = coat.primary;
    let mut tonal = 0.0;
    match hit.mat {
        MAT_INK => {
            return (if light.is_dark { 0.14 } else { 0.96 }, coat.ink);
        }
        MAT_COLLAR => {
            base = coat.collar;
            tonal = if light.is_dark { 0.14 } else { 0.22 };
        }
        MAT_BELL => {
            base = coat.bell;
            tonal = 0.26;
        }
        MAT_TONGUE => {
            base = coat.tongue;
            tonal = 0.1;
        }
        MAT_BROW => {
            base = coat.brow;
            tonal = if light.is_dark { 0.24 } else { -0.22 };
        }
        MAT_EAR_INNER => {
            base = coat.ear_inner;
            tonal = if light.is_dark { -0.14 } else { -0.1 };
        }
        MAT_URAJIRO => {
            base = coat.urajiro;
            tonal = if light.is_dark { 0.18 } else { -0.17 };
        }
        _ => {
            let t = clamp(lit, 0.0, 1.0);
            let (ca, cb) = if t < 0.5 {
                (coat.shadow, coat.primary)
            } else {
                (coat.primary, coat.highlight)
            };
            let f = if t < 0.5 { t * 2.0 } else { (t - 0.5) * 2.0 };
            base = (
                (ca.0 as f64 + (cb.0 as f64 - ca.0 as f64) * f) as u8,
                (ca.1 as f64 + (cb.1 as f64 - ca.1 as f64) * f) as u8,
                (ca.2 as f64 + (cb.2 as f64 - ca.2 as f64) * f) as u8,
            );
        }
    }
    let raw = if light.is_dark {
        0.26 + lit * 0.68 + tonal
    } else {
        0.94 - lit * 0.42 + fresnel * 0.14 + tonal
    };
    let weight = clamp(raw, 0.2, 0.96);
    let gain = if hit.mat == MAT_PRIMARY { 1.0 } else { 0.84 + lit * 0.24 };
    let rim_mix = (rim * light.rim_strength).min(0.55);
    let r = (base.0 as f64 * gain).min(255.0);
    let g = (base.1 as f64 * gain).min(255.0);
    let b = (base.2 as f64 * gain).min(255.0);
    (
        weight,
        (
            (r + (light.rim.0 as f64 - r) * rim_mix).min(255.0) as u8,
            (g + (light.rim.1 as f64 - g) * rim_mix).min(255.0) as u8,
            (b + (light.rim.2 as f64 - b) * rim_mix).min(255.0) as u8,
        ),
    )
}

const SCULPT_RAMP: &[char] = &[' ', '.', '\'', '`', '^', ',', ':', ';', '~', '-', '+', '*', 'o', '%', 'S', '8', '#', '@'];

const SAMPLE_CIRCLES: [(f64, f64); 6] = [
    (0.27, 0.21),
    (0.73, 0.16),
    (0.27, 0.53),
    (0.73, 0.48),
    (0.27, 0.84),
    (0.73, 0.79),
];

fn glyph_for(weight: f64, col: usize, row: usize) -> char {
    let bayer = [
        -0.5, 0.0, -0.375, 0.125, 0.25, -0.25, 0.375, -0.125, -0.3125, 0.1875, -0.4375, 0.0625,
        0.4375, -0.0625, 0.3125, -0.1875,
    ][((row & 3) << 2) | (col & 3)];
    let len = SCULPT_RAMP.len() - 1;
    let idx = (weight * len as f64 + bayer * 0.65).round();
    if idx <= 0.0 {
        ' '
    } else if idx as usize >= len {
        SCULPT_RAMP[len]
    } else {
        SCULPT_RAMP[idx as usize]
    }
}

pub fn row_to_yard_z(row: f64, rows: f64) -> f64 {
    let norm = clamp((row / rows - YARD_TOP) / (YARD_BOT - YARD_TOP), 0.06, 0.96);
    norm.powf(1.0 / PERSP)
}

pub fn yard_z_to_row(z: f64, rows: f64) -> f64 {
    rows * (YARD_TOP + z.clamp(0.0, 1.0).powf(PERSP) * (YARD_BOT - YARD_TOP))
}

pub const CELL_W: f64 = 8.0;
pub const CELL_H: f64 = 16.0;

/// The engine's `getScalePx`, with width/height given in pixel-equivalent units.
pub fn scale_px(width: f64, height: f64, z: f64, size: f64) -> f64 {
    let base = (width * 0.19).min(height * 0.34);
    let min_s = 44.0_f64.min(height * 0.28).min(width * 0.22);
    let max_s = 230.0_f64.min(height * 0.44).min(width * 0.35);
    let clamped = clamp(base, min_s, max_s.max(min_s));
    clamped * size * (0.42 + z.clamp(0.0, 1.0) * 0.78)
}

/// Softly push two dogs apart when their bodies overlap (resolveActorOverlap).
pub fn resolve_overlap(a: &mut Actor, b: &mut Actor, cols: f64, rows: f64) {
    let sa = scale_px(cols * CELL_W, rows * CELL_H, a.z, 1.0);
    let sb = scale_px(cols * CELL_W, rows * CELL_H, b.z, 1.0);
    let yard_w = cols.max(1.0);
    let yard_h = (rows * (YARD_BOT - YARD_TOP)).max(1.0);
    let za = (PERSP * a.z.max(0.04).powf(PERSP - 1.0)).max(0.32);
    let zb = (PERSP * b.z.max(0.04).powf(PERSP - 1.0)).max(0.32);
    let dx = (b.x - a.x) * yard_w;
    let dz = ((b.z - a.z) * yard_h * (za + zb) * 0.5) / 0.68;
    let dist = (dx * dx + dz * dz).sqrt();
    let min_dist = (sa + sb) * 0.5 * 1.4;
    if dist < min_dist && dist > 1e-3 {
        let nx = dx / dist;
        let nz = dz / dist;
        let push = (min_dist - dist) * 0.5 * 0.35;
        a.x -= (nx * push) / yard_w;
        a.z -= (nz * push * 0.68) / (yard_h * za);
        b.x += (nx * push) / yard_w;
        b.z += (nz * push * 0.68) / (yard_h * zb);
        a.x = a.x.clamp(0.05, 0.95);
        b.x = b.x.clamp(0.05, 0.95);
        a.z = a.z.clamp(0.1, 0.92);
        b.z = b.z.clamp(0.1, 0.92);
    }
}

pub fn render_dog(
    grid: &mut Grid,
    actor: &Actor,
    cols: usize,
    rows: usize,
    theme: &str,
    coat_name: &str,
    light_dir: [f64; 3],
    size: f64,
) {
    let pose = actor.pose();
    let heading = pose.heading;
    let prep = prepare(pose);
    let coat = crate::coats::coat_for(theme, coat_name);
    let light = light_for(theme);

    let cw = std::env::var("ASCII_SHIBA_CELLW")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CELL_W);
    let chh = std::env::var("ASCII_SHIBA_CELLH")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(CELL_H);
    let off_x: f64 = std::env::var("ASCII_SHIBA_OFFX").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let off_y: f64 = std::env::var("ASCII_SHIBA_OFFY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let css_w: f64 = std::env::var("ASCII_SHIBA_CSSW").ok().and_then(|v| v.parse().ok()).unwrap_or(cols as f64 * cw);
    let css_h: f64 = std::env::var("ASCII_SHIBA_CSSH").ok().and_then(|v| v.parse().ok()).unwrap_or(rows as f64 * chh);
    let scale = scale_px(css_w, css_h, actor.z, size);
    let world_x = actor.x * css_w;
    let ground_y = yard_z_to_row(actor.z, rows as f64) * (css_h / rows as f64);
    let inv = 1.0 / scale.max(1.0);

    // shadow
    {
        let ch = heading.cos().abs();
        let rx = scale * (0.24 + 0.24 * ch);
        let ry = scale * (0.09 + 0.08 * (1.0 - ch));
        let min_c = ((world_x - rx - off_x) / cw).floor() as i64;
        let max_c = ((world_x + rx - off_x) / cw).ceil() as i64;
        let min_r = ((ground_y - ry - off_y) / chh).floor() as i64;
        let max_r = ((ground_y + ry - off_y) / chh).ceil() as i64;
        for row in min_r..=max_r {
            let py = off_y + (row as f64 + 0.5) * chh;
            let ny = (py - ground_y) / ry.max(1.0);
            for col in min_c..=max_c {
                let px = off_x + (col as f64 + 0.5) * cw;
                let nx = (px - world_x) / rx.max(1.0);
                let d2 = nx * nx + ny * ny;
                if d2 < 1.0 {
                    let dens = (1.0 - d2) * if light.is_dark { 0.24 } else { 0.26 };
                    let ch = if dens > 0.15 {
                        ':'
                    } else if dens > 0.07 {
                        '.'
                    } else {
                        ' '
                    };
                    if ch != ' ' {
                        let c = if light.is_dark {
                            (10, 6, 14)
                        } else {
                            (148, 138, 128)
                        };
                        grid.write(col, row, ch, c, 80.0);
                    }
                }
            }
        }
    }

    let pad_x = scale * 0.96 / cw;
    let pad_top = scale * 1.18 / chh;
    let pad_bot = scale * 0.28 / chh;
    let min_col = (((world_x - off_x) / cw - pad_x).floor() as i64).max(0);
    let max_col = (((world_x - off_x) / cw + pad_x).ceil() as i64).min(cols as i64 - 1);
    let min_row = (((ground_y - off_y) / chh - pad_top).floor() as i64).max(0);
    let max_row = (((ground_y - off_y) / chh + pad_bot).ceil() as i64).min(rows as i64 - 1);

    let cell_local_w = cw * inv;
    let cell_local_h = chh * inv;
    let miss_cutoff = cell_local_h * 0.62;

    for row in min_row..=max_row {
        let wy = (ground_y - off_y - (row as f64 + 0.5) * chh) * inv;
        for col in min_col..=max_col {
            let wx = (off_x + (col as f64 + 0.5) * cw - world_x) * inv;
            let center = trace(&prep, wx, wy, true);
            if !center.hit && center.min_dist > miss_cutoff {
                continue;
            }
            if center.hit && center.n.z >= 0.36 {
                let (weight, rgb) = shade(&center, &coat, &light, light_dir);
                let ch = glyph_for(weight, col as usize, row as usize);
                if std::env::var("ASCII_SHIBA_DUMP").is_ok() {
                    eprintln!("cell {} {} {:.4} {} {} 1", col, row, weight, center.mat, ch as u32);
                }
                if ch != ' ' {
                    grid.write(col, row, ch, rgb, 5.0 + center.depth);
                }
                continue;
            }
            // Edge: the engine's six staggered sample circles drive the contour matcher.
            let mut sample = if center.hit { Some(center) } else { None };
            let mut v = [0.0f64; 6];
            for k in 0..6 {
                let sx = wx + (SAMPLE_CIRCLES[k].0 - 0.5) * cell_local_w;
                let sy = wy - (SAMPLE_CIRCLES[k].1 - 0.5) * cell_local_h;
                let h = trace(&prep, sx, sy, sample.is_none());
                if h.hit {
                    v[k] = 1.0;
                    if sample.is_none() {
                        sample = Some(h);
                    }
                }
            }
            let Some(hit) = sample else { continue };
            let (weight, rgb) = shade(&hit, &coat, &light, light_dir);
            let w = weight.max(0.46);
            let mut vw = [0.0f64; 6];
            for k in 0..6 {
                vw[k] = v[k] * w;
            }
            let ch = if v.iter().all(|&x| x > 0.5) {
                glyph_for(weight, col as usize, row as usize)
            } else {
                crate::matcher::match_edge(vw, 1.9)
            };
            if std::env::var("ASCII_SHIBA_DUMP").is_ok() {
                eprintln!("cell {} {} {:.4} {} {} 0", col, row, weight, hit.mat, ch as u32);
            }
            if ch != ' ' {
                grid.write(col, row, ch, rgb, 5.0 + hit.depth);
            }
        }
    }

    // Sleep z's and dust
    for p in &actor.particles {
        let t = p.3 / p.4.max(0.01);
        if t < 0.05 || t > 0.95 {
            continue;
        }
        let c = if light.is_dark { (238, 224, 148) } else { (156, 148, 142) };
        grid.write(p.0 as i64, p.1 as i64, p.2, c, 4.0);
    }

    // Ball
    if actor.ball.active {
        let col = (actor.ball.x * cols as f64).round() as i64;
        let row = (((yard_z_to_row(actor.ball.z, rows as f64) * chh)
            - actor.ball.h * scale * 0.9)
            / chh)
            .round() as i64;
        let ch = if actor.ball.caught { 'o' } else { 'O' };
        grid.write(col, row, ch, if light.is_dark { (236, 166, 92) } else { (192, 76, 52) }, 2.0);
    }
}
