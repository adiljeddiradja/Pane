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

fn default_hydration_mins() -> u32 {
    90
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
    /// Free-roam: autonomous cat walking AI (IdleSit -> Stretching -> Walking -> LookingAround).
    #[serde(default = "default_true")]
    pub auto_walk: bool,
    /// Mute synthesized Meow / Purr audio feedback.
    #[serde(default)]
    pub mute_sound: bool,
    /// Hydration / break reminder interval in minutes (0 = disabled, default 90).
    #[serde(default = "default_hydration_mins")]
    pub hydration_interval_mins: u32,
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
            auto_walk: true,
            mute_sound: false,
            hydration_interval_mins: 90,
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
    DoubleNote,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatBehavior {
    IdleSit,
    Stretching,
    Walking,
    LookingAround,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetSoundTrigger {
    None,
    Meow,
    Purr,
}

/// Per-tick inputs for the procedural animation.
#[derive(Debug, Clone, Copy)]
pub struct PetStepInput {
    pub dt: f32,
    pub habitat: PetHabitat,
    pub auto_walk: bool,
    pub sleep: bool,
    pub music: bool,
    pub hover_head: bool,
    pub hover_body: bool,
    /// Cursor local X (DIP) while hovering head, used to detect back-and-forth petting gesture.
    pub head_cursor_x: Option<f32>,
    pub dragging: bool,
    pub file_hover: bool,
    /// Walking range (screen px, feet centre) for DockPerch or FreeRoam.
    pub walk_min_x: f32,
    pub walk_max_x: f32,
    /// Sprite size in DIP and window size in DIP (for particle origin).
    pub sprite_dip: f32,
    pub win_dip: f32,
    /// Horizontal drag velocity (screen px / s) for pendulum swing.
    pub drag_vx: f32,
    /// True when laptop battery < 20% and unplugged.
    pub battery_low: bool,
    /// True when laptop is actively charging.
    pub battery_charging: bool,
    /// True when the 90-min hydration/break reminder bubble is active.
    pub hydration_active: bool,
}

/// Procedural spring, cat-AI & skeletal-lite pet animation state (zero sprite sheets).
pub struct PetAnim {
    pub t: f32,
    pub x: f32,
    pub y: f32,
    pub target_x: f32,
    pub behavior: CatBehavior,
    behavior_timer: f32,
    look_phase: f32,
    pub walking: bool,
    pub gait_phase: f32,
    pub gait_blend: f32,
    pub facing: f32,
    pub facing_smooth: f32,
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
    // Natural blink
    blink_timer: f32,
    blink_progress: f32,
    // Stretching progress (0..1)
    stretch_blend: f32,
    // Headpat petting gesture detection (>0.4s horizontal rub)
    last_head_x: Option<f32>,
    rub_accum_px: f32,
    rub_time: f32,
    rub_decay: f32,
    meow_played_for_pet: bool,
    purr_cooldown: f32,
    pub headpat_joy: f32,
    // Music vibe smooth blend (0..1)
    pub music_vibe: f32,
    pub low_battery: f32,
    pub charging_energy: f32,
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
    pub facing_smooth: f32,
    pub gait_phase: f32,
    pub gait_blend: f32,
    pub tail_angle: f32,
    pub blink: f32,
    pub stretch: f32,
    pub headpat_joy: f32,
    pub music_vibe: f32,
    pub beat_pulse: f32,
    pub low_battery: f32,
    pub charging_energy: f32,
    pub hydration_bubble: bool,
    pub sound: PetSoundTrigger,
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

fn lerp_exp(cur: f32, target: f32, speed: f32, dt: f32) -> f32 {
    let k = 1.0 - (-speed * dt).exp();
    cur + (target - cur) * k
}

impl PetAnim {
    pub fn new() -> Self {
        Self {
            t: 0.0,
            x: 0.0,
            y: 0.0,
            target_x: 0.0,
            behavior: CatBehavior::IdleSit,
            behavior_timer: 2.0,
            look_phase: 0.0,
            walking: false,
            gait_phase: 0.0,
            gait_blend: 0.0,
            facing: 1.0,
            facing_smooth: 1.0,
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
            blink_timer: 2.8,
            blink_progress: 0.0,
            stretch_blend: 0.0,
            last_head_x: None,
            rub_accum_px: 0.0,
            rub_time: 0.0,
            rub_decay: 0.0,
            meow_played_for_pet: false,
            purr_cooldown: 0.0,
            headpat_joy: 0.0,
            music_vibe: 0.0,
            low_battery: 0.0,
            charging_energy: 0.0,
            spawn_timer: 0.0,
            particles: Vec::with_capacity(18),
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
        if self.particles.len() >= 16 {
            self.particles.remove(0);
        }
        let rx = self.rand() - 0.5;
        let ry = self.rand();
        let life = match kind {
            ParticleKind::Note | ParticleKind::DoubleNote => 1.9,
            ParticleKind::Heart => 1.35,
            ParticleKind::Star => 0.95,
            ParticleKind::Zzz => 2.4,
        };
        let size = match kind {
            ParticleKind::Note | ParticleKind::DoubleNote => 13.0 + ry * 4.0,
            ParticleKind::Heart => 11.0 + ry * 4.0,
            ParticleKind::Star => 6.0 + ry * 3.0,
            ParticleKind::Zzz => 11.0 + ry * 3.0,
        };
        self.particles.push(Particle {
            kind,
            x: origin_x + rx * spread,
            y: origin_y,
            vx: rx * 28.0,
            vy: -(20.0 + ry * 18.0),
            life,
            max_life: life,
            rot: rx * 0.8,
            size,
        });
    }

    /// Kicks a small excited reaction (click / poke).
    pub fn poke(&mut self, input_win_dip: f32, sprite_dip: f32) {
        self.squash_vel -= 5.2;
        self.scale_extra_vel += 2.3;
        for _ in 0..4 {
            let ox = input_win_dip * 0.5;
            let oy = input_win_dip - sprite_dip * 0.9;
            self.spawn(ParticleKind::Star, ox, oy, sprite_dip * 0.55);
        }
    }

    pub fn is_animating(&self, input: &PetStepInput) -> bool {
        self.walking
            || self.behavior != CatBehavior::IdleSit
            || input.music
            || self.music_vibe > 0.01
            || input.hover_body
            || self.headpat_joy > 0.01
            || input.dragging
            || input.file_hover
            || !self.particles.is_empty()
            || (self.scale_extra - 1.0).abs() > 0.004
            || self.swing.abs() > 0.2
            || self.squash.abs() > 0.004
            || self.glow > 0.02
            || self.tilt.abs() > 0.2
            || self.gait_blend > 0.01
    }

    /// Advances the cat AI, gesture detection, procedural spring physics, and returns the pose.
    pub fn step(&mut self, input: &PetStepInput) -> PetPose {
        let dt = input.dt.clamp(0.0, 0.05);
        self.t += dt;
        let t = self.t;
        let mut sound = PetSoundTrigger::None;

        // ---- 1. Headpat / petting gesture detection (>0.4s horizontal rub) ----
        self.purr_cooldown = (self.purr_cooldown - dt).max(0.0);
        if input.hover_head && !input.dragging && !input.sleep {
            if let Some(cx) = input.head_cursor_x {
                if let Some(prev_x) = self.last_head_x {
                    let dx = (cx - prev_x).abs();
                    if dx > 0.35 && dx < 45.0 {
                        self.rub_accum_px += dx;
                        self.rub_decay = 0.32;
                    }
                }
                self.last_head_x = Some(cx);
            }
            if self.rub_decay > 0.0 {
                self.rub_decay = (self.rub_decay - dt).max(0.0);
                self.rub_time += dt;
                if self.rub_time >= 0.12 && !self.meow_played_for_pet {
                    self.meow_played_for_pet = true;
                    sound = PetSoundTrigger::Meow;
                }
                if self.rub_time >= 0.40 && self.purr_cooldown <= 0.0 {
                    sound = PetSoundTrigger::Purr;
                    self.purr_cooldown = 1.15;
                }
            } else {
                self.rub_time = (self.rub_time - dt * 1.4).max(0.0);
            }
        } else {
            self.last_head_x = None;
            self.rub_accum_px = 0.0;
            self.rub_time = (self.rub_time - dt * 2.2).max(0.0);
            self.rub_decay = 0.0;
            if self.rub_time <= 0.02 {
                self.meow_played_for_pet = false;
            }
        }

        let is_petted = !input.sleep && !input.dragging && (self.rub_time >= 0.40 || (input.hover_head && self.rub_accum_px > 18.0));
        let joy_target = if is_petted {
            1.0
        } else if input.hover_head && !input.sleep && !input.dragging {
            0.35
        } else {
            0.0
        };
        self.headpat_joy = lerp_exp(self.headpat_joy, joy_target, 8.5, dt);

        // ---- 2. Music Vibe & Battery Reactions smooth transitions ----
        let music_active = input.music && !input.sleep && !input.dragging;
        self.music_vibe = lerp_exp(self.music_vibe, if music_active { 1.0 } else { 0.0 }, 5.5, dt);
        self.low_battery = lerp_exp(
            self.low_battery,
            if input.battery_low && !input.sleep { 1.0 } else { 0.0 },
            4.0,
            dt,
        );
        self.charging_energy = lerp_exp(
            self.charging_energy,
            if input.battery_charging && !input.sleep { 1.0 } else { 0.0 },
            4.5,
            dt,
        );

        // ---- 3. Autonomous Cat State Machine (IdleSit -> Stretching -> Walking -> LookingAround) ----
        let can_roam = !input.sleep
            && !input.dragging
            && !input.hover_body
            && !music_active
            && (input.habitat == PetHabitat::DockPerch
                || (input.habitat == PetHabitat::FreeRoam && input.auto_walk));

        let mut walk_dir = 0.0f32;
        if can_roam {
            let span = (input.walk_max_x - input.walk_min_x).max(0.0);
            if span > 30.0 {
                if self.x < input.walk_min_x || self.x > input.walk_max_x {
                    self.target_x = self.target_x.clamp(input.walk_min_x, input.walk_max_x);
                }
                match self.behavior {
                    CatBehavior::IdleSit => {
                        self.walking = false;
                        self.behavior_timer -= dt;
                        if self.behavior_timer <= 0.0 {
                            // Choose next stroll target
                            let mut cand = input.walk_min_x + self.rand() * span;
                            if (cand - self.x).abs() < 36.0 {
                                cand = if self.x < (input.walk_min_x + input.walk_max_x) * 0.5 {
                                    (self.x + 80.0 + self.rand() * 140.0).min(input.walk_max_x)
                                } else {
                                    (self.x - 80.0 - self.rand() * 140.0).max(input.walk_min_x)
                                };
                            }
                            self.target_x = cand;
                            if (self.target_x - self.x).abs() > 18.0 {
                                self.facing = if self.target_x < self.x { -1.0 } else { 1.0 };
                                // 70% chance to do a cute cat stretch before walking!
                                if self.rand() < 0.70 {
                                    self.behavior = CatBehavior::Stretching;
                                    self.behavior_timer = 0.85;
                                } else {
                                    self.behavior = CatBehavior::Walking;
                                    self.walking = true;
                                }
                            } else {
                                self.behavior_timer = 1.8;
                            }
                        }
                    }
                    CatBehavior::Stretching => {
                        self.walking = false;
                        self.behavior_timer -= dt;
                        if self.behavior_timer <= 0.0 {
                            self.behavior = CatBehavior::Walking;
                            self.walking = true;
                        }
                    }
                    CatBehavior::Walking => {
                        let dx = self.target_x - self.x;
                        if dx.abs() < 3.5 {
                            self.walking = false;
                            self.behavior = CatBehavior::LookingAround;
                            self.behavior_timer = 1.4 + self.rand() * 1.1;
                            self.look_phase = 0.0;
                        } else {
                            self.walking = true;
                            walk_dir = dx.signum();
                            let speed = if input.habitat == PetHabitat::FreeRoam {
                                46.0
                            } else {
                                40.0
                            };
                            self.x += walk_dir * speed * dt;
                            self.facing = if walk_dir < 0.0 { -1.0 } else { 1.0 };
                            // Diagonal cat paw gait cycle (~1.85 cycles/sec)
                            self.gait_phase = (self.gait_phase + dt * std::f32::consts::TAU * 1.85)
                                % std::f32::consts::TAU;
                        }
                    }
                    CatBehavior::LookingAround => {
                        self.walking = false;
                        self.look_phase += dt;
                        self.behavior_timer -= dt;
                        // Glance left then right naturally
                        if self.look_phase > 0.55 && self.look_phase < 0.65 {
                            self.facing = -self.facing;
                        }
                        if self.behavior_timer <= 0.0 {
                            self.behavior = CatBehavior::IdleSit;
                            self.behavior_timer = 2.4 + self.rand() * 3.6;
                        }
                    }
                }
            } else {
                self.walking = false;
                self.behavior = CatBehavior::IdleSit;
            }
        } else {
            self.walking = false;
            if self.behavior != CatBehavior::IdleSit {
                self.behavior = CatBehavior::IdleSit;
                self.behavior_timer = 1.6;
            }
        }

        // Smooth horizontal flip transition (-1.0 <-> +1.0)
        self.facing_smooth = lerp_exp(self.facing_smooth, self.facing, 11.0, dt);
        // Smooth paw gait blend & stretch blend
        self.gait_blend = lerp_exp(self.gait_blend, if self.walking { 1.0 } else { 0.0 }, 10.0, dt);
        let stretch_target = if self.behavior == CatBehavior::Stretching { 1.0 } else { 0.0 };
        self.stretch_blend = lerp_exp(self.stretch_blend, stretch_target, 8.0, dt);

        // ---- 4. Natural Idle Blinking ----
        self.blink_timer -= dt;
        if self.blink_timer <= 0.0 && !input.sleep && self.headpat_joy < 0.3 && self.music_vibe < 0.3 {
            self.blink_progress = 1.0;
            self.blink_timer = 2.6 + self.rand() * 3.2;
        }
        let blink = if self.blink_progress > 0.0 {
            self.blink_progress = (self.blink_progress - dt * 6.5).max(0.0);
            (self.blink_progress * std::f32::consts::PI).sin()
        } else {
            0.0
        };

        // ---- 5. Elastic tilt, drag swing, scale, squash, glow ----
        let tilt_target = if self.walking {
            walk_dir * 6.5 + (self.gait_phase).sin() * 2.5
        } else if self.music_vibe > 0.2 {
            // 120 BPM rhythmic head sway
            (t * std::f32::consts::TAU * 1.0).sin() * 6.0 * self.music_vibe
        } else if self.headpat_joy > 0.3 {
            (t * 5.0).sin() * 3.5 * self.headpat_joy
        } else {
            0.0
        };
        spring(&mut self.tilt, &mut self.tilt_vel, tilt_target, 140.0, 10.0, dt);

        let swing_target = if input.dragging {
            (-input.drag_vx * 0.035).clamp(-24.0, 24.0)
        } else {
            0.0
        };
        spring(&mut self.swing, &mut self.swing_vel, swing_target, 70.0, 4.2, dt);

        let scale_target = if input.file_hover {
            1.28
        } else if input.dragging {
            1.10
        } else {
            1.0
        };
        spring(&mut self.scale_extra, &mut self.scale_extra_vel, scale_target, 190.0, 13.0, dt);

        let squash_target = if self.headpat_joy > 0.4 {
            0.095
        } else if input.hover_head {
            0.055
        } else {
            0.0
        };
        spring(&mut self.squash, &mut self.squash_vel, squash_target, 220.0, 12.0, dt);

        let glow_target = if input.file_hover {
            1.0
        } else if self.headpat_joy > 0.3 || self.music_vibe > 0.3 {
            0.65
        } else if input.hover_body {
            0.40
        } else {
            0.0
        };
        spring(&mut self.glow, &mut self.glow_vel, glow_target, 120.0, 14.0, dt);

        // ---- 6. Particles ----
        let ox = input.win_dip * 0.5;
        let head_y = input.win_dip - input.sprite_dip * 0.95;
        self.spawn_timer -= dt;
        if self.spawn_timer <= 0.0 {
            if input.sleep {
                self.spawn(ParticleKind::Zzz, ox + input.sprite_dip * 0.25, head_y + 6.0, 6.0);
                self.spawn_timer = 1.6;
            } else if self.headpat_joy > 0.35 || input.hover_head {
                let k = if self.rand() > 0.32 { ParticleKind::Heart } else { ParticleKind::Star };
                self.spawn(k, ox, head_y, input.sprite_dip * 0.55);
                self.spawn_timer = if self.headpat_joy > 0.6 { 0.11 } else { 0.18 };
            } else if music_active {
                let k = if self.rand() > 0.45 { ParticleKind::Note } else { ParticleKind::DoubleNote };
                self.spawn(k, ox + input.sprite_dip * 0.32, head_y + 8.0, input.sprite_dip * 0.58);
                self.spawn_timer = 0.38;
            } else {
                self.spawn_timer = 0.28;
            }
        }
        for p in &mut self.particles {
            p.life -= dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 1.0 - 0.6 * dt;
            if matches!(p.kind, ParticleKind::Note | ParticleKind::DoubleNote | ParticleKind::Zzz) {
                p.x += (t * 3.1 + p.rot * 6.0).sin() * 9.0 * dt;
            }
        }
        self.particles.retain(|p| p.life > 0.0);

        // ---- 7. Final Pose (breathing, stretching, diagonal-gait vertical bob, 120 BPM vibe) ----
        let mut bob = 0.0f32;
        let mut sx;
        let mut sy;
        // 120 BPM = 2 beats/sec -> sin(2 * PI * 2 * t)
        let beat_wave = (t * std::f32::consts::TAU * 2.0).sin();
        let beat_pulse = (0.5 + 0.5 * beat_wave).powf(2.0);

        if input.sleep {
            let b = 0.5 + 0.5 * (t * 0.9).sin();
            sx = 1.0 + 0.014 * b;
            sy = 1.0 - 0.012 * b;
        } else {
            let breath = 0.5 + 0.5 * (t * 2.0).sin();
            let breath_scale = 1.0 + 0.028 * breath;
            bob = (t * 1.6).sin() * 1.8;
            sx = breath_scale;
            sy = breath_scale;

            // Cat stretching before walking: elongate horizontally + dip slightly
            if self.stretch_blend > 0.01 {
                let st = (self.stretch_blend * std::f32::consts::PI * 0.5).sin();
                sx *= 1.0 + 0.16 * st;
                sy *= 1.0 - 0.11 * st;
                bob += 2.2 * st;
            }

            // Walking vertical body bobbing sin(2 * phase) synced to diagonal paw gait
            if self.gait_blend > 0.01 {
                let walk_bob = -(self.gait_phase * 2.0).sin().abs() * 4.2 - 1.2;
                bob = bob * (1.0 - self.gait_blend) + walk_bob * self.gait_blend;
                sy *= 1.0 + 0.035 * (self.gait_phase * 2.0).cos() * self.gait_blend;
                sx *= 1.0 - 0.025 * (self.gait_phase * 2.0).cos() * self.gait_blend;
            }

            // Music Vibe: 120 BPM rhythmic head-bobbing
            if self.music_vibe > 0.01 {
                let music_bob = -beat_pulse * 4.8;
                bob = bob * (1.0 - self.music_vibe) + music_bob * self.music_vibe;
                sy *= 1.0 - 0.055 * (1.0 - beat_pulse) * self.music_vibe;
                sx *= 1.0 + 0.045 * (1.0 - beat_pulse) * self.music_vibe;
            }
        }
        sx *= self.scale_extra * (1.0 + self.squash);
        sy *= self.scale_extra * (1.0 - self.squash);

        // Curved tail sway: lively when walking/happy/vibing, gentle wave when sitting
        let tail_freq = if self.walking {
            5.8
        } else if self.headpat_joy > 0.3 || self.music_vibe > 0.3 {
            4.8
        } else if input.sleep {
            0.8
        } else {
            2.1
        };
        let tail_amp = if input.sleep { 0.25 } else { 1.0 };
        let tail_angle = (t * tail_freq).sin() * tail_amp;

        let eye_pulse = 0.5 + 0.5 * (t * 3.2).sin();
        let eye_glow = if input.sleep {
            0.0
        } else {
            (0.55 + 0.45 * eye_pulse + self.glow * 0.4 + self.charging_energy * 0.35)
                * (1.0 - 0.55 * self.low_battery)
        };
        let body_glow = (0.28 + 0.22 * (0.5 + 0.5 * (t * 1.9).sin()))
            * if input.sleep { 0.4 } else { 1.0 - 0.45 * self.low_battery }
            + self.glow * 0.9
            + self.charging_energy * 0.42;

        PetPose {
            bob_y: bob + self.low_battery * 2.5,
            scale_x: sx,
            scale_y: sy * (1.0 - 0.04 * self.low_battery),
            tilt_deg: self.tilt + self.swing + self.low_battery * (t * 1.1).sin() * 3.5,
            glow: body_glow.min(1.55),
            eye_glow,
            opacity: if input.sleep { 0.72 } else { 1.0 - 0.10 * self.low_battery },
            facing_smooth: self.facing_smooth,
            gait_phase: self.gait_phase,
            gait_blend: self.gait_blend,
            tail_angle: tail_angle * (1.0 - 0.55 * self.low_battery),
            blink,
            stretch: self.stretch_blend,
            headpat_joy: self.headpat_joy,
            music_vibe: self.music_vibe,
            beat_pulse,
            low_battery: self.low_battery,
            charging_energy: self.charging_energy,
            hydration_bubble: input.hydration_active,
            sound,
        }
    }
}

impl Default for PetAnim {
    fn default() -> Self {
        Self::new()
    }
}
