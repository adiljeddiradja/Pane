use serde::{Deserialize, Serialize};

use crate::state::IconRgba;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PetHabitat {
    DockPerch,
    IslandPerch,
    FreeRoam,
}

impl PetHabitat {
    pub const ALL: [PetHabitat; 3] = [
        PetHabitat::DockPerch,
        PetHabitat::IslandPerch,
        PetHabitat::FreeRoam,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            PetHabitat::DockPerch => "Dock Perch",
            PetHabitat::IslandPerch => "Island Perch",
            PetHabitat::FreeRoam => "Free Roam",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PetSize {
    Mini,
    Normal,
    Large,
}

impl PetSize {
    pub const ALL: [PetSize; 3] = [PetSize::Mini, PetSize::Normal, PetSize::Large];

    /// Sprite edge length in DIP.
    pub fn px(self) -> f32 {
        match self {
            PetSize::Mini => 48.0,
            PetSize::Normal => 64.0,
            PetSize::Large => 84.0,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            PetSize::Mini => "Mini 48px",
            PetSize::Normal => "Normal 64px",
            PetSize::Large => "Large 84px",
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_free_x() -> f32 {
    -1.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PetConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_habitat")]
    pub habitat: PetHabitat,
    #[serde(default = "default_size")]
    pub size: PetSize,
    #[serde(default)]
    pub sleep: bool,
    /// Free-roam feet position in screen pixels (-1 = not placed yet).
    #[serde(default = "default_free_x")]
    pub free_x: f32,
    #[serde(default = "default_free_x")]
    pub free_y: f32,
    /// Free-roam: stick on top of the active window's title bar.
    #[serde(default)]
    pub anchor_active_window: bool,
}

fn default_habitat() -> PetHabitat {
    PetHabitat::DockPerch
}

fn default_size() -> PetSize {
    PetSize::Normal
}

impl Default for PetConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            habitat: PetHabitat::DockPerch,
            size: PetSize::Normal,
            sleep: false,
            free_x: -1.0,
            free_y: -1.0,
            anchor_active_window: false,
        }
    }
}

/// Decoded, alpha-matted and cropped Pani sprite (premultiplied BGRA) plus eye anchors (0..1 in sprite space).
pub struct PetSprite {
    pub icon: IconRgba,
    pub eye_l: (f32, f32),
    pub eye_r: (f32, f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParticleKind {
    Note,
    Heart,
    Star,
    Zzz,
}

#[derive(Debug, Clone, Copy)]
pub struct Particle {
    pub kind: ParticleKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub rot: f32,
    pub size: f32,
}

/// Per-tick inputs for the procedural animation.
#[derive(Debug, Clone, Copy)]
pub struct PetStepInput {
    pub dt: f32,
    pub habitat: PetHabitat,
    pub sleep: bool,
    pub music: bool,
    pub hover_head: bool,
    pub hover_body: bool,
    pub dragging: bool,
    pub file_hover: bool,
    /// Walking range for DockPerch (screen px, feet centre).
    pub walk_min_x: f32,
    pub walk_max_x: f32,
    /// Sprite size in DIP and window size in DIP (for particle origin).
    pub sprite_dip: f32,
    pub win_dip: f32,
    /// Horizontal drag velocity (screen px / s) for pendulum swing.
    pub drag_vx: f32,
}

/// Procedural spring & skeletal-lite pet animation state (no sprite sheet).
pub struct PetAnim {
    pub t: f32,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub walking: bool,
    pub hop_phase: f32,
    pub facing: f32,
    pub tilt: f32,
    tilt_vel: f32,
    pub swing: f32,
    swing_vel: f32,
    pub scale_extra: f32,
    scale_extra_vel: f32,
    pub squash: f32,
    squash_vel: f32,
    pub glow: f32,
    glow_vel: f32,
    walk_wait: f32,
    spawn_timer: f32,
    pub particles: Vec<Particle>,
    rng: u32,
}

#[derive(Debug, Clone, Copy)]
pub struct PetPose {
    pub bob_y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub tilt_deg: f32,
    pub glow: f32,
    pub eye_glow: f32,
    pub opacity: f32,
}

fn spring(value: &mut f32, vel: &mut f32, target: f32, k: f32, c: f32, dt: f32) {
    let mut remaining = dt.clamp(0.0, 0.05);
    while remaining > 0.0 {
        let h = remaining.min(1.0 / 120.0);
        let a = (target - *value) * k - *vel * c;
        *vel += a * h;
        *value += *vel * h;
        remaining -= h;
    }
}

impl PetAnim {
    pub fn new() -> Self {
        Self {
            t: 0.0,
            x: 0.0,
            y: 0.0,
            target_x: 0.0,
            walking: false,
            hop_phase: 0.0,
            facing: 1.0,
            tilt: 0.0,
            tilt_vel: 0.0,
            swing: 0.0,
            swing_vel: 0.0,
            scale_extra: 1.0,
            scale_extra_vel: 0.0,
            squash: 0.0,
            squash_vel: 0.0,
            glow: 0.0,
            glow_vel: 0.0,
            walk_wait: 1.2,
            spawn_timer: 0.0,
            particles: Vec::with_capacity(16),
            rng: 0x9E37_79B9,
        }
    }

    fn rand(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x & 0xFFFF) as f32 / 65535.0
    }

    fn spawn(&mut self, kind: ParticleKind, origin_x: f32, origin_y: f32, spread: f32) {
        if self.particles.len() >= 14 {
            self.particles.remove(0);
        }
        let rx = self.rand() - 0.5;
        let ry = self.rand();
        let life = match kind {
            ParticleKind::Note => 1.9,
            ParticleKind::Heart => 1.25,
            ParticleKind::Star => 0.9,
            ParticleKind::Zzz => 2.4,
        };
        let size = match kind {
            ParticleKind::Note => 13.0 + ry * 4.0,
            ParticleKind::Heart => 11.0 + ry * 4.0,
            ParticleKind::Star => 6.0 + ry * 3.0,
            ParticleKind::Zzz => 11.0 + ry * 3.0,
        };
        self.particles.push(Particle {
            kind,
            x: origin_x + rx * spread,
            y: origin_y,
            vx: rx * 26.0,
            vy: -(20.0 + ry * 18.0),
            life,
            max_life: life,
            rot: rx * 0.8,
            size,
        });
    }

    /// Kicks a small excited reaction (click / poke).
    pub fn poke(&mut self, input_win_dip: f32, sprite_dip: f32) {
        self.squash_vel -= 5.0;
        self.scale_extra_vel += 2.2;
        for _ in 0..4 {
            let ox = input_win_dip * 0.5;
            let oy = input_win_dip - sprite_dip * 0.9;
            self.spawn(ParticleKind::Star, ox, oy, sprite_dip * 0.5);
        }
    }

    pub fn is_animating(&self, input: &PetStepInput) -> bool {
        self.walking
            || input.music
            || input.hover_body
            || input.dragging
            || input.file_hover
            || !self.particles.is_empty()
            || (self.scale_extra - 1.0).abs() > 0.004
            || self.swing.abs() > 0.2
            || self.squash.abs() > 0.004
            || self.glow > 0.02
            || self.tilt.abs() > 0.2
            || self.walk_wait < 0.0
    }

    /// Advances the animation and returns the pose to draw.
    pub fn step(&mut self, input: &PetStepInput) -> PetPose {
        let dt = input.dt.clamp(0.0, 0.05);
        self.t += dt;
        let t = self.t;

        // ---- Walk / hop on the dock roof ----
        let mut walk_dir = 0.0f32;
        if input.habitat == PetHabitat::DockPerch && !input.sleep && !input.dragging {
            if self.x < input.walk_min_x || self.x > input.walk_max_x {
                self.target_x = self.target_x.clamp(input.walk_min_x, input.walk_max_x);
            }
            if self.walking {
                let dx = self.target_x - self.x;
                if dx.abs() < 3.0 {
                    self.walking = false;
                    self.walk_wait = 2.5 + self.rand() * 4.5;
                } else {
                    walk_dir = dx.signum();
                    self.x += walk_dir * 40.0 * dt;
                    self.facing = if walk_dir < 0.0 { -1.0 } else { 1.0 };
                    self.hop_phase += dt * std::f32::consts::TAU * 2.3;
                }
            } else {
                self.walk_wait -= dt;
                if self.walk_wait <= 0.0 && !input.hover_body && !input.music {
                    let span = (input.walk_max_x - input.walk_min_x).max(1.0);
                    self.target_x = input.walk_min_x + self.rand() * span;
                    self.walking = (self.target_x - self.x).abs() > 12.0;
                    if !self.walking {
                        self.walk_wait = 1.5;
                    }
                }
            }
        } else {
            self.walking = false;
        }

        // ---- Elastic tilt (spring) ----
        let tilt_target = if self.walking { walk_dir * 11.0 } else { 0.0 };
        spring(&mut self.tilt, &mut self.tilt_vel, tilt_target, 140.0, 10.0, dt);

        // ---- Drag pendulum swing ----
        let swing_target = if input.dragging {
            (-input.drag_vx * 0.035).clamp(-24.0, 24.0)
        } else {
            0.0
        };
        spring(&mut self.swing, &mut self.swing_vel, swing_target, 70.0, 4.2, dt);

        // ---- Scale (drag / file hover / poke) ----
        let scale_target = if input.file_hover {
            1.28
        } else if input.dragging {
            1.10
        } else {
            1.0
        };
        spring(&mut self.scale_extra, &mut self.scale_extra_vel, scale_target, 190.0, 13.0, dt);

        // ---- Squash (headpat / poke) ----
        let squash_target = if input.hover_head { 0.07 } else { 0.0 };
        spring(&mut self.squash, &mut self.squash_vel, squash_target, 220.0, 12.0, dt);

        // ---- Glow ----
        let glow_target = if input.file_hover {
            1.0
        } else if input.hover_body || input.music {
            0.45
        } else {
            0.0
        };
        spring(&mut self.glow, &mut self.glow_vel, glow_target, 120.0, 14.0, dt);

        // ---- Particles ----
        let ox = input.win_dip * 0.5;
        let head_y = input.win_dip - input.sprite_dip * 0.95;
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            if input.sleep {
                self.spawn(ParticleKind::Zzz, ox + input.sprite_dip * 0.25, head_y + 6.0, 6.0);
                self.spawn_timer = 1.6;
            } else if input.hover_head {
                let k = if self.rand() > 0.35 { ParticleKind::Heart } else { ParticleKind::Star };
                self.spawn(k, ox, head_y, input.sprite_dip * 0.5);
                self.spawn_timer = 0.14;
            } else if input.music {
                self.spawn(ParticleKind::Note, ox + input.sprite_dip * 0.35, head_y + 10.0, input.sprite_dip * 0.5);
                self.spawn_timer = 0.46;
            } else {
                self.spawn_timer = 0.3;
            }
        }
        for p in &mut self.particles {
            p.life -= dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 1.0 - 0.6 * dt;
            if p.kind == ParticleKind::Note || p.kind == ParticleKind::Zzz {
                p.x += (t * 3.1 + p.rot * 6.0).sin() * 8.0 * dt;
            }
        }
        self.particles.retain(|p| p.life > 0.0);

        // ---- Pose ----
        let mut bob = 0.0f32;
        let mut sx;
        let mut sy;
        if input.sleep {
            let b = 0.5 + 0.5 * (t * 0.9).sin();
            sx = 1.0 + 0.012 * b;
            sy = 1.0 - 0.01 * b;
        } else {
            // idle float + breathing (1.00 → 1.03)
            let breath = 0.5 + 0.5 * (t * 2.0).sin();
            let breath_scale = 1.0 + 0.03 * breath;
            bob = (t * 1.6).sin() * 2.2;
            sx = breath_scale;
            sy = breath_scale;

            if self.walking {
                let hop = self.hop_phase.sin().abs();
                bob = -hop * 7.5;
                sy *= 1.0 + 0.06 * (1.0 - hop);
                sx *= 1.0 - 0.04 * (1.0 - hop);
            } else if input.music {
                let beat = (t * 5.2).sin().abs();
                bob = -beat * 4.5;
                sy *= 1.0 - 0.05 * (1.0 - beat);
                sx *= 1.0 + 0.04 * (1.0 - beat);
            }
        }
        sx *= self.scale_extra * (1.0 + self.squash);
        sy *= self.scale_extra * (1.0 - self.squash);

        let eye_pulse = 0.5 + 0.5 * (t * 3.2).sin();
        let eye_glow = if input.sleep { 0.0 } else { 0.55 + 0.45 * eye_pulse + self.glow * 0.4 };
        let body_glow = (0.28 + 0.22 * (0.5 + 0.5 * (t * 1.9).sin())) * if input.sleep { 0.4 } else { 1.0 } + self.glow * 0.9;

        PetPose {
            bob_y: bob,
            scale_x: sx,
            scale_y: sy,
            tilt_deg: self.tilt + self.swing,
            glow: body_glow.min(1.4),
            eye_glow,
            opacity: if input.sleep { 0.72 } else { 1.0 },
        }
    }
}

impl Default for PetAnim {
    fn default() -> Self {
        Self::new()
    }
}
