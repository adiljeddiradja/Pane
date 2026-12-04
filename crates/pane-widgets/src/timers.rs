use std::time::Instant;

#[derive(Debug)]
pub struct ProductivityTimers {
    // Pomodoro
    pub pomo_running: bool,
    pub pomo_remaining_secs: u32,
    pub pomo_session: u8,
    pub pomo_is_break: bool,
    // Countdown Timer
    pub timer_running: bool,
    pub timer_remaining_secs: u32,
    // Stopwatch
    pub sw_running: bool,
    pub sw_elapsed_secs: u32,
    last_tick: Instant,
    accum: f32,
}

impl ProductivityTimers {
    pub fn new(focus_mins: u32) -> Self {
        Self {
            pomo_running: false,
            pomo_remaining_secs: focus_mins * 60,
            pomo_session: 1,
            pomo_is_break: false,
            timer_running: false,
            timer_remaining_secs: 60,
            sw_running: false,
            sw_elapsed_secs: 0,
            last_tick: Instant::now(),
            accum: 0.0,
        }
    }

    pub fn any_running(&self) -> bool {
        self.pomo_running || self.timer_running || self.sw_running
    }

    /// Returns true if any displayed second changed.
    pub fn tick(&mut self, focus_mins: u32, break_mins: u32) -> bool {
        let now = Instant::now();
        if !self.any_running() {
            self.last_tick = now;
            self.accum = 0.0;
            return false;
        }
        self.accum += (now - self.last_tick).as_secs_f32();
        self.last_tick = now;
        if self.accum < 1.0 {
            return false;
        }
        let secs = self.accum as u32;
        self.accum -= secs as f32;

        if self.pomo_running {
            if self.pomo_remaining_secs > secs {
                self.pomo_remaining_secs -= secs;
            } else {
                self.skip_pomodoro(focus_mins, break_mins);
            }
        }
        if self.timer_running {
            if self.timer_remaining_secs > secs {
                self.timer_remaining_secs -= secs;
            } else {
                self.timer_remaining_secs = 0;
                self.timer_running = false;
            }
        }
        if self.sw_running {
            self.sw_elapsed_secs = self.sw_elapsed_secs.saturating_add(secs);
        }
        true
    }

    pub fn toggle_pomodoro(&mut self) {
        self.pomo_running = !self.pomo_running;
        self.last_tick = Instant::now();
    }

    pub fn skip_pomodoro(&mut self, focus_mins: u32, break_mins: u32) {
        if self.pomo_is_break {
            self.pomo_is_break = false;
            self.pomo_session = (self.pomo_session % 4) + 1;
            self.pomo_remaining_secs = focus_mins * 60;
        } else {
            self.pomo_is_break = true;
            self.pomo_remaining_secs = break_mins * 60;
        }
    }

    pub fn toggle_timer(&mut self) {
        if self.timer_remaining_secs == 0 {
            self.timer_remaining_secs = 60;
        }
        self.timer_running = !self.timer_running;
        self.last_tick = Instant::now();
    }

    pub fn toggle_stopwatch(&mut self) {
        self.sw_running = !self.sw_running;
        self.last_tick = Instant::now();
    }

    pub fn format_mm_ss(total: u32) -> String {
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}
