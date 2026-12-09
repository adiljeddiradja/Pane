use crate::theme::ThemeTokens;

/// Transparent headroom above the capsule so magnified icons rise cleanly (also hosts the grab-bar)
pub const MAG_HEADROOM_DIP: f32 = 16.0;

#[derive(Debug, Clone, Copy, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    fn shifted(self, dx: f32) -> Self {
        Self { x: self.x + dx, ..self }
    }
}

#[derive(Debug, Clone)]
pub struct WidgetSlotLayout {
    pub index: usize,
    pub widget_id: String,
    pub bounds: RectF,
    pub remove_badge: RectF,
}

#[derive(Debug, Clone)]
pub struct AppIconLayout {
    pub app_index: usize,
    pub bounds: RectF,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitTarget {
    None,
    DockBackground,
    Widget(usize),
    WidgetRemoveBadge(usize),
    StartButton,
    AppIcon(usize),
    MediaPrev,
    MediaPlayPause,
    MediaNext,
    TrayOverflow,
    ControlPanelButton,
    CustomizeButton,
    SliderTrack { widget_index: usize, ratio_x_thousand: u16 },
    QuickToggleWifi(usize),
    QuickToggleBluetooth(usize),
    QuickToggleWifiChevron(usize),
    QuickToggleBluetoothChevron(usize),
}

/// Shared geometry so renderer and hit-test always agree on the media buttons.
pub fn media_button_rects(b: RectF) -> (RectF, RectF, RectF) {
    let y = b.y + b.h * 0.50;
    let h = b.h * 0.46;
    let cx = b.x + b.w * 0.5;
    (
        RectF::new(cx - 45.0, y, 26.0, h),
        RectF::new(cx - 13.0, y, 26.0, h),
        RectF::new(cx + 19.0, y, 26.0, h),
    )
}

/// Two separate glass capsules: Wi-Fi (left) and Bluetooth (right).
pub fn quick_toggle_rects(b: RectF) -> (RectF, RectF) {
    let gap = 6.0;
    let hw = ((b.w - gap) * 0.5).floor();
    (
        RectF::new(b.x, b.y, hw, b.h),
        RectF::new(b.x + hw + gap, b.y, hw, b.h),
    )
}

#[derive(Debug, Clone, Default)]
pub struct DockLayout {
    pub total_width: f32,
    pub total_height: f32,
    /// Width of the (transparent) window the capsule is centred in
    pub window_w: f32,
    pub grab_at_bottom: bool,
    pub capsule_rect: RectF,
    pub slots: Vec<WidgetSlotLayout>,
    pub start_button: Option<RectF>,
    pub app_icons: Vec<AppIconLayout>,
    pub media_prev: Option<RectF>,
    pub media_play: Option<RectF>,
    pub media_next: Option<RectF>,
    pub tray_overflow_btn: Option<RectF>,
    pub control_panel_btn: Option<RectF>,
    pub customize_btn: Option<RectF>,
    /// Un-magnified icon centres: stable reference for the magnification gaussian
    pub base_centers: Vec<f32>,
}

impl DockLayout {
    /// Fluid flex layout. Every module has a preferred and a minimum width; when the safe area is
    /// too small the free space is distributed between min and preferred. Icon scales in `mag`
    /// are baked in, so the capsule widens elastically while the cursor travels over the icons.
    pub fn compute(
        widget_specs: &[(String, f32)],
        app_count: usize,
        tokens: &ThemeTokens,
        max_width: f32,
        mag: &[f32; 16],
    ) -> Self {
        let cap_y = MAG_HEADROOM_DIP;
        let inner_h = tokens.dock_height - tokens.dock_padding_y * 2.0;
        let y = cap_y + tokens.dock_padding_y;
        let scale = tokens.dock_height / 54.0;
        let icon_size = (34.0 * scale).min(inner_h);
        let icon_gap = 6.0;
        let gap = tokens.item_gap;
        let gear_w = 28.0;
        let cc_w = 28.0;
        let tray_w = 24.0;
        let cc_gap = 6.0;
        let capped_apps = app_count.min(9);
        let n = widget_specs.len();

        let mut pref = vec![0.0f32; n];
        let mut minw = vec![0.0f32; n];
        for (i, (id, base)) in widget_specs.iter().enumerate() {
            if id == "apps.dock_bar" {
                let count = (capped_apps + 1) as f32;
                pref[i] = (count * (icon_size + icon_gap) + 8.0).max(96.0);
                minw[i] = (3.0 * (icon_size + icon_gap) + 8.0).min(pref[i]);
            } else {
                pref[i] = *base * scale;
                minw[i] = (pref[i] * 0.6).max(44.0).min(pref[i]);
            }
        }

        let fixed = tokens.dock_padding_x * 2.0 + tray_w + cc_gap + cc_w + cc_gap + gear_w + gap * n as f32;
        let sum_pref: f32 = pref.iter().sum();
        let sum_min: f32 = minw.iter().sum();
        let safe_max = max_width.max(420.0);
        let t = if fixed + sum_pref <= safe_max {
            1.0
        } else if sum_pref - sum_min <= 0.0 {
            0.0
        } else {
            ((safe_max - fixed - sum_min) / (sum_pref - sum_min)).clamp(0.0, 1.0)
        };

        let mut cursor_x = tokens.dock_padding_x;
        let mut slots = Vec::with_capacity(n);
        let mut start_button = None;
        let mut app_icons = Vec::new();
        let (mut media_prev, mut media_play, mut media_next) = (None, None, None);

        for (index, (widget_id, _)) in widget_specs.iter().enumerate() {
            let alloc_w = (minw[index] + t * (pref[index] - minw[index])).round();
            let mut w = alloc_w;
            let slot_x = cursor_x;

            if widget_id == "apps.dock_bar" {
                let eff_icon = icon_size * (0.82 + 0.18 * t);
                let eff_gap = icon_gap * (0.8 + 0.2 * t);
                let capacity = (((alloc_w - 8.0) / (eff_icon + eff_gap)).floor() as usize)
                    .saturating_sub(1);
                let visible = capped_apps.min(capacity);
                // Icons share one baseline, magnified ones grow upward
                let icon_bottom = y + (inner_h - eff_icon) * 0.5 - 1.5 + eff_icon;
                let mut ax = slot_x + 4.0;
                let sw = eff_icon * mag[0];
                start_button = Some(RectF::new(ax, icon_bottom - sw, sw, sw));
                ax += sw + eff_gap;
                for k in 0..visible {
                    let iw = eff_icon * mag[(k + 1).min(15)];
                    app_icons.push(AppIconLayout {
                        app_index: k,
                        bounds: RectF::new(ax, icon_bottom - iw, iw, iw),
                    });
                    ax += iw + eff_gap;
                }
                w = (ax + 4.0 - slot_x).max(40.0);
            }

            let bounds = RectF::new(slot_x, y, w, inner_h);
            let badge = 15.0;
            let remove_badge = RectF::new(
                bounds.right() - badge * 0.75,
                bounds.y - badge * 0.25,
                badge,
                badge,
            );

            if widget_id == "media.player" {
                let (p, pl, nx) = media_button_rects(bounds);
                media_prev = Some(p);
                media_play = Some(pl);
                media_next = Some(nx);
            }

            slots.push(WidgetSlotLayout {
                index,
                widget_id: widget_id.clone(),
                bounds,
                remove_badge,
            });
            cursor_x += w + gap;
        }

        let gear_h = inner_h * 0.72;
        let tray_overflow_btn = Some(RectF::new(
            cursor_x,
            y + (inner_h - gear_h) * 0.5,
            tray_w,
            gear_h,
        ));
        cursor_x += tray_w + cc_gap;
        let control_panel_btn = Some(RectF::new(
            cursor_x,
            y + (inner_h - gear_h) * 0.5,
            cc_w,
            gear_h,
        ));
        cursor_x += cc_w + cc_gap;
        let customize_btn = Some(RectF::new(cursor_x, y + (inner_h - gear_h) * 0.5, gear_w, gear_h));
        cursor_x += gear_w + tokens.dock_padding_x;

        let total_width = cursor_x.max(220.0);
        Self {
            total_width,
            total_height: tokens.dock_height + MAG_HEADROOM_DIP,
            window_w: total_width,
            grab_at_bottom: false,
            capsule_rect: RectF::new(0.0, cap_y, total_width, tokens.dock_height),
            slots,
            start_button,
            app_icons,
            media_prev,
            media_play,
            media_next,
            tray_overflow_btn,
            control_panel_btn,
            customize_btn,
            base_centers: Vec::new(),
        }
    }

    /// Moves everything horizontally (used to centre the capsule inside its fixed-size window).
    pub fn shift(&mut self, dx: f32) {
        self.capsule_rect = self.capsule_rect.shifted(dx);
        for s in &mut self.slots {
            s.bounds = s.bounds.shifted(dx);
            s.remove_badge = s.remove_badge.shifted(dx);
        }
        self.start_button = self.start_button.map(|r| r.shifted(dx));
        for a in &mut self.app_icons {
            a.bounds = a.bounds.shifted(dx);
        }
        self.media_prev = self.media_prev.map(|r| r.shifted(dx));
        self.media_play = self.media_play.map(|r| r.shifted(dx));
        self.media_next = self.media_next.map(|r| r.shifted(dx));
        self.tray_overflow_btn = self.tray_overflow_btn.map(|r| r.shifted(dx));
        self.control_panel_btn = self.control_panel_btn.map(|r| r.shifted(dx));
        self.customize_btn = self.customize_btn.map(|r| r.shifted(dx));
    }

    pub fn app_bar_centers_x(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity(self.app_icons.len() + 1);
        if let Some(sb) = self.start_button {
            out.push(sb.x + sb.w * 0.5);
        }
        for a in &self.app_icons {
            out.push(a.bounds.x + a.bounds.w * 0.5);
        }
        out
    }

    pub fn is_over_app_bar(&self, px: f32, py: f32) -> bool {
        if py < 0.0 || py > self.total_height {
            return false;
        }
        for slot in &self.slots {
            if slot.widget_id == "apps.dock_bar" {
                return px >= slot.bounds.x - 6.0 && px <= slot.bounds.right() + 6.0;
            }
        }
        false
    }

    pub fn hit_test(&self, px: f32, py: f32, edit_mode: bool) -> HitTarget {
        if edit_mode {
            for slot in &self.slots {
                if slot.remove_badge.contains(px, py) {
                    return HitTarget::WidgetRemoveBadge(slot.index);
                }
            }
        }

        if let Some(tb) = self.tray_overflow_btn {
            if tb.contains(px, py) {
                return HitTarget::TrayOverflow;
            }
        }

        if let Some(cb) = self.control_panel_btn {
            if cb.contains(px, py) {
                return HitTarget::ControlPanelButton;
            }
        }

        if let Some(gb) = self.customize_btn {
            if gb.contains(px, py) {
                return HitTarget::CustomizeButton;
            }
        }

        if let Some(sb) = self.start_button {
            if RectF::new(sb.x, sb.y - 12.0, sb.w, sb.h + 14.0).contains(px, py) {
                return HitTarget::StartButton;
            }
        }

        for app in &self.app_icons {
            let b = app.bounds;
            if RectF::new(b.x, b.y - 12.0, b.w, b.h + 14.0).contains(px, py) {
                return HitTarget::AppIcon(app.app_index);
            }
        }

        if let Some(r) = self.media_prev {
            if r.contains(px, py) {
                return HitTarget::MediaPrev;
            }
        }
        if let Some(r) = self.media_play {
            if r.contains(px, py) {
                return HitTarget::MediaPlayPause;
            }
        }
        if let Some(r) = self.media_next {
            if r.contains(px, py) {
                return HitTarget::MediaNext;
            }
        }

        for slot in &self.slots {
            if !slot.bounds.contains(px, py) {
                continue;
            }
            if slot.widget_id == "media.volume_slider" || slot.widget_id == "sys.brightness" {
                let slider_y = slot.bounds.y + slot.bounds.h * 0.44;
                if py >= slider_y {
                    let pad = 12.0;
                    let ratio = ((px - (slot.bounds.x + pad)) / (slot.bounds.w - pad * 2.0))
                        .clamp(0.0, 1.0);
                    return HitTarget::SliderTrack {
                        widget_index: slot.index,
                        ratio_x_thousand: (ratio * 1000.0) as u16,
                    };
                }
            }
            if slot.widget_id == "sys.quick_toggles" {
                let (wifi, bt) = quick_toggle_rects(slot.bounds);
                if wifi.contains(px, py) {
                    return if px > wifi.x + wifi.w * 0.66 {
                        HitTarget::QuickToggleWifiChevron(slot.index)
                    } else {
                        HitTarget::QuickToggleWifi(slot.index)
                    };
                }
                if bt.contains(px, py) {
                    return if px > bt.x + bt.w * 0.66 {
                        HitTarget::QuickToggleBluetoothChevron(slot.index)
                    } else {
                        HitTarget::QuickToggleBluetooth(slot.index)
                    };
                }
            }
            return HitTarget::Widget(slot.index);
        }

        if self.capsule_rect.contains(px, py) {
            HitTarget::DockBackground
        } else {
            HitTarget::None
        }
    }

    pub fn drop_index_for_x(&self, px: f32) -> usize {
        for slot in &self.slots {
            if px < slot.bounds.x + slot.bounds.w * 0.5 {
                return slot.index;
            }
        }
        self.slots.len()
    }
}
