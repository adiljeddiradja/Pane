pub mod animation;
pub mod config;
pub mod desktop_widgets;
pub mod layout;
pub mod pet;
pub mod presets;
pub mod state;
pub mod theme;
pub mod widget_trait;

pub use animation::{Activity, AnimationClock, Spring};
pub use config::{
    AppConfig, CalendarEvent, DockEdge, DockSize, FullscreenBehavior, MonitorMode, NoteEntry,
    PinnedApp, TaskbarMode, TodoItem, WidgetPlacement,
};
pub use desktop_widgets::{
    ClockStyle, DesktopWidgetItem, DesktopWidgetKind, DesktopWidgetStyle, DesktopWidgetsConfig,
    WidgetScale,
};
pub use layout::{
    media_button_rects, quick_toggle_rects, DockLayout, HitTarget, RectF, WidgetSlotLayout,
    MAG_HEADROOM_DIP,
};
pub use pet::{
    CatBehavior, Particle, ParticleKind, PetAnim, PetConfig, PetHabitat, PetPose, PetSize,
    PetSoundTrigger, PetSprite, PetStepInput,
};
pub use presets::LayoutPreset;
pub use state::{
    AppEntry, AudioDevice, BtDevice, DailyWeather, DirtyFlags, DockState, DragPayload, DragState,
    FlyoutKind, HourlyWeather, IconRgba, MediaSnapshot, PopoverKind, ScreenTimeAppStat,
    ScreenTimeSnapshot, StartEntry, SystemSnapshot, TrayAppEntry, WeatherForecast, WifiNetwork,
};
pub use theme::{ColorRgba, DockTheme, ThemeTokens};
pub use widget_trait::{
    FlyoutCard, FlyoutRow, WidgetAction, WidgetCategory, WidgetMeta, WidgetRenderModel,
};
