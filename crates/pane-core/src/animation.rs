use std::time::Instant;

/// Spring constants tuned for silky-smooth 60fps+ macOS-style glide (stiffness 360, damping 32).
pub const SPRING_STIFFNESS: f32 = 360.0;
pub const SPRING_DAMPING: f32 = 32.0;
pub const HOVER_SLOTS: usize = 24;
pub const MAG_SLOTS: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub target: f32,
    pub velocity: f32,
    pub stiffness: f32,
    pub damping: f32,
}

impl Spring {
    pub fn new(initial: f32) -> Self {
        Self {
            value: initial,
            target: initial,
            velocity: 0.0,
            stiffness: SPRING_STIFFNESS,
            damping: SPRING_DAMPING,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    pub fn snap(&mut self, value: f32) {
        self.value = value;
        self.target = value;
        self.velocity = 0.0;
    }

    pub fn is_settled(&self) -> bool {
        (self.value - self.target).abs() < 0.0015 && self.velocity.abs() < 0.01
    }

    /// Integrates with fixed 1/120s sub-steps (semi-implicit Euler, stable at 60fps).
    /// Returns true when the value moved during this call (so the final settle frame renders).
    pub fn step(&mut self, dt: f32) -> bool {
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
            return false;
        }
        let mut remaining = dt.clamp(0.0, 0.05);
        while remaining > 0.0 {
            let h = remaining.min(1.0 / 120.0);
            let accel = (self.target - self.value) * self.stiffness - self.velocity * self.damping;
            self.velocity += accel * h;
            self.value += self.velocity * h;
            remaining -= h;
        }
        if self.is_settled() {
            self.value = self.target;
            self.velocity = 0.0;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Activity {
    pub dock: bool,
    pub island: bool,
    pub popover: bool,
}

#[derive(Debug)]
pub struct AnimationClock {
    last_tick: Instant,
    /// Mac-style magnification: [0] = Start button, [1..] = app icons
    pub mag: [Spring; MAG_SLOTS],
    /// Vertical launch/open/minimize bounce impulse per app icon (in normalized units)
    pub app_bounce: [Spring; MAG_SLOTS],
    /// Smooth appear scale (0.25 -> 1.0) when an app opens on the dock
    pub app_scale: [Spring; MAG_SLOTS],
    /// Per-widget hover (0..1): drives the pill highlight and the 1.03x micro-scale
    pub widget_hover: [Spring; HOVER_SLOTS],
    /// Dock auto-hide: 0 = shown, 1 = slid down to the grab bar
    pub dock_slide: Spring,
    /// Dynamic Island: 0 = idle pill, 1 = expanded
    pub island_expand: Spring,
    /// Popover scale-up + fade-in: 0..1
    pub popover_in: Spring,
    pub eq_phase: f32,
}

impl Default for AnimationClock {
    fn default() -> Self {
        let mut mag = [Spring::new(1.0); MAG_SLOTS];
        for m in mag.iter_mut() {
            m.snap(1.0);
        }
        let mut app_bounce = [Spring::new(0.0); MAG_SLOTS];
        for b in app_bounce.iter_mut() {
            b.stiffness = 260.0;
            b.damping = 14.0;
            b.snap(0.0);
        }
        let mut app_scale = [Spring::new(1.0); MAG_SLOTS];
        for s in app_scale.iter_mut() {
            s.stiffness = 340.0;
            s.damping = 26.0;
            s.snap(1.0);
        }
        Self {
            last_tick: Instant::now(),
            mag,
            app_bounce,
            app_scale,
            widget_hover: [Spring::new(0.0); HOVER_SLOTS],
            dock_slide: Spring::new(0.0),
            island_expand: Spring::new(0.0),
            popover_in: Spring::new(1.0),
            eq_phase: 0.0,
        }
    }
}

impl AnimationClock {
    pub fn mag_scales(&self) -> [f32; MAG_SLOTS] {
        let mut out = [1.0; MAG_SLOTS];
        for (o, s) in out.iter_mut().zip(self.mag.iter()) {
            *o = s.value;
        }
        out
    }

    pub fn app_bounce_offsets(&self) -> [f32; MAG_SLOTS] {
        let mut out = [0.0; MAG_SLOTS];
        for (o, s) in out.iter_mut().zip(self.app_bounce.iter()) {
            *o = s.value;
        }
        out
    }

    pub fn app_presence_scales(&self) -> [f32; MAG_SLOTS] {
        let mut out = [1.0; MAG_SLOTS];
        for (o, s) in out.iter_mut().zip(self.app_scale.iter()) {
            *o = s.value;
        }
        out
    }

    /// Mac-style upward bounce when launching or restoring an application.
    pub fn trigger_app_open(&mut self, slot: usize) {
        if let Some(b) = self.app_bounce.get_mut(slot) {
            b.target = 0.0;
            b.velocity = 135.0;
        }
    }

    /// Gentle downward recoil when minimizing or closing an application.
    pub fn trigger_app_close(&mut self, slot: usize) {
        if let Some(b) = self.app_bounce.get_mut(slot) {
            b.target = 0.0;
            b.velocity = -65.0;
        }
    }

    /// Smooth scale-in pop when a newly opened app appears on the dock.
    pub fn trigger_app_appear(&mut self, slot: usize) {
        if let Some(s) = self.app_scale.get_mut(slot) {
            s.value = 0.25;
            s.velocity = 2.0;
            s.target = 1.0;
        }
    }

    /// Gaussian bell around the cursor: 34px -> ~52px under the pointer, neighbours scale in steps.
    pub fn set_magnification_cursor(&mut self, cursor_x: Option<f32>, centers_x: &[f32]) {
        for i in 0..MAG_SLOTS {
            let target = match (cursor_x, centers_x.get(i)) {
                (Some(cx), Some(&ix)) => {
                    let dist = (cx - ix).abs();
                    let sigma = 56.0;
                    1.0 + (-((dist * dist) / (2.0 * sigma * sigma))).exp() * 0.44
                }
                _ => 1.0,
            };
            self.mag[i].set_target(target);
        }
    }

    pub fn set_hover(&mut self, index: Option<usize>) {
        for i in 0..HOVER_SLOTS {
            self.widget_hover[i].set_target(if Some(i) == index { 1.0 } else { 0.0 });
        }
    }

    /// Advances every spring. When no spring is moving the caller stops the timer (0% CPU).
    pub fn tick(&mut self, eq_active: bool) -> Activity {
        let now = Instant::now();
        let dt = (now - self.last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.last_tick = now;

        let mut act = Activity::default();
        for s in self.mag.iter_mut() {
            act.dock |= s.step(dt);
        }
        for s in self.app_bounce.iter_mut() {
            act.dock |= s.step(dt);
        }
        for s in self.app_scale.iter_mut() {
            act.dock |= s.step(dt);
        }
        for s in self.widget_hover.iter_mut() {
            act.dock |= s.step(dt);
        }
        act.dock |= self.dock_slide.step(dt);
        act.island |= self.island_expand.step(dt);
        act.popover |= self.popover_in.step(dt);
        if eq_active {
            self.eq_phase = (self.eq_phase + dt * 6.0) % std::f32::consts::TAU;
            act.island = true;
        }
        act
    }

    pub fn wake(&mut self) {
        self.last_tick = Instant::now();
    }
}
