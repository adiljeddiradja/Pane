#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::time::{Duration, Instant};

use chrono::{Datelike, Local, Timelike};
use pane_core::{
    AppConfig, CalendarEvent, ClockStyle, DesktopWidgetKind, DesktopWidgetStyle,
    DesktopWidgetsConfig, DockEdge, DockLayout, DockSize, DockState, DockTheme, DragPayload,
    DragState, FullscreenBehavior, HitTarget, PetAnim, PetHabitat, PetSize, PetSoundTrigger,
    PetSprite, PetStepInput, PinnedApp, PopoverKind, TaskbarMode, ThemeTokens, WidgetPlacement,
    WidgetScale,
};
use pane_render::{DCompSurface, GpuDevice};
use pane_ui::customizer_renderer::{
    city_page_count, customizer_hit_test, render_customizer, CustomizerHit, CITIES,
    CITIES_PER_PAGE, CUSTOMIZER_H, CUSTOMIZER_W,
};
use pane_ui::desktop_renderer::{desktop_hit_test, render_desktop_layer, DesktopHit};
use pane_ui::dock_renderer::render_dock;
use pane_ui::island_renderer::{
    island_hit_test, render_island, IslandHit, ISLAND_WIN_H, ISLAND_WIN_W,
};
use pane_ui::pet_renderer::{pet_sprite_rect_in, pet_window_dip, pet_window_size, render_pet};
use pane_ui::popover_renderer::{
    cp_control_at, list_control_at, popover_hit_test, popover_size, render_popover,
    start_hover_index, PopoverHit,
};
use pane_ui::preview_renderer::{
    preview_hit_test, render_preview, PreviewHit, PREVIEW_H, PREVIEW_VP_H, PREVIEW_VP_W,
    PREVIEW_VP_X, PREVIEW_VP_Y, PREVIEW_W,
};
use pane_widgets::{
    find_widget_meta, BackgroundUpdate, WidgetEngine, WorkerCommand, WorkerHandle,
    WM_APP_WORKER_UPDATE,
};
use pane_win32::apps::{
    activate_or_launch_app, close_app_window, close_window_hwnd, focus_window_hwnd,
};
use pane_win32::backdrop_capture::BackdropCapture;
use pane_win32::clipboard::{
    copy_files_to_clipboard, read_clipboard_entry, register_clipboard_listener,
    unregister_clipboard_listener, write_clipboard_text, WM_CLIPBOARDUPDATE_MSG,
};
use pane_win32::dwm::{exclude_from_peek, DwmThumbnail, WindowTransition};
use pane_win32::failsafe::install_failsafe_handlers;
use pane_win32::fullscreen::is_fullscreen_active_on_monitor;
use pane_win32::hotkey::{
    HotkeyManager, HOTKEY_ID_CLIPBOARD, HOTKEY_ID_OPEN_PICKER, HOTKEY_ID_TOGGLE_DOCK,
};
use pane_win32::monitor::{
    dpi_for_window, enable_per_monitor_dpi_v2, primary_monitor, MonitorMetrics,
};
use pane_win32::pet_sound::{play_meow, play_purr};
use pane_win32::pet_sprite::load_pet_sprite;
use pane_win32::startmenu::{
    launch_path, lock_workstation, move_to_recycle_bin, power_action, reveal_in_explorer,
};
use pane_win32::startup::{set_launch_at_startup, wait_for_desktop_shell_ready};
use pane_win32::system_info::open_ms_settings;
use pane_win32::taskbar::{restore_taskbar_global, TaskbarGuard};
use pane_win32::tray::{
    TrayIcon, APP_CMD_CLOSE, APP_CMD_OPEN, APP_CMD_PIN_TOGGLE, CMD_PET_SLEEP, CMD_QUIT,
    CMD_RESTORE_TASKBAR, CMD_SIZE_LARGE, CMD_SIZE_MEDIUM, CMD_SIZE_SMALL, CMD_THEME_BLACK,
    CMD_THEME_IOS, CMD_THEME_LIQUID, CMD_THEME_MIDNIGHT, CMD_THEME_WHITE, CMD_TOGGLE_AUTOHIDE,
    CMD_TOGGLE_EDGE, CMD_TOGGLE_HIDE, CMD_TOGGLE_ISLAND, CMD_TOGGLE_PET, CMD_TOGGLE_STARTUP,
    CMD_TOGGLE_ZEN, CMD_WIDGETS, DW_CMD_CLK_ANALOG, DW_CMD_CLK_SPLIT, DW_CMD_CLK_STACKED,
    DW_CMD_HIDE, DW_CMD_LOCK, DW_CMD_SCALE_LG, DW_CMD_SCALE_MD, DW_CMD_SCALE_SM, DW_CMD_SETTINGS,
    DW_CMD_SNAP, DW_CMD_STYLE_DARK, DW_CMD_STYLE_LIGHT, DW_CMD_STYLE_TYPO, PET_CMD_ANCHOR,
    PET_CMD_AUTOWALK, PET_CMD_HAB_DOCK, PET_CMD_HAB_FREE, PET_CMD_HAB_ISLAND, PET_CMD_HIDE,
    PET_CMD_MUTE, PET_CMD_SIZE_LARGE, PET_CMD_SIZE_MINI, PET_CMD_SIZE_NORMAL, PET_CMD_SLEEP,
    PET_DROP_SHELF, PET_DROP_TRASH, WM_TRAY_CALLBACK,
};
use pane_win32::tray_overflow::{collect_tray_apps, focus_tray_app};
use pane_win32::wallpaper::read_wallpaper_accent;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{
    ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
};
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
    VK_LBUTTON,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetCursorPos, GetForegroundWindow,
    GetMessageW, GetWindowLongW, GetWindowRect, IsIconic, IsWindowVisible, KillTimer, LoadCursorW,
    PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetForegroundWindow, SetTimer,
    SetWindowLongW, SetWindowPos, ShowWindow, TranslateMessage, CS_HREDRAW, CS_VREDRAW,
    GWL_EXSTYLE, HTCLIENT, HTTRANSPARENT, HWND_BOTTOM, HWND_TOPMOST, IDC_ARROW, MSG,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, SW_SHOWNOACTIVATE, WA_INACTIVE, WINDOWPOS,
    WM_ACTIVATE, WM_CHAR, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_DROPFILES, WM_ENDSESSION, WM_HOTKEY,
    WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCHITTEST, WM_QUERYENDSESSION,
    WM_RBUTTONUP, WM_TIMER,
    WM_WINDOWPOSCHANGING, WNDCLASSEXW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const PANI_PNG: &[u8] = include_bytes!("../../../assets/pani.png");

const TIMER_IDLE_POLL: usize = 1;
const TIMER_ANIM_TICK: usize = 2;
/// Active animation interval: 33ms (~30 FPS) for crisp springs & interaction.
const ANIM_INTERVAL_ACTIVE_MS: u32 = 33;
/// Relaxed animation interval: 50ms (20 FPS) for music visualizer / gentle Pani motion.
const ANIM_INTERVAL_RELAXED_MS: u32 = 50;
/// Idle maintenance interval: 1000ms (1 Hz) when dock is static, 160ms when auto-hide/hover pending.
const IDLE_INTERVAL_RELAXED_MS: u32 = 1000;
const IDLE_INTERVAL_AUTOHIDE_MS: u32 = 160;

struct AppRuntime {
    gpu: GpuDevice,
    backdrop: BackdropCapture,
    dock_hwnd: HWND,
    dock_surface: DCompSurface,
    island_hwnd: HWND,
    island_surface: Option<DCompSurface>,
    customizer_hwnd: HWND,
    customizer_surface: Option<DCompSurface>,
    popover_hwnd: HWND,
    popover_surface: Option<DCompSurface>,
    popover_slider_drag: Option<u8>, // 0 = brightness, 1 = volume
    preview_hwnd: HWND,
    preview_surface: Option<DCompSurface>,
    preview_thumb: Option<DwmThumbnail>,
    preview_app_idx: Option<usize>,
    preview_hover_pending: Option<(usize, Instant)>,
    preview_hovered: bool,
    preview_close_hovered: bool,
    transition_hwnd: HWND,
    transition_surface: Option<DCompSurface>,
    active_transition: Option<WindowTransition>,
    desktop_hwnd: HWND,
    desktop_surface: Option<DCompSurface>,
    desktop_cfg: DesktopWidgetsConfig,
    desktop_cal_year: i32,
    desktop_cal_month: u32,
    desktop_sticky_focus: bool,
    desktop_drag: Option<(usize, f32, f32)>,
    pet_hwnd: HWND,
    pet_surface: Option<DCompSurface>,
    pet_sprite: Option<PetSprite>,
    pet_anim: PetAnim,
    pet_mouse_tracked: bool,
    pet_hover_head: bool,
    pet_hover_body: bool,
    pet_head_cursor_x: Option<f32>,
    pet_dragging: bool,
    pet_drag_start: (f32, f32),
    pet_drag_moved: bool,
    pet_drag_offset: (f32, f32),
    pet_last_drag_x: f32,
    pet_drag_vx: f32,
    pet_file_hover: bool,
    pet_last_tick: Instant,
    pet_last_win_size: (u32, u32),
    pet_last_win_rect: (i32, i32, u32, u32),
    pet_last_click: Option<Instant>,
    hydration_last_reset: Instant,
    hydration_active: bool,
    customizer_tab: u8,
    city_page: usize,
    taskbar_guard: TaskbarGuard,
    _tray: TrayIcon,
    _hotkeys: HotkeyManager,
    worker: WorkerHandle,
    state: DockState,
    engine: WidgetEngine,
    monitor: MonitorMetrics,
    anim_timer_active: bool,
    anim_timer_ms: u32,
    idle_timer_ms: u32,
    mouse_tracked: bool,
    island_mouse_tracked: bool,
    dock_click_through: bool,
    edge_dwell_since: Option<Instant>,
    last_clock_sec: u32,
    last_clock_min: u32,
    last_taskbar_enforce: Instant,
    wm_taskbar_created: u32,
}

thread_local! {
    static APP: RefCell<Option<AppRuntime>> = const { RefCell::new(None) };
}

fn main() {
    enable_per_monitor_dpi_v2();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }

    std::panic::set_hook(Box::new(|info| {
        restore_taskbar_global();
        let _ = std::fs::create_dir_all(AppConfig::data_dir());
        let _ = std::fs::write(
            AppConfig::data_dir().join("crash.log"),
            format!("Pane panic: {info}\n"),
        );
    }));
    install_failsafe_handlers();

    unsafe {
        let _mutex = CreateMutexW(None, true, w!("Local\\PaneSingleInstance"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }
    }

    let is_startup = std::env::args().any(|a| a == "--startup");
    if is_startup {
        let _ = std::fs::create_dir_all(AppConfig::data_dir());
        let _ = std::fs::write(
            AppConfig::data_dir().join("startup.log"),
            format!("[{}] Pane --startup launched, waiting for shell...\n", Local::now().format("%Y-%m-%d %H:%M:%S")),
        );
        wait_for_desktop_shell_ready();
    }

    let config = AppConfig::load_or_default();
    let monitor = primary_monitor();
    let dpi_scale = monitor.scale_factor();

    let hinstance = unsafe { GetModuleHandleW(None).unwrap_or_default() };
    let cursor = unsafe { LoadCursorW(None, IDC_ARROW).unwrap_or_default() };

    register_class(hinstance.into(), w!("PaneDock"), dock_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PaneIsland"), island_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PaneCustomizer"), customizer_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PanePopover"), popover_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PanePreview"), preview_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PaneTransition"), transition_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PaneDesktopLayer"), desktop_wnd_proc, cursor);
    register_class(hinstance.into(), w!("PanePet"), pet_wnd_proc, cursor);

    let Some(dock_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PaneDock"),
        w!("Pane"),
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        100,
        100,
        960,
        72,
    ) else {
        return;
    };
    exclude_from_peek(dock_hwnd);

    let isl_w = (ISLAND_WIN_W * dpi_scale) as i32;
    let isl_h = (ISLAND_WIN_H * dpi_scale) as i32;
    let isl_x = monitor.rect.left + (monitor.width() - isl_w) / 2;
    let isl_y = monitor.rect.top;
    let Some(island_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PaneIsland"),
        w!("Pane Island"),
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        isl_x,
        isl_y,
        isl_w,
        isl_h,
    ) else {
        return;
    };
    exclude_from_peek(island_hwnd);
    unsafe {
        DragAcceptFiles(island_hwnd, true);
    }

    let Some(customizer_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PaneCustomizer"),
        w!("Customize Pane"),
        WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        200,
        140,
        (CUSTOMIZER_W * dpi_scale) as i32,
        (CUSTOMIZER_H * dpi_scale) as i32,
    ) else {
        return;
    };

    let Some(popover_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PanePopover"),
        w!("Pane Popover"),
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        300,
        200,
        (520.0 * dpi_scale) as i32,
        (380.0 * dpi_scale) as i32,
    ) else {
        return;
    };

    let Some(preview_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PanePreview"),
        w!("Pane Window Preview"),
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        0,
        0,
        (PREVIEW_W * dpi_scale) as i32,
        (PREVIEW_H * dpi_scale) as i32,
    ) else {
        return;
    };
    exclude_from_peek(preview_hwnd);

    let Some(transition_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PaneTransition"),
        w!("Pane Window Transition"),
        WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TOPMOST
            | WS_EX_TRANSPARENT
            | WS_EX_NOREDIRECTIONBITMAP,
        monitor.rect.left,
        monitor.rect.top,
        monitor.width(),
        monitor.height(),
    ) else {
        return;
    };
    exclude_from_peek(transition_hwnd);

    // Rainmeter-style Desktop Layer pinned at HWND_BOTTOM (always on wallpaper, never over apps!)
    let Some(desktop_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PaneDesktopLayer"),
        w!("Pane Desktop Widgets"),
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
        monitor.rect.left,
        monitor.rect.top,
        monitor.width(),
        monitor.height(),
    ) else {
        return;
    };
    exclude_from_peek(desktop_hwnd);
    unsafe {
        let _ = SetWindowPos(
            desktop_hwnd,
            HWND_BOTTOM,
            monitor.rect.left,
            monitor.rect.top,
            monitor.width(),
            monitor.height(),
            SWP_NOACTIVATE,
        );
    }

    let pet_win_px = (pet_window_dip(config.pet.size.px()) * dpi_scale).round() as i32;
    let Some(pet_hwnd) = create_layered_window(
        hinstance.into(),
        w!("PanePet"),
        w!("Pani Companion"),
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP,
        monitor.rect.left + monitor.width() / 2 - pet_win_px / 2,
        monitor.rect.bottom - pet_win_px - 80,
        pet_win_px,
        pet_win_px,
    ) else {
        return;
    };
    exclude_from_peek(pet_hwnd);
    unsafe {
        DragAcceptFiles(pet_hwnd, true);
    }
    let pet_sprite = load_pet_sprite(PANI_PNG);

    // Retry GPU & DirectComposition init up to 6 times during early Windows boot
    let mut gpu_opt = None;
    for _ in 0..6 {
        if let Ok(g) = GpuDevice::new() {
            gpu_opt = Some(g);
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let Some(gpu) = gpu_opt else {
        let _ = std::fs::create_dir_all(AppConfig::data_dir());
        let _ = std::fs::write(
            AppConfig::data_dir().join("startup.log"),
            "Pane failed to initialize Direct3D/Direct2D GPU device on startup.\n",
        );
        return;
    };
    let backdrop = BackdropCapture::new(&gpu.d3d_device);
    let dpi_f = monitor.dpi as f32;
    let mut dock_surface_opt = None;
    for _ in 0..6 {
        if let Ok(s) = DCompSurface::new(&gpu, dock_hwnd, 960, 72, dpi_f) {
            dock_surface_opt = Some(s);
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    let Some(dock_surface) = dock_surface_opt else {
        let _ = std::fs::create_dir_all(AppConfig::data_dir());
        let _ = std::fs::write(
            AppConfig::data_dir().join("startup.log"),
            "Pane failed to initialize DirectComposition surface on startup.\n",
        );
        return;
    };
    let island_surface = if config.island_enabled {
        DCompSurface::new(&gpu, island_hwnd, isl_w as u32, isl_h as u32, dpi_f).ok()
    } else {
        None
    };

    let desktop_cfg = DesktopWidgetsConfig::load_or_default(
        monitor.width() as f32 / dpi_scale,
        monitor.height() as f32 / dpi_scale,
    );
    let desktop_surface = if desktop_cfg.any_visible() {
        DCompSurface::new(
            &gpu,
            desktop_hwnd,
            monitor.width() as u32,
            monitor.height() as u32,
            dpi_f,
        )
        .ok()
    } else {
        None
    };
    let now_dt = Local::now();

    let taskbar_guard = TaskbarGuard::new(config.taskbar_mode);
    let _ = set_launch_at_startup(config.launch_at_startup);
    let tray = TrayIcon::new(dock_hwnd);
    let mut hotkeys = HotkeyManager::new(dock_hwnd);
    hotkeys.register_shortcut(HOTKEY_ID_TOGGLE_DOCK, &config.hotkey_toggle_dock);
    hotkeys.register_shortcut(HOTKEY_ID_OPEN_PICKER, &config.hotkey_open_picker);
    hotkeys.register_shortcut(HOTKEY_ID_CLIPBOARD, "Win+Shift+V");
    register_clipboard_listener(dock_hwnd);

    let worker = WorkerHandle::spawn(
        dock_hwnd.0 as isize,
        config.weather_lat,
        config.weather_lon,
        config.pinned_apps.clone(),
        config.unpinned_apps.clone(),
    );
    let engine = WidgetEngine::new(config.pomodoro_focus_mins);
    let mut state = DockState::new(config);
    state.wallpaper_accent = read_wallpaper_accent();
    if let Some(clip) = read_clipboard_entry() {
        state.clipboard_history.push(clip);
    }
    let wm_taskbar_created = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };

    let mut runtime = AppRuntime {
        gpu,
        backdrop,
        dock_hwnd,
        dock_surface,
        island_hwnd,
        island_surface,
        customizer_hwnd,
        customizer_surface: None,
        popover_hwnd,
        popover_surface: None,
        popover_slider_drag: None,
        preview_hwnd,
        preview_surface: None,
        preview_thumb: None,
        preview_app_idx: None,
        preview_hover_pending: None,
        preview_hovered: false,
        preview_close_hovered: false,
        transition_hwnd,
        transition_surface: None,
        active_transition: None,
        desktop_hwnd,
        desktop_surface,
        desktop_cfg,
        desktop_cal_year: now_dt.year(),
        desktop_cal_month: now_dt.month(),
        desktop_sticky_focus: false,
        desktop_drag: None,
        pet_hwnd,
        pet_surface: None,
        pet_sprite,
        pet_anim: PetAnim::new(),
        pet_mouse_tracked: false,
        pet_hover_head: false,
        pet_hover_body: false,
        pet_head_cursor_x: None,
        pet_dragging: false,
        pet_drag_start: (0.0, 0.0),
        pet_drag_moved: false,
        pet_drag_offset: (0.0, 0.0),
        pet_last_drag_x: 0.0,
        pet_drag_vx: 0.0,
        pet_file_hover: false,
        pet_last_tick: Instant::now(),
        pet_last_win_size: (0, 0),
        pet_last_win_rect: (i32::MIN, i32::MIN, 0, 0),
        pet_last_click: None,
        hydration_last_reset: Instant::now(),
        hydration_active: false,
        customizer_tab: 0,
        city_page: 0,
        taskbar_guard,
        _tray: tray,
        _hotkeys: hotkeys,
        worker,
        state,
        engine,
        monitor,
        anim_timer_active: false,
        anim_timer_ms: 0,
        idle_timer_ms: 0,
        mouse_tracked: false,
        island_mouse_tracked: false,
        dock_click_through: false,
        edge_dwell_since: None,
        last_clock_sec: 99,
        last_clock_min: 99,
        last_taskbar_enforce: Instant::now() - Duration::from_secs(10),
        wm_taskbar_created,
    };

    // Capture initial clean desktop backdrop BEFORE showing the dock so it is visible in screenshots/share-screen with 0 feedback loop
    runtime.relayout_and_render();
    runtime.render_island_window();
    runtime.render_desktop_window();
    let pet_active = runtime.update_pet_frame();
    if pet_active {
        runtime.ensure_anim_timer(true);
    }
    let init_idle_ms = if runtime.state.config.auto_hide {
        IDLE_INTERVAL_AUTOHIDE_MS
    } else {
        IDLE_INTERVAL_RELAXED_MS
    };
    runtime.idle_timer_ms = init_idle_ms;
    unsafe {
        let _ = ShowWindow(dock_hwnd, SW_SHOWNOACTIVATE);
        if runtime.state.config.island_enabled {
            let _ = ShowWindow(island_hwnd, SW_SHOWNOACTIVATE);
        }
        let _ = SetTimer(dock_hwnd, TIMER_IDLE_POLL, init_idle_ms, None);
    }

    APP.with(|cell| {
        *cell.borrow_mut() = Some(runtime);
    });

    unsafe {
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    APP.with(|cell| {
        if let Some(rt) = cell.borrow_mut().take() {
            unregister_clipboard_listener(rt.dock_hwnd);
            let _ = rt.worker.cmd_tx.send(WorkerCommand::Shutdown);
            drop(rt);
        }
    });
    restore_taskbar_global();
}

impl AppRuntime {
    fn compute_layout(&mut self) -> f32 {
        let tokens = ThemeTokens::resolve(self.state.config.theme, self.state.config.size);
        let scale = (dpi_for_window(self.dock_hwnd) as f32) / 96.0;
        let max_dip_w = (self.monitor.width() as f32 / scale) - 48.0;

        let specs: Vec<(String, f32)> = self
            .state
            .config
            .dock_widgets
            .iter()
            .map(|w| {
                let def_w = find_widget_meta(&w.id).map(|m| m.default_width).unwrap_or(110.0);
                (w.id.clone(), def_w)
            })
            .collect();

        let ones = [1.0f32; 16];
        let base_layout = DockLayout::compute(&specs, self.state.apps.len(), &tokens, max_dip_w, &ones);
        let win_w = (base_layout.total_width + 110.0).min(max_dip_w);
        let base_shift = (win_w - base_layout.total_width) * 0.5;
        let base_centers: Vec<f32> = base_layout
            .app_bar_centers_x()
            .into_iter()
            .map(|c| c + base_shift)
            .collect();

        let mag = self.state.animations.mag_scales();
        let mut live = DockLayout::compute(&specs, self.state.apps.len(), &tokens, max_dip_w, &mag);
        let shift = (win_w - live.total_width).max(0.0) * 0.5;
        live.shift(shift);
        live.window_w = win_w.max(live.total_width);
        live.base_centers = base_centers;
        self.state.layout = live;
        scale
    }

    fn relayout_and_render(&mut self) {
        self.monitor = primary_monitor();
        let scale = self.compute_layout();

        let px_w = (self.state.layout.window_w * scale).round() as i32;
        let px_h = (self.state.layout.total_height * scale).round() as i32;
        let margin = (8.0 * scale) as i32;

        let anchor_rect = if self.state.config.taskbar_mode == TaskbarMode::KeepNative {
            self.monitor.work_rect
        } else {
            self.monitor.rect
        };
        let x = anchor_rect.left + ((anchor_rect.right - anchor_rect.left) - px_w) / 2;
        let y = match self.state.config.edge {
            DockEdge::Bottom => anchor_rect.bottom - px_h - margin,
            DockEdge::Top => anchor_rect.top + margin,
        };

        unsafe {
            let _ = SetWindowPos(self.dock_hwnd, HWND_TOPMOST, x, y, px_w, px_h, SWP_NOACTIVATE);
        }

        let dpi_f = scale * 96.0;
        let _ = self.dock_surface.resize(&self.gpu, px_w as u32, px_h as u32, dpi_f);
        // Use live per-pixel translucent glass (no stale frozen DXGI snapshot from startup)
        render_dock(
            &self.gpu,
            &self.dock_surface,
            None,
            None,
            &self.state,
            &self.engine,
            scale,
        );
        self.state.dirty.clear();
    }

    fn render_dock_fast(&mut self) {
        let scale = self.compute_layout();
        render_dock(
            &self.gpu,
            &self.dock_surface,
            None,
            None,
            &self.state,
            &self.engine,
            scale,
        );
    }

    fn render_island_window(&mut self) {
        if !self.state.config.island_enabled || self.state.hidden_by_fullscreen {
            unsafe {
                let _ = ShowWindow(self.island_hwnd, SW_HIDE);
            }
            return;
        }
        let scale = self.monitor.scale_factor();
        let w = (ISLAND_WIN_W * scale) as i32;
        let h = (ISLAND_WIN_H * scale) as i32;
        let x = self.monitor.rect.left + (self.monitor.width() - w) / 2;
        let y = self.monitor.rect.top;
        if self.island_surface.is_none() {
            self.island_surface =
                DCompSurface::new(&self.gpu, self.island_hwnd, w as u32, h as u32, self.monitor.dpi as f32).ok();
        }
        unsafe {
            let _ = SetWindowPos(self.island_hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
        if let Some(surf) = &self.island_surface {
            render_island(&self.gpu, surf, &self.state, &self.engine);
        }
    }

    fn render_desktop_window(&mut self) {
        if !self.desktop_cfg.any_visible() {
            unsafe {
                let _ = ShowWindow(self.desktop_hwnd, SW_HIDE);
            }
            self.desktop_surface = None;
            return;
        }
        let w = self.monitor.width() as u32;
        let h = self.monitor.height() as u32;
        if self.desktop_surface.is_none() {
            self.desktop_surface =
                DCompSurface::new(&self.gpu, self.desktop_hwnd, w, h, self.monitor.dpi as f32).ok();
        }
        unsafe {
            let _ = SetWindowPos(
                self.desktop_hwnd,
                HWND_BOTTOM,
                self.monitor.rect.left,
                self.monitor.rect.top,
                w as i32,
                h as i32,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        if let Some(surf) = &self.desktop_surface {
            let _ = surf;
            render_desktop_layer(
                &self.gpu,
                surf,
                &self.state,
                &self.desktop_cfg,
                self.desktop_cal_year,
                self.desktop_cal_month,
                self.desktop_sticky_focus,
                self.desktop_drag.map(|(i, _, _)| i),
            );
        }
    }

    fn is_pet_visible(&self) -> bool {
        if !self.state.config.pet.enabled
            || self.state.hidden_by_fullscreen
            || self.pet_sprite.is_none()
        {
            return false;
        }
        if self.state.config.pet.habitat == PetHabitat::DockPerch
            && !self.pet_dragging
            && (!self.state.is_dock_visible()
                || (self.dock_click_through && self.state.animations.dock_slide.value >= 0.98))
        {
            return false;
        }
        true
    }

    fn update_pet_frame(&mut self) -> bool {
        if !self.is_pet_visible() {
            unsafe {
                let _ = ShowWindow(self.pet_hwnd, SW_HIDE);
            }
            self.pet_surface = None;
            self.pet_last_win_size = (0, 0);
            return false;
        }

        // Check Hydration / Break Reminder interval (default 90 min)
        let hyd_mins = self.state.config.pet.hydration_interval_mins;
        if hyd_mins > 0
            && !self.hydration_active
            && self.hydration_last_reset.elapsed() >= Duration::from_secs(hyd_mins as u64 * 60)
        {
            self.hydration_active = true;
            if !self.state.config.pet.mute_sound && !self.state.config.pet.sleep {
                play_meow();
            }
        }

        let now = Instant::now();
        let dt = now.duration_since(self.pet_last_tick).as_secs_f32().clamp(0.001, 0.05);
        self.pet_last_tick = now;

        let scale = self.monitor.scale_factor();
        let sprite_dip = self.state.config.pet.size.px();
        let (win_w_dip, win_h_dip) = pet_window_size(sprite_dip, self.hydration_active);
        let win_w_px = (win_w_dip * scale).round() as u32;
        let win_h_px = (win_h_dip * scale).round() as u32;

        if self.pet_surface.is_none() || self.pet_last_win_size != (win_w_px, win_h_px) {
            self.pet_surface = DCompSurface::new(
                &self.gpu,
                self.pet_hwnd,
                win_w_px,
                win_h_px,
                self.monitor.dpi as f32,
            )
            .ok();
            self.pet_last_win_size = (win_w_px, win_h_px);
        }

        let tokens = ThemeTokens::resolve(self.state.config.theme, self.state.config.size);
        let mut walk_min_x = self.monitor.rect.left as f32 + 64.0;
        let mut walk_max_x = self.monitor.rect.right as f32 - 64.0;

        if !self.pet_dragging {
            match self.state.config.pet.habitat {
                PetHabitat::DockPerch => {
                    let mut dock_rc = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(self.dock_hwnd, &mut dock_rc);
                    }
                    let cap_left = dock_rc.left as f32 + self.state.layout.capsule_rect.x * scale;
                    let cap_w = (self.state.layout.capsule_rect.w * scale).max(160.0);
                    let margin = (sprite_dip * 0.55 * scale).min(cap_w * 0.35);
                    walk_min_x = cap_left + margin;
                    walk_max_x = (cap_left + cap_w - margin).max(walk_min_x + 4.0);
                    if self.pet_anim.x < walk_min_x - 20.0 || self.pet_anim.x > walk_max_x + 20.0 {
                        self.pet_anim.x = (walk_min_x + walk_max_x) * 0.5;
                        self.pet_anim.target_x = self.pet_anim.x;
                    }
                    let slide = self.state.animations.dock_slide.value.clamp(0.0, 1.0);
                    let dy = slide * (tokens.dock_height + 14.0);
                    let roof_y =
                        dock_rc.top as f32 + (self.state.layout.capsule_rect.y + dy) * scale;
                    self.pet_anim.y = roof_y + 2.0 * scale;
                }
                PetHabitat::IslandPerch => {
                    let mut isl_rc = RECT::default();
                    unsafe {
                        let _ = GetWindowRect(self.island_hwnd, &mut isl_rc);
                    }
                    let expand = self.state.animations.island_expand.value.clamp(0.0, 1.0);
                    let pill_w = 196.0 + expand * 164.0;
                    let center_x = isl_rc.left as f32 + (ISLAND_WIN_W * 0.5) * scale;
                    self.pet_anim.x = center_x + (pill_w * 0.42) * scale;
                    self.pet_anim.y = isl_rc.top as f32 + 12.0 * scale + sprite_dip * 0.14 * scale;
                }
                PetHabitat::FreeRoam => {
                    let mut anchored = false;
                    if self.state.config.pet.anchor_active_window {
                        unsafe {
                            let fg = GetForegroundWindow();
                            if fg.0 != std::ptr::null_mut()
                                && fg != self.pet_hwnd
                                && fg != self.dock_hwnd
                                && fg != self.island_hwnd
                                && fg != self.desktop_hwnd
                                && fg != self.popover_hwnd
                                && fg != self.customizer_hwnd
                                && IsWindowVisible(fg).as_bool()
                                && !IsIconic(fg).as_bool()
                            {
                                let mut r = RECT::default();
                                if GetWindowRect(fg, &mut r).is_ok()
                                    && (r.right - r.left) > 220
                                    && (r.bottom - r.top) > 120
                                    && r.top > self.monitor.rect.top + 8
                                {
                                    let win_min = (r.left as f32 + 44.0 * scale)
                                        .max(self.monitor.rect.left as f32 + 40.0);
                                    let win_max = (r.right as f32 - 140.0 * scale)
                                        .min(self.monitor.rect.right as f32 - 40.0)
                                        .max(win_min + 4.0);
                                    walk_min_x = win_min;
                                    walk_max_x = win_max;
                                    if !self.state.config.pet.auto_walk
                                        || self.pet_anim.x < win_min - 12.0
                                        || self.pet_anim.x > win_max + 12.0
                                    {
                                        self.pet_anim.x = win_max;
                                        self.pet_anim.target_x = self.pet_anim.x;
                                    }
                                    self.pet_anim.y = r.top as f32 + 2.0 * scale;
                                    anchored = true;
                                }
                            }
                        }
                    }
                    if !anchored {
                        if self.state.config.pet.free_x < 0.0 || self.state.config.pet.free_y < 0.0
                        {
                            self.state.config.pet.free_x =
                                self.monitor.rect.right as f32 - 120.0 * scale;
                            self.state.config.pet.free_y =
                                self.monitor.rect.bottom as f32 - 96.0 * scale;
                        }
                        walk_min_x = self.monitor.rect.left as f32 + 56.0 * scale;
                        walk_max_x = (self.monitor.rect.right as f32 - 56.0 * scale)
                            .max(walk_min_x + 4.0);
                        if !self.state.config.pet.auto_walk {
                            self.pet_anim.x = self.state.config.pet.free_x.clamp(
                                self.monitor.rect.left as f32 + 24.0,
                                self.monitor.rect.right as f32 - 24.0,
                            );
                        } else if self.pet_anim.x < walk_min_x - 20.0
                            || self.pet_anim.x > walk_max_x + 20.0
                        {
                            self.pet_anim.x =
                                self.state.config.pet.free_x.clamp(walk_min_x, walk_max_x);
                            self.pet_anim.target_x = self.pet_anim.x;
                        }
                        self.pet_anim.y = self.state.config.pet.free_y.clamp(
                            self.monitor.rect.top as f32 + sprite_dip * scale,
                            self.monitor.rect.bottom as f32 - 8.0,
                        );
                    }
                }
            }
        }

        // When hydration reminder is active, gently walk Pani toward bottom-center of screen
        if self.hydration_active && !self.pet_dragging {
            let cx = self.monitor.rect.left as f32 + self.monitor.width() as f32 * 0.5;
            self.pet_anim.target_x = cx;
            let dx = cx - self.pet_anim.x;
            if dx.abs() > 4.0 {
                self.pet_anim.x += dx.signum() * (55.0 * dt).min(dx.abs());
            }
        }

        // Detect external file drag hovering over Pani (LMB held while cursor enters Pani)
        self.pet_file_hover = if !self.pet_dragging {
            unsafe {
                let lmb = (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0;
                if lmb {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let mut rc = RECT::default();
                    let _ = GetWindowRect(self.pet_hwnd, &mut rc);
                    let lx = (pt.x - rc.left) as f32 / scale;
                    let ly = (pt.y - rc.top) as f32 / scale;
                    pet_sprite_rect_in(win_w_dip, win_h_dip, sprite_dip).contains(lx, ly)
                } else {
                    false
                }
            }
        } else {
            false
        };

        let battery_low =
            self.state.system.battery_percent < 20 && !self.state.system.battery_charging;
        let input = PetStepInput {
            dt,
            habitat: self.state.config.pet.habitat,
            auto_walk: self.state.config.pet.auto_walk && !self.hydration_active,
            sleep: self.state.config.pet.sleep,
            music: self.state.media.playing,
            hover_head: self.pet_hover_head,
            hover_body: self.pet_hover_body,
            head_cursor_x: if self.pet_hover_head {
                self.pet_head_cursor_x
            } else {
                None
            },
            dragging: self.pet_dragging,
            file_hover: self.pet_file_hover,
            walk_min_x,
            walk_max_x,
            sprite_dip,
            win_dip: win_w_dip,
            drag_vx: self.pet_drag_vx,
            battery_low,
            battery_charging: self.state.system.battery_charging,
            hydration_active: self.hydration_active,
        };
        self.pet_drag_vx *= 0.80;

        let pose = self.pet_anim.step(&input);
        if !self.state.config.pet.mute_sound {
            match pose.sound {
                PetSoundTrigger::Meow => play_meow(),
                PetSoundTrigger::Purr => play_purr(),
                PetSoundTrigger::None => {}
            }
        }
        if self.state.config.pet.habitat == PetHabitat::FreeRoam
            && self.state.config.pet.auto_walk
            && !self.state.config.pet.anchor_active_window
            && !self.pet_dragging
        {
            self.state.config.pet.free_x = self.pet_anim.x;
        }
        let wx = (self.pet_anim.x - win_w_px as f32 * 0.5).round() as i32;
        let wy = (self.pet_anim.y - (win_h_dip - 7.0) * scale).round() as i32;
        let next_rect = (wx, wy, win_w_px, win_h_px);
        if next_rect != self.pet_last_win_rect {
            self.pet_last_win_rect = next_rect;
            unsafe {
                let _ = SetWindowPos(
                    self.pet_hwnd,
                    HWND_TOPMOST,
                    wx,
                    wy,
                    win_w_px as i32,
                    win_h_px as i32,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
        }

        if let (Some(surf), Some(sprite)) = (&self.pet_surface, &self.pet_sprite) {
            render_pet(
                &self.gpu,
                surf,
                &self.state,
                sprite,
                sprite_dip,
                &pose,
                self.pet_anim.facing,
                &self.pet_anim.particles,
            );
        }

        self.pet_anim.is_animating(&input)
    }

    fn handle_pet_command(&mut self, cmd: u32) {
        match cmd {
            PET_CMD_HAB_DOCK => {
                self.state.config.pet.habitat = PetHabitat::DockPerch;
                self.pet_anim.walking = false;
            }
            PET_CMD_HAB_ISLAND => {
                self.state.config.pet.habitat = PetHabitat::IslandPerch;
                self.pet_anim.walking = false;
            }
            PET_CMD_HAB_FREE => {
                self.state.config.pet.habitat = PetHabitat::FreeRoam;
                self.state.config.pet.auto_walk = true;
                self.state.config.pet.free_x = self.pet_anim.x;
                self.state.config.pet.free_y = self.pet_anim.y;
                self.pet_anim.walking = false;
            }
            PET_CMD_AUTOWALK => {
                self.state.config.pet.auto_walk = !self.state.config.pet.auto_walk;
                if self.state.config.pet.auto_walk {
                    self.state.config.pet.habitat = PetHabitat::FreeRoam;
                }
                self.pet_anim.walking = false;
            }
            PET_CMD_ANCHOR => {
                self.state.config.pet.anchor_active_window =
                    !self.state.config.pet.anchor_active_window;
                if self.state.config.pet.anchor_active_window {
                    self.state.config.pet.habitat = PetHabitat::FreeRoam;
                }
            }
            PET_CMD_SIZE_MINI => self.state.config.pet.size = PetSize::Mini,
            PET_CMD_SIZE_NORMAL => self.state.config.pet.size = PetSize::Normal,
            PET_CMD_SIZE_LARGE => self.state.config.pet.size = PetSize::Large,
            PET_CMD_SLEEP => self.state.config.pet.sleep = !self.state.config.pet.sleep,
            PET_CMD_MUTE => self.state.config.pet.mute_sound = !self.state.config.pet.mute_sound,
            PET_CMD_HIDE => self.state.config.pet.enabled = false,
            _ => return,
        }
        let _ = self.state.config.save_atomic();
        let active = self.update_pet_frame();
        if active {
            self.ensure_anim_timer(true);
        }
        if self.state.customizer_open {
            self.render_customizer_window();
        }
    }

    fn ensure_anim_timer(&mut self, enable: bool) {
        if enable {
            if !self.anim_timer_active {
                // Reset clock ONLY when waking from idle so continuous WM_MOUSEMOVE never starves dt
                self.state.animations.wake();
                self.pet_last_tick = Instant::now();
            }
            if !self.anim_timer_active || self.anim_timer_ms != ANIM_INTERVAL_ACTIVE_MS {
                unsafe {
                    let _ = SetTimer(
                        self.dock_hwnd,
                        TIMER_ANIM_TICK,
                        ANIM_INTERVAL_ACTIVE_MS,
                        None,
                    );
                }
                self.anim_timer_active = true;
                self.anim_timer_ms = ANIM_INTERVAL_ACTIVE_MS;
            }
        } else if self.anim_timer_active {
            unsafe {
                let _ = KillTimer(self.dock_hwnd, TIMER_ANIM_TICK);
            }
            self.anim_timer_active = false;
            self.anim_timer_ms = 0;
        }
    }

    fn set_anim_timer_relaxed(&mut self, relaxed: bool) {
        if !self.anim_timer_active {
            return;
        }
        let target_ms = if relaxed {
            ANIM_INTERVAL_RELAXED_MS
        } else {
            ANIM_INTERVAL_ACTIVE_MS
        };
        if self.anim_timer_ms != target_ms {
            unsafe {
                let _ = SetTimer(self.dock_hwnd, TIMER_ANIM_TICK, target_ms, None);
            }
            self.anim_timer_ms = target_ms;
        }
    }

    fn sync_idle_timer_rate(&mut self) {
        let want_fast = self.state.config.auto_hide || self.preview_hover_pending.is_some();
        let target_ms = if want_fast {
            IDLE_INTERVAL_AUTOHIDE_MS
        } else {
            IDLE_INTERVAL_RELAXED_MS
        };
        if self.idle_timer_ms != target_ms {
            self.idle_timer_ms = target_ms;
            unsafe {
                let _ = SetTimer(self.dock_hwnd, TIMER_IDLE_POLL, target_ms, None);
            }
        }
    }

    fn set_dock_click_through(&mut self, enable: bool) {
        if self.dock_click_through == enable {
            return;
        }
        self.dock_click_through = enable;
        unsafe {
            let cur = GetWindowLongW(self.dock_hwnd, GWL_EXSTYLE) as u32;
            let next = if enable {
                cur | WS_EX_TRANSPARENT.0
            } else {
                cur & !WS_EX_TRANSPARENT.0
            };
            SetWindowLongW(self.dock_hwnd, GWL_EXSTYLE, next as i32);
        }
    }

    fn evaluate_auto_hide(&mut self) {
        let locked_open = !self.state.config.auto_hide
            || self.state.active_popover.is_some()
            || self.state.customizer_open
            || self.preview_hovered
            || self.state.slider_drag.is_some()
            || self.state.drag.is_some();

        let target = if locked_open {
            self.edge_dwell_since = None;
            0.0
        } else {
            let mut pt = POINT::default();
            let got_pt = unsafe { GetCursorPos(&mut pt).is_ok() };
            let bottom = self.monitor.rect.bottom;
            let scale = self.monitor.scale_factor();
            let keep_band = (68.0 * scale) as i32;
            let at_bottom_edge = got_pt
                && pt.y >= bottom - 2
                && pt.x >= self.monitor.rect.left + 80
                && pt.x <= self.monitor.rect.right - 80;
            let currently_shown = self.state.animations.dock_slide.target < 0.5;

            if currently_shown {
                self.edge_dwell_since = None;
                if self.state.hidden_by_fullscreen {
                    1.0
                } else if got_pt && pt.y >= bottom - keep_band {
                    0.0
                } else {
                    1.0
                }
            } else if at_bottom_edge {
                // Require 160ms intentional dwell at the bottom 2px edge so typing in bottom chat boxes never triggers false pop-ups
                let since = *self.edge_dwell_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_millis(160) {
                    self.edge_dwell_since = None;
                    0.0
                } else {
                    1.0
                }
            } else {
                self.edge_dwell_since = None;
                1.0
            }
        };

        // Make dock 100% click-through & physically hidden (SW_HIDE) once slid down so bottom chat boxes work 100% undisturbed!
        self.set_dock_click_through(target > 0.5);
        if target < 0.5 && self.state.is_dock_visible() {
            unsafe {
                let _ = ShowWindow(self.dock_hwnd, SW_SHOWNOACTIVATE);
            }
        } else if target > 0.5 && self.state.animations.dock_slide.value >= 0.98 {
            unsafe {
                let _ = ShowWindow(self.dock_hwnd, SW_HIDE);
            }
        }

        if (self.state.animations.dock_slide.target - target).abs() > 0.01 {
            self.state.animations.dock_slide.set_target(target);
            self.state.animations.wake();
            self.ensure_anim_timer(true);
        }
    }

    /// Event-driven handler invoked immediately on WM_APP_WORKER_UPDATE when the background
    /// worker pushes fresh telemetry, media, apps, weather, or scan results.
    fn drain_worker_updates(&mut self) {
        let mut dock_changed = false;
        let mut pop_changed = false;
        let mut island_changed = false;
        let mut desktop_changed = false;

        while let Ok(upd) = self.worker.update_rx.try_recv() {
            match upd {
                BackgroundUpdate::System(s) => {
                    self.state.system = s;
                    dock_changed = true;
                    island_changed = true;
                    pop_changed = true;
                    desktop_changed = true;
                }
                BackgroundUpdate::Media(m) => {
                    self.state.media = m;
                    self.state.media_updated = Instant::now();
                    dock_changed = true;
                    island_changed = true;
                    desktop_changed = true;
                }
                BackgroundUpdate::Apps(a) => {
                    if !self.state.apps.is_empty() {
                        for (i, app) in a.iter().enumerate() {
                            let existed = self
                                .state
                                .apps
                                .iter()
                                .any(|old| old.name.eq_ignore_ascii_case(&app.name));
                            if !existed {
                                self.state.animations.trigger_app_appear(i + 1);
                                self.ensure_anim_timer(true);
                            }
                        }
                    }
                    self.state.apps = a;
                    dock_changed = true;
                }
                BackgroundUpdate::ScreenTime(st) => {
                    self.state.screen_time = st;
                    dock_changed = true;
                }
                BackgroundUpdate::Weather(w) => {
                    self.state.weather = w;
                    dock_changed = true;
                    pop_changed = true;
                    desktop_changed = true;
                }
                BackgroundUpdate::StartIndex(idx) => {
                    self.state.start_index = idx;
                    pop_changed = true;
                }
                BackgroundUpdate::WifiNetworks(nets) => {
                    self.state.wifi_networks = nets;
                    self.state.wifi_scanning = false;
                    self.state.wifi_busy_ssid = None;
                    pop_changed = true;
                }
                BackgroundUpdate::BtDevices(devs) => {
                    self.state.bt_devices = devs;
                    self.state.bt_scanning = false;
                    self.state.bt_busy_addr = None;
                    pop_changed = true;
                }
                BackgroundUpdate::AudioDevices(devs) => {
                    self.state.audio_devices = devs;
                    pop_changed = true;
                }
            }
        }

        if self.state.media.playing
            && self.state.config.island_enabled
            && !self.state.hidden_by_fullscreen
        {
            self.ensure_anim_timer(true);
        }

        if dock_changed && self.state.is_dock_visible() {
            self.relayout_and_render();
        }
        if pop_changed && self.state.active_popover.is_some() {
            self.render_popover_window();
        }
        if island_changed {
            self.render_island_window();
        }
        if desktop_changed && self.desktop_cfg.any_visible() {
            self.render_desktop_window();
        }
    }

    /// Low-frequency idle maintenance (1 Hz normally; 160ms only when auto-hide/preview dwell active).
    /// Performs ZERO repaints when nothing changed.
    fn on_idle_maintenance(&mut self) {
        let mut dock_changed = false;
        let mut pop_changed = false;
        let mut island_changed = false;
        let mut desktop_changed = false;

        // Expire 3s power-confirm arming automatically
        if let Some((_, at)) = self.state.power_armed {
            if at.elapsed() > Duration::from_secs(3) {
                self.state.power_armed = None;
                pop_changed = true;
            }
        }

        if self.engine.timers.tick(
            self.state.config.pomodoro_focus_mins,
            self.state.config.pomodoro_break_mins,
        ) {
            dock_changed = true;
            island_changed = true;
        }

        if self.state.config.fullscreen_behavior == FullscreenBehavior::AutoRetreat {
            let fs = is_fullscreen_active_on_monitor(self.monitor.rect, self.dock_hwnd);
            if fs != self.state.hidden_by_fullscreen {
                self.state.hidden_by_fullscreen = fs;
                island_changed = true;
            }
        }

        // Enforce native taskbar hidden at most every 2s (uses FindWindowW/FindWindowExW, zero EnumWindows)
        if self.last_taskbar_enforce.elapsed() >= Duration::from_secs(2) {
            self.last_taskbar_enforce = Instant::now();
            self.taskbar_guard.enforce_hidden();
        }

        self.evaluate_auto_hide();
        self.sync_idle_timer_rate();

        // Update Liquid Glass refracted backdrop ONLY when theme uses backdrop shader;
        // release DXGI Desktop Duplication buffers immediately when not needed to save RAM.
        if self.state.config.theme.uses_backdrop_shader() {
            if self.state.is_dock_visible() && self.state.animations.dock_slide.value < 0.98 {
                let mut rc = RECT::default();
                unsafe {
                    let _ = GetWindowRect(self.dock_hwnd, &mut rc);
                }
                if self.backdrop.capture_if_dirty(
                    &self.gpu.d3d_device,
                    &self.gpu.d3d_context,
                    rc,
                    false,
                ) {
                    dock_changed = true;
                }
            }
        } else {
            self.backdrop.release();
        }

        // Dock & Island only display HH:MM -> repaint ONLY when the minute changes (not every second!)
        let now_local = Local::now();
        let min = now_local.minute();
        let sec = now_local.second();
        if min != self.last_clock_min {
            self.last_clock_min = min;
            if self.state.config.dock_widgets.iter().any(|w| w.id == "clock.calendar") {
                dock_changed = true;
            }
            island_changed = true;
            desktop_changed = true;
        }
        if sec != self.last_clock_sec {
            self.last_clock_sec = sec;
            // Only redraw desktop layer every second if a visible desktop clock shows seconds
            if self.desktop_cfg.widgets.iter().any(|w| {
                w.enabled
                    && w.kind == DesktopWidgetKind::GiantClock
                    && matches!(w.clock_style, ClockStyle::SplitModern | ClockStyle::AnalogGlass)
            }) {
                desktop_changed = true;
            }
        }

        if dock_changed && self.state.is_dock_visible() {
            self.relayout_and_render();
        }
        if pop_changed && self.state.active_popover.is_some() {
            self.render_popover_window();
        }
        if island_changed {
            self.render_island_window();
        }
        if desktop_changed && self.desktop_cfg.any_visible() {
            self.render_desktop_window();
        }
    }

    fn sync_dock_visibility(&mut self) {
        unsafe {
            let cmd = if self.state.is_dock_visible() {
                SW_SHOWNOACTIVATE
            } else {
                SW_HIDE
            };
            let _ = ShowWindow(self.dock_hwnd, cmd);
        }
    }

    fn open_customizer(&mut self) {
        self.state.customizer_open = true;
        self.state.edit_mode = true;
        if let Some(idx) = CITIES
            .iter()
            .position(|(c, _, _)| c.eq_ignore_ascii_case(&self.state.config.weather_city))
        {
            self.city_page = idx / CITIES_PER_PAGE;
        }
        self.state.animations.dock_slide.set_target(0.0);
        let scale = self.monitor.scale_factor();
        let w = (CUSTOMIZER_W * scale) as i32;
        let h = (CUSTOMIZER_H * scale) as i32;
        let x = self.monitor.rect.left + (self.monitor.width() - w) / 2;
        let y = self.monitor.rect.top + (self.monitor.height() - h) / 2 - 20;

        if self.customizer_surface.is_none() {
            self.customizer_surface = DCompSurface::new(
                &self.gpu,
                self.customizer_hwnd,
                w as u32,
                h as u32,
                self.monitor.dpi as f32,
            )
            .ok();
        }
        unsafe {
            let _ = SetWindowPos(self.customizer_hwnd, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW);
            let _ = ShowWindow(self.customizer_hwnd, SW_SHOW);
        }
        self.render_customizer_window();
        self.relayout_and_render();
    }

    fn close_customizer(&mut self) {
        self.state.customizer_open = false;
        self.state.edit_mode = false;
        unsafe {
            let _ = ShowWindow(self.customizer_hwnd, SW_HIDE);
        }
        self.customizer_surface = None;
        self.relayout_and_render();
    }

    fn render_customizer_window(&self) {
        if let Some(surf) = &self.customizer_surface {
            render_customizer(
                &self.gpu,
                surf,
                &self.state,
                &self.desktop_cfg,
                self.customizer_tab,
                self.city_page,
            );
        }
    }

    fn open_popover(&mut self, kind: PopoverKind, anchor_x_dip: f32) {
        if self.state.active_popover.as_ref() == Some(&kind) {
            self.close_popover();
            return;
        }
        // Kick off fresh async OS queries for interactive system popovers
        match &kind {
            PopoverKind::Start => {
                self.state.start_query.clear();
                self.state.start_selected = 0;
                self.state.start_hovered = None;
                self.state.power_armed = None;
                if self.state.start_index.is_empty() {
                    let _ = self.worker.cmd_tx.send(WorkerCommand::IndexStartMenu);
                }
            }
            PopoverKind::Wifi => {
                self.state.wifi_scanning = true;
                let _ = self.worker.cmd_tx.send(WorkerCommand::ScanWifi);
            }
            PopoverKind::Bluetooth => {
                self.state.bt_scanning = true;
                let _ = self.worker.cmd_tx.send(WorkerCommand::ScanBluetooth);
            }
            PopoverKind::AudioOutput => {
                let _ = self.worker.cmd_tx.send(WorkerCommand::ListAudioDevices);
            }
            PopoverKind::ControlPanel => {
                self.state.power_armed = None;
                self.state.cp_hovered = None;
                self.state.cp_pressed = None;
                self.state.desktop_zen = self.desktop_cfg.zen_mode;
                if self.state.wifi_networks.is_empty() {
                    let _ = self.worker.cmd_tx.send(WorkerCommand::ScanWifi);
                }
            }
            _ => {}
        }

        let (pw_dip, ph_dip) = popover_size(&kind);
        self.state.active_popover = Some(kind);
        self.state.calendar_input_active = false;
        self.popover_slider_drag = None;
        self.state.animations.dock_slide.set_target(0.0);
        self.state.animations.popover_in.snap(0.78);
        self.state.animations.popover_in.set_target(1.0);
        self.state.animations.wake();
        self.ensure_anim_timer(true);

        let scale = self.monitor.scale_factor();
        let pw = (pw_dip * scale) as i32;
        let ph = (ph_dip * scale) as i32;
        self.popover_surface = None;

        let mut dock_rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.dock_hwnd, &mut dock_rc);
        }
        let mut px = dock_rc.left + (anchor_x_dip * scale) as i32 - pw / 2;
        px = px.clamp(self.monitor.rect.left + 12, self.monitor.rect.right - pw - 12);
        let py = match self.state.config.edge {
            DockEdge::Bottom => dock_rc.top - ph + (8.0 * scale) as i32,
            DockEdge::Top => dock_rc.bottom + (8.0 * scale) as i32,
        };

        self.popover_surface = DCompSurface::new(
            &self.gpu,
            self.popover_hwnd,
            pw as u32,
            ph as u32,
            self.monitor.dpi as f32,
        )
        .ok();
        unsafe {
            let _ = SetWindowPos(self.popover_hwnd, HWND_TOPMOST, px, py, pw, ph, SWP_SHOWWINDOW);
            let _ = ShowWindow(self.popover_hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.popover_hwnd);
        }
        self.render_popover_window();
    }

    fn close_popover(&mut self) {
        self.state.active_popover = None;
        self.state.calendar_input_active = false;
        self.state.power_armed = None;
        self.state.cp_hovered = None;
        self.state.cp_pressed = None;
        self.popover_slider_drag = None;
        unsafe {
            let _ = ShowWindow(self.popover_hwnd, SW_HIDE);
        }
        self.popover_surface = None;
    }

    fn render_popover_window(&self) {
        if let (Some(surf), Some(kind)) = (&self.popover_surface, &self.state.active_popover) {
            render_popover(&self.gpu, surf, &self.state, kind);
        }
    }

    fn add_calendar_event(&mut self) {
        let text = self.state.calendar_input.trim().to_string();
        if text.is_empty() {
            return;
        }
        let now = Local::now();
        let (time, title) = parse_event_input(&text, &now.format("%H:%M").to_string());
        let color = (self.state.config.events.len() % 5) as u8;
        self.state.config.events.push(CalendarEvent {
            date: now.format("%Y-%m-%d").to_string(),
            time,
            title,
            color,
        });
        self.state.calendar_input.clear();
        let _ = self.state.config.save_atomic();
    }

    fn handle_menu_command(&mut self, cmd: u32) {
        match cmd {
            CMD_WIDGETS => self.open_customizer(),
            CMD_TOGGLE_EDGE => {
                self.state.config.edge = match self.state.config.edge {
                    DockEdge::Bottom => DockEdge::Top,
                    DockEdge::Top => DockEdge::Bottom,
                };
                let _ = self.state.config.save_atomic();
                self.relayout_and_render();
            }
            CMD_THEME_LIQUID => self.apply_theme(DockTheme::LiquidGlass),
            CMD_THEME_IOS => self.apply_theme(DockTheme::IosGlass),
            CMD_THEME_BLACK => self.apply_theme(DockTheme::Black),
            CMD_THEME_WHITE => self.apply_theme(DockTheme::White),
            CMD_THEME_MIDNIGHT => self.apply_theme(DockTheme::Midnight),
            CMD_SIZE_SMALL => self.apply_size(DockSize::Small),
            CMD_SIZE_MEDIUM => self.apply_size(DockSize::Medium),
            CMD_SIZE_LARGE => self.apply_size(DockSize::Large),
            CMD_TOGGLE_HIDE => {
                self.state.user_hidden = !self.state.user_hidden;
                self.sync_dock_visibility();
            }
            CMD_TOGGLE_AUTOHIDE => {
                self.state.config.auto_hide = !self.state.config.auto_hide;
                let _ = self.state.config.save_atomic();
                self.taskbar_guard.enforce_hidden();
        self.evaluate_auto_hide();
            }
            CMD_TOGGLE_ISLAND => {
                self.state.config.island_enabled = !self.state.config.island_enabled;
                let _ = self.state.config.save_atomic();
                if !self.state.config.island_enabled {
                    self.island_surface = None;
                }
                self.render_island_window();
            }
            CMD_TOGGLE_ZEN => {
                self.desktop_cfg.zen_mode = !self.desktop_cfg.zen_mode;
                let _ = self.desktop_cfg.save_atomic();
                self.render_desktop_window();
                if self.state.customizer_open {
                    self.render_customizer_window();
                }
            }
            CMD_TOGGLE_STARTUP => {
                self.state.config.launch_at_startup = !self.state.config.launch_at_startup;
                let _ = set_launch_at_startup(self.state.config.launch_at_startup);
                let _ = self.state.config.save_atomic();
                if self.state.customizer_open {
                    self.render_customizer_window();
                }
            }
            CMD_TOGGLE_PET => {
                self.state.config.pet.enabled = !self.state.config.pet.enabled;
                let _ = self.state.config.save_atomic();
                if self.update_pet_frame() {
                    self.ensure_anim_timer(true);
                }
                if self.state.customizer_open {
                    self.render_customizer_window();
                }
            }
            CMD_PET_SLEEP => {
                self.state.config.pet.sleep = !self.state.config.pet.sleep;
                let _ = self.state.config.save_atomic();
                if self.update_pet_frame() {
                    self.ensure_anim_timer(true);
                }
                if self.state.customizer_open {
                    self.render_customizer_window();
                }
            }
            CMD_RESTORE_TASKBAR => {
                self.state.config.taskbar_mode = TaskbarMode::KeepNative;
                self.taskbar_guard.apply_mode(TaskbarMode::KeepNative);
                let _ = self.state.config.save_atomic();
                self.relayout_and_render();
            }
            CMD_QUIT => unsafe {
                PostQuitMessage(0);
            },
            _ => {}
        }
    }

    fn apply_theme(&mut self, theme: DockTheme) {
        self.state.config.theme = theme;
        let _ = self.state.config.save_atomic();
        self.relayout_and_render();
    }

    fn apply_size(&mut self, size: DockSize) {
        self.state.config.size = size;
        let _ = self.state.config.save_atomic();
        self.relayout_and_render();
    }

    fn show_app_preview(&mut self, app_idx: usize) {
        if self.state.active_popover.is_some() || self.state.customizer_open {
            self.hide_app_preview();
            return;
        }
        let Some(app) = self.state.apps.get(app_idx).cloned() else {
            self.hide_app_preview();
            return;
        };
        if !app.is_running || app.hwnd == 0 {
            self.hide_app_preview();
            return;
        }
        if self.preview_app_idx == Some(app_idx) && self.preview_thumb.is_some() {
            return;
        }

        let scale = self.monitor.scale_factor();
        let w = (PREVIEW_W * scale).ceil() as i32;
        let h = (PREVIEW_H * scale).ceil() as i32;

        let anchor_dip = self
            .state
            .layout
            .app_icons
            .iter()
            .find(|s| s.app_index == app_idx)
            .map(|s| s.bounds.x + s.bounds.w * 0.5)
            .unwrap_or(self.state.layout.total_width * 0.5);

        let mut dock_rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.dock_hwnd, &mut dock_rc);
        }
        let anchor_px = dock_rc.left + (anchor_dip * scale) as i32;
        let x = (anchor_px - w / 2).clamp(
            self.monitor.rect.left + 8,
            (self.monitor.rect.right - w - 8).max(self.monitor.rect.left + 8),
        );
        let y = match self.state.config.edge {
            DockEdge::Bottom => dock_rc.top - h + (10.0 * scale) as i32,
            DockEdge::Top => dock_rc.bottom + (4.0 * scale) as i32,
        };

        self.preview_app_idx = Some(app_idx);
        self.preview_close_hovered = false;
        self.preview_thumb = None;
        if self.preview_surface.is_none() {
            self.preview_surface = DCompSurface::new(
                &self.gpu,
                self.preview_hwnd,
                w as u32,
                h as u32,
                self.monitor.dpi as f32,
            )
            .ok();
        }
        unsafe {
            let _ = SetWindowPos(
                self.preview_hwnd,
                HWND_TOPMOST,
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
        if let Some(surf) = &self.preview_surface {
            render_preview(&self.gpu, surf, &self.state, &app, false);
        }

        // Only register live DWM thumbnail for single-window apps; multi-window apps show the clickable window list
        if app.windows.len() <= 1 {
            let target = HWND(app.hwnd as *mut core::ffi::c_void);
            if let Some(thumb) = DwmThumbnail::register(self.preview_hwnd, target) {
                let vp_x = PREVIEW_VP_X * scale;
                let vp_y = PREVIEW_VP_Y * scale;
                let vp_w = PREVIEW_VP_W * scale;
                let vp_h = PREVIEW_VP_H * scale;
                let (tw, th) = thumb
                    .source_size()
                    .map(|(sw, sh)| {
                        let ar = (sw as f32 / sh.max(1) as f32).clamp(0.4, 3.0);
                        if vp_w / vp_h > ar {
                            (vp_h * ar, vp_h)
                        } else {
                            (vp_w, vp_w / ar)
                        }
                    })
                    .unwrap_or((vp_w, vp_h));
                let dx = vp_x + (vp_w - tw) * 0.5;
                let dy = vp_y + (vp_h - th) * 0.5;
                thumb.update(
                    RECT {
                        left: dx.round() as i32,
                        top: dy.round() as i32,
                        right: (dx + tw).round() as i32,
                        bottom: (dy + th).round() as i32,
                    },
                    255,
                    false,
                );
                self.preview_thumb = Some(thumb);
            }
        }
    }

    fn hide_app_preview(&mut self) {
        if self.preview_app_idx.is_none() && self.preview_thumb.is_none() {
            return;
        }
        self.preview_thumb = None;
        self.preview_surface = None;
        self.preview_app_idx = None;
        self.preview_hovered = false;
        self.preview_close_hovered = false;
        unsafe {
            let _ = ShowWindow(self.preview_hwnd, SW_HIDE);
        }
    }

    fn ensure_transition_overlay(&mut self) {
        let w = self.monitor.width() as u32;
        let h = self.monitor.height() as u32;
        if self.transition_surface.is_none() {
            if let Ok(surf) =
                DCompSurface::new(&self.gpu, self.transition_hwnd, w, h, self.monitor.dpi as f32)
            {
                unsafe {
                    surf.d2d_ctx.BeginDraw();
                    surf.d2d_ctx.Clear(Some(&D2D1_COLOR_F {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }));
                    let _ = surf.d2d_ctx.EndDraw(None, None);
                }
                surf.present(&self.gpu);
                self.transition_surface = Some(surf);
            }
        }
        unsafe {
            let _ = SetWindowPos(
                self.transition_hwnd,
                HWND_TOPMOST,
                self.monitor.rect.left,
                self.monitor.rect.top,
                self.monitor.width(),
                self.monitor.height(),
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }

    fn finish_transition_overlay(&mut self) {
        if let Some(tr) = self.active_transition.take() {
            tr.finish();
        }
        unsafe {
            let _ = ShowWindow(self.transition_hwnd, SW_HIDE);
        }
        self.transition_surface = None;
    }

    fn trigger_app_click(&mut self, app_idx: usize) {
        self.hide_app_preview();
        let Some(app) = self.state.apps.get(app_idx).cloned() else {
            return;
        };

        let scale = self.monitor.scale_factor();
        let mut dock_rc = RECT::default();
        unsafe {
            let _ = GetWindowRect(self.dock_hwnd, &mut dock_rc);
        }
        let icon_rect = self
            .state
            .layout
            .app_icons
            .iter()
            .find(|s| s.app_index == app_idx)
            .map(|s| RECT {
                left: dock_rc.left + (s.bounds.x * scale) as i32,
                top: dock_rc.top + (s.bounds.y * scale) as i32,
                right: dock_rc.left + ((s.bounds.x + s.bounds.w) * scale) as i32,
                bottom: dock_rc.top + ((s.bounds.y + s.bounds.h) * scale) as i32,
            })
            .unwrap_or(RECT {
                left: dock_rc.left + 120,
                top: dock_rc.top,
                right: dock_rc.left + 164,
                bottom: dock_rc.top + 44,
            });

        if app.is_running && app.hwnd != 0 {
            let target = HWND(app.hwnd as *mut core::ffi::c_void);
            let is_minimizing = app.is_active && unsafe { !IsIconic(target).as_bool() };
            self.finish_transition_overlay();
            self.ensure_transition_overlay();

            let tr = if is_minimizing {
                self.state.animations.trigger_app_close(app_idx + 1);
                WindowTransition::start_minimize(
                    self.transition_hwnd,
                    target,
                    icon_rect,
                    self.monitor.rect,
                )
            } else {
                self.state.animations.trigger_app_open(app_idx + 1);
                WindowTransition::start_open(
                    self.transition_hwnd,
                    target,
                    icon_rect,
                    self.monitor.rect,
                )
            };

            if let Some(tr) = tr {
                self.active_transition = Some(tr);
                self.ensure_anim_timer(true);
            } else {
                // Fallback if DWM thumbnail unavailable
                self.finish_transition_overlay();
                let _ = activate_or_launch_app(&app);
                self.ensure_anim_timer(true);
            }
        } else {
            let _ = activate_or_launch_app(&app);
            self.state.animations.trigger_app_open(app_idx + 1);
            self.ensure_anim_timer(true);
        }
    }
}

unsafe extern "system" fn dock_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = false;
    let mut custom_res: Option<LRESULT> = None;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };

        if msg == rt.wm_taskbar_created && rt.wm_taskbar_created != 0 {
            rt._tray.add();
            rt.taskbar_guard.reapply_after_explorer_restart();
            handled = true;
            return;
        }

        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        match msg {
            m if m == WM_APP_WORKER_UPDATE => {
                rt.drain_worker_updates();
                handled = true;
            }
            WM_TIMER => {
                if wparam.0 == TIMER_IDLE_POLL {
                    rt.on_idle_maintenance();
                    if let Some((pending_idx, since)) = rt.preview_hover_pending {
                        if since.elapsed() >= Duration::from_millis(350) {
                            rt.preview_hover_pending = None;
                            rt.show_app_preview(pending_idx);
                            rt.sync_idle_timer_rate();
                        }
                    }
                    // Only step Pani during idle poll when auto-walk / hydration is enabled
                    // (otherwise Pani stays at 0% CPU until hovered, dragged, clicked, or music plays)
                    if rt.state.config.pet.enabled
                        && !rt.anim_timer_active
                        && (rt.state.config.pet.auto_walk
                            || rt.hydration_active
                            || rt.state.media.playing)
                    {
                        if rt.update_pet_frame() {
                            rt.ensure_anim_timer(true);
                        }
                    }
                } else if wparam.0 == TIMER_ANIM_TICK {
                    let conn_anim = matches!(
                        rt.state.active_popover,
                        Some(PopoverKind::Wifi | PopoverKind::Bluetooth)
                    ) && (rt.state.wifi_scanning
                        || rt.state.bt_scanning
                        || rt.state.wifi_busy_ssid.is_some()
                        || rt.state.bt_busy_addr.is_some());
                    let eq_on = conn_anim
                        || (rt.state.media.playing
                            && rt.state.config.island_enabled
                            && !rt.state.hidden_by_fullscreen);
                    let act = rt.state.animations.tick(eq_on);
                    if act.dock && rt.state.is_dock_visible() {
                        rt.render_dock_fast();
                    }
                    if act.island {
                        rt.render_island_window();
                    }
                    if (act.popover || conn_anim) && rt.state.active_popover.is_some() {
                        rt.render_popover_window();
                    }
                    let pet_active = if rt.state.config.pet.enabled {
                        rt.update_pet_frame()
                    } else {
                        false
                    };
                    let mut tr_active = false;
                    let mut tr_done = false;
                    if let Some(tr) = rt.active_transition.as_mut() {
                        if tr.step() {
                            tr_active = true;
                        } else {
                            tr_done = true;
                        }
                    }
                    if tr_done {
                        rt.finish_transition_overlay();
                    }
                    if !act.dock && !act.island && !act.popover && !tr_active && !pet_active {
                        // Zero-CPU idle: stop animation timer completely!
                        rt.ensure_anim_timer(false);
                        if rt.dock_click_through && rt.state.animations.dock_slide.value >= 0.98 {
                            let _ = ShowWindow(rt.dock_hwnd, SW_HIDE);
                        }
                    } else {
                        // 30 FPS (33ms) during interactive springs/drag/hover;
                        // 20 FPS (50ms) in relaxed mode (music visualizer / ambient Pani)
                        let interactive = act.dock
                            || act.popover
                            || tr_active
                            || rt.pet_dragging
                            || rt.pet_hover_head
                            || rt.pet_hover_body;
                        rt.set_anim_timer_relaxed(!interactive);
                    }
                }
                handled = true;
            }
            WM_NCHITTEST => {
                if rt.dock_click_through {
                    custom_res = Some(LRESULT(HTTRANSPARENT as isize));
                    handled = true;
                }
            }
            WM_MOUSEMOVE => {
                if !rt.mouse_tracked {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    rt.mouse_tracked = true;
                }
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;

                // Live slider drag support (dock never hides while dragging)
                if let Some(widget_idx) = rt.state.slider_drag {
                    if let Some(slot) = rt.state.layout.slots.get(widget_idx) {
                        let pad = 12.0;
                        let ratio = ((px - (slot.bounds.x + pad)) / (slot.bounds.w - pad * 2.0))
                            .clamp(0.0, 1.0);
                        if slot.widget_id == "media.volume_slider" {
                            rt.state.media.volume_percent = (ratio * 100.0) as u8;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SetVolume(ratio));
                        } else if slot.widget_id == "sys.brightness" {
                            let pct = (ratio * 100.0) as u8;
                            rt.state.system.brightness_percent = pct;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SetBrightness(pct));
                        }
                        rt.render_dock_fast();
                    }
                    handled = true;
                    return;
                }

                // Mac-style smooth icon magnification with consistent 64fps timer pacing
                let centers = rt.state.layout.base_centers.clone();
                if rt.state.layout.is_over_app_bar(px, py) {
                    rt.state.animations.set_magnification_cursor(Some(px), &centers);
                    rt.ensure_anim_timer(true);
                } else {
                    rt.state.animations.set_magnification_cursor(None, &centers);
                    rt.ensure_anim_timer(true);
                }

                if let Some(drag) = &mut rt.state.drag {
                    drag.current_x = px;
                    drag.current_y = py;
                    rt.render_dock_fast();
                } else {
                    let hit = rt
                        .state
                        .layout
                        .hit_test(px, py, rt.state.edit_mode || rt.state.customizer_open);
                    if hit != rt.state.hover_target {
                        let hov_idx = match &hit {
                            HitTarget::Widget(i)
                            | HitTarget::SliderTrack { widget_index: i, .. }
                            | HitTarget::QuickToggleWifi(i)
                            | HitTarget::QuickToggleBluetooth(i)
                            | HitTarget::QuickToggleWifiChevron(i)
                            | HitTarget::QuickToggleBluetoothChevron(i) => Some(*i),
                            _ => None,
                        };
                        rt.state.animations.set_hover(hov_idx);
                        if let HitTarget::AppIcon(app_idx) = hit {
                            if rt.preview_app_idx.is_some() {
                                rt.show_app_preview(app_idx);
                            } else {
                                rt.preview_hover_pending = Some((app_idx, Instant::now()));
                            }
                        } else {
                            rt.preview_hover_pending = None;
                            if !rt.preview_hovered {
                                rt.hide_app_preview();
                            }
                        }
                        rt.sync_idle_timer_rate();
                        rt.state.hover_target = hit;
                        rt.ensure_anim_timer(true);
                    }
                }
                handled = true;
            }
            WM_MOUSELEAVE => {
                rt.mouse_tracked = false;
                rt.state.hover_target = HitTarget::None;
                rt.state.animations.set_hover(None);
                let centers = rt.state.layout.base_centers.clone();
                rt.state.animations.set_magnification_cursor(None, &centers);
                rt.ensure_anim_timer(true);
                // Keep preview open if cursor moved straight up into the preview card
                let mut pt = POINT::default();
                let mut prc = RECT::default();
                let in_preview = GetCursorPos(&mut pt).is_ok()
                    && GetWindowRect(rt.preview_hwnd, &mut prc).is_ok()
                    && pt.x >= prc.left
                    && pt.x <= prc.right
                    && pt.y >= prc.top
                    && pt.y <= prc.bottom;
                if !in_preview && !rt.preview_hovered {
                    rt.hide_app_preview();
                }
                handled = true;
            }
            WM_LBUTTONDOWN => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                let hit = rt
                    .state
                    .layout
                    .hit_test(px, py, rt.state.edit_mode || rt.state.customizer_open);
                match hit {
                    HitTarget::TrayOverflow => {
                        rt.state.tray_apps = collect_tray_apps(rt.dock_hwnd);
                        let anchor = rt
                            .state
                            .layout
                            .tray_overflow_btn
                            .map(|r| r.x + r.w * 0.5)
                            .unwrap_or(px);
                        rt.open_popover(PopoverKind::TrayOverflow, anchor);
                    }
                    HitTarget::ControlPanelButton => {
                        let anchor = rt
                            .state
                            .layout
                            .control_panel_btn
                            .map(|r| r.x + r.w * 0.5)
                            .unwrap_or(px);
                        rt.open_popover(PopoverKind::ControlPanel, anchor);
                    }
                    HitTarget::CustomizeButton => {
                        if rt.state.customizer_open {
                            rt.close_customizer();
                        } else {
                            rt.open_customizer();
                        }
                    }
                    HitTarget::WidgetRemoveBadge(idx) => {
                        if idx < rt.state.config.dock_widgets.len() && rt.state.config.dock_widgets.len() > 1 {
                            rt.state.config.dock_widgets.remove(idx);
                            let _ = rt.state.config.save_atomic();
                            rt.relayout_and_render();
                            rt.render_customizer_window();
                        }
                    }
                    HitTarget::StartButton => {
                        let anchor = rt
                            .state
                            .layout
                            .start_button
                            .map(|r| r.x + r.w * 0.5)
                            .unwrap_or(120.0);
                        rt.open_popover(PopoverKind::Start, anchor);
                    }
                    HitTarget::AppIcon(app_idx) => {
                        rt.trigger_app_click(app_idx);
                    }
                    HitTarget::MediaPrev => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipPrev);
                    }
                    HitTarget::MediaPlayPause => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::TogglePlayPause);
                    }
                    HitTarget::MediaNext => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipNext);
                    }
                    HitTarget::SliderTrack {
                        widget_index,
                        ratio_x_thousand,
                    } => {
                        rt.state.slider_drag = Some(widget_index);
                        SetCapture(hwnd);
                        let ratio = (ratio_x_thousand as f32 / 1000.0).clamp(0.0, 1.0);
                        if let Some(slot) = rt.state.layout.slots.get(widget_index) {
                            if slot.widget_id == "media.volume_slider" {
                                rt.state.media.volume_percent = (ratio * 100.0) as u8;
                                let _ = rt.worker.cmd_tx.send(WorkerCommand::SetVolume(ratio));
                            } else if slot.widget_id == "sys.brightness" {
                                let pct = (ratio * 100.0) as u8;
                                rt.state.system.brightness_percent = pct;
                                let _ = rt.worker.cmd_tx.send(WorkerCommand::SetBrightness(pct));
                            }
                            rt.render_dock_fast();
                        }
                    }
                    HitTarget::QuickToggleWifi(idx) | HitTarget::QuickToggleWifiChevron(idx) => {
                        let anchor = rt
                            .state
                            .layout
                            .slots
                            .get(idx)
                            .map(|s| s.bounds.x + s.bounds.w * 0.25)
                            .unwrap_or(px);
                        rt.open_popover(PopoverKind::Wifi, anchor);
                    }
                    HitTarget::QuickToggleBluetooth(idx)
                    | HitTarget::QuickToggleBluetoothChevron(idx) => {
                        let anchor = rt
                            .state
                            .layout
                            .slots
                            .get(idx)
                            .map(|s| s.bounds.x + s.bounds.w * 0.75)
                            .unwrap_or(px);
                        rt.open_popover(PopoverKind::Bluetooth, anchor);
                    }
                    HitTarget::Widget(idx) => {
                        if rt.state.edit_mode || rt.state.customizer_open {
                            rt.state.drag = Some(DragState {
                                payload: DragPayload::DockWidget(idx),
                                start_x: px,
                                start_y: py,
                                current_x: px,
                                current_y: py,
                            });
                            SetCapture(hwnd);
                        } else if let Some(slot) = rt.state.layout.slots.get(idx).cloned() {
                            let anchor = slot.bounds.x + slot.bounds.w * 0.5;
                            match slot.widget_id.as_str() {
                                "wth.card" => rt.open_popover(PopoverKind::Weather, anchor),
                                "clock.calendar" => {
                                    let now = Local::now();
                                    rt.open_popover(
                                        PopoverKind::Calendar {
                                            year: now.year(),
                                            month: now.month(),
                                        },
                                        anchor,
                                    );
                                }
                                "media.volume_slider" => {
                                    // Clicking speaker/label opens Audio Output Switcher popover!
                                    rt.open_popover(PopoverKind::AudioOutput, anchor);
                                }
                                "sys.cpu_ram" | "sys.cpu_chart" | "sys.ram_chart"
                                | "sys.net_chart" | "sys.disk_space" | "sys.battery" => {
                                    rt.open_popover(PopoverKind::SystemMonitor, anchor);
                                }
                                "prod.screen_time" => {
                                    rt.open_popover(PopoverKind::ScreenTime, anchor);
                                }
                                "media.player" => rt.open_popover(PopoverKind::Media, anchor),
                                "prod.pomodoro" => {
                                    rt.engine.timers.toggle_pomodoro();
                                    rt.render_dock_fast();
                                }
                                "prod.stopwatch" => {
                                    rt.engine.timers.toggle_stopwatch();
                                    rt.render_dock_fast();
                                }
                                "prod.todos" => {
                                    if let Some(t) =
                                        rt.state.config.todos.iter_mut().find(|t| !t.done)
                                    {
                                        t.done = true;
                                    } else {
                                        for t in &mut rt.state.config.todos {
                                            t.done = false;
                                        }
                                    }
                                    let _ = rt.state.config.save_atomic();
                                    rt.render_dock_fast();
                                }
                                _ => {}
                            }
                        }
                    }
                    HitTarget::DockBackground => {
                        if !rt.state.config.locked {
                            rt.state.drag = Some(DragState {
                                payload: DragPayload::RepositionDock,
                                start_x: px,
                                start_y: py,
                                current_x: px,
                                current_y: py,
                            });
                            SetCapture(hwnd);
                        }
                    }
                    HitTarget::None => {}
                }
                handled = true;
            }
            WM_LBUTTONUP => {
                if rt.state.slider_drag.take().is_some() {
                    let _ = ReleaseCapture();
                }
                if let Some(drag) = rt.state.drag.take() {
                    let _ = ReleaseCapture();
                    match drag.payload {
                        DragPayload::DockWidget(from_idx) => {
                            let to_idx = rt.state.layout.drop_index_for_x(drag.current_x);
                            if from_idx < rt.state.config.dock_widgets.len() && to_idx != from_idx {
                                let item = rt.state.config.dock_widgets.remove(from_idx);
                                let target = to_idx.min(rt.state.config.dock_widgets.len());
                                rt.state.config.dock_widgets.insert(target, item);
                                let _ = rt.state.config.save_atomic();
                            }
                            rt.relayout_and_render();
                            rt.render_customizer_window();
                        }
                        DragPayload::RepositionDock => {
                            let mut pt = POINT::default();
                            if GetCursorPos(&mut pt).is_ok() {
                                let mid_y = (rt.monitor.rect.top + rt.monitor.rect.bottom) / 2;
                                let new_edge = if pt.y < mid_y {
                                    DockEdge::Top
                                } else {
                                    DockEdge::Bottom
                                };
                                if new_edge != rt.state.config.edge {
                                    rt.state.config.edge = new_edge;
                                    let _ = rt.state.config.save_atomic();
                                    rt.relayout_and_render();
                                }
                            }
                        }
                        DragPayload::PickerWidget(_) => {}
                    }
                }
                handled = true;
            }
            WM_RBUTTONUP => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                let hit = rt
                    .state
                    .layout
                    .hit_test(px, py, rt.state.edit_mode || rt.state.customizer_open);
                if let HitTarget::AppIcon(app_idx) = hit {
                    if let Some(app) = rt.state.apps.get(app_idx).cloned() {
                        let cmd = TrayIcon::show_app_context_menu(hwnd, app.is_pinned, app.is_running);
                        match cmd {
                            APP_CMD_OPEN => {
                                let opening = activate_or_launch_app(&app);
                                if opening {
                                    rt.state.animations.trigger_app_open(app_idx + 1);
                                } else {
                                    rt.state.animations.trigger_app_close(app_idx + 1);
                                }
                                rt.ensure_anim_timer(true);
                            }
                            APP_CMD_PIN_TOGGLE => {
                                let key = app.name.to_lowercase();
                                if app.is_pinned {
                                    rt.state
                                        .config
                                        .pinned_apps
                                        .retain(|p| !p.name.eq_ignore_ascii_case(&app.name));
                                    if !rt
                                        .state
                                        .config
                                        .unpinned_apps
                                        .iter()
                                        .any(|u| u.eq_ignore_ascii_case(&key))
                                    {
                                        rt.state.config.unpinned_apps.push(key);
                                    }
                                    rt.state.animations.trigger_app_close(app_idx + 1);
                                } else {
                                    rt.state
                                        .config
                                        .unpinned_apps
                                        .retain(|u| !u.eq_ignore_ascii_case(&key));
                                    if !rt
                                        .state
                                        .config
                                        .pinned_apps
                                        .iter()
                                        .any(|p| p.name.eq_ignore_ascii_case(&app.name))
                                    {
                                        rt.state.config.pinned_apps.push(PinnedApp {
                                            name: app.name.clone(),
                                            exe_path: app.exe_path.clone(),
                                        });
                                    }
                                    rt.state.animations.trigger_app_open(app_idx + 1);
                                }
                                let _ = rt.state.config.save_atomic();
                                let _ = rt.worker.cmd_tx.send(WorkerCommand::UpdatePinned {
                                    pinned: rt.state.config.pinned_apps.clone(),
                                    unpinned: rt.state.config.unpinned_apps.clone(),
                                });
                                rt.ensure_anim_timer(true);
                            }
                            APP_CMD_CLOSE => {
                                rt.state.animations.trigger_app_close(app_idx + 1);
                                rt.ensure_anim_timer(true);
                                close_app_window(&app);
                            }
                            _ => {}
                        }
                    }
                } else {
                    let cmd = TrayIcon::show_context_menu(hwnd);
                    if cmd != 0 {
                        rt.handle_menu_command(cmd);
                    }
                }
                handled = true;
            }
            WM_TRAY_CALLBACK => {
                let ev = (lparam.0 & 0xFFFF) as u32;
                if ev == WM_RBUTTONUP || ev == WM_LBUTTONUP {
                    let cmd = TrayIcon::show_context_menu(hwnd);
                    if cmd != 0 {
                        rt.handle_menu_command(cmd);
                    }
                }
                handled = true;
            }
            WM_HOTKEY => {
                let id = wparam.0 as i32;
                if id == HOTKEY_ID_TOGGLE_DOCK {
                    rt.state.user_hidden = !rt.state.user_hidden;
                    rt.sync_dock_visibility();
                } else if id == HOTKEY_ID_OPEN_PICKER {
                    if rt.state.customizer_open {
                        rt.close_customizer();
                    } else {
                        rt.open_customizer();
                    }
                } else if id == HOTKEY_ID_CLIPBOARD {
                    if matches!(rt.state.active_popover, Some(PopoverKind::Clipboard)) {
                        rt.close_popover();
                    } else {
                        let anchor = rt.state.layout.window_w * 0.5;
                        rt.open_popover(PopoverKind::Clipboard, anchor);
                    }
                }
                handled = true;
            }
            WM_CLIPBOARDUPDATE_MSG => {
                if let Some(entry) = read_clipboard_entry() {
                    rt.state.clipboard_history.retain(|x| x != &entry);
                    rt.state.clipboard_history.insert(0, entry);
                    rt.state.clipboard_history.truncate(20);
                    if matches!(rt.state.active_popover, Some(PopoverKind::Clipboard)) {
                        rt.render_popover_window();
                    }
                }
                handled = true;
            }
            WM_DISPLAYCHANGE | WM_DPICHANGED => {
                rt.relayout_and_render();
                rt.render_island_window();
                handled = true;
            }
            WM_QUERYENDSESSION => {
                restore_taskbar_global();
                custom_res = Some(LRESULT(1));
                handled = true;
            }
            WM_ENDSESSION => {
                restore_taskbar_global();
                handled = true;
            }
            _ => {}
        }
    });

    if let Some(r) = custom_res {
        r
    } else if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn island_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = false;
    let mut custom_res: Option<LRESULT> = None;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };
        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        match msg {
            WM_MOUSEMOVE => {
                if !rt.island_mouse_tracked {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    rt.island_mouse_tracked = true;
                }
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                let hit = island_hit_test(&rt.state, px, py);
                let target = if hit != IslandHit::None { 1.0 } else { 0.0 };
                if (rt.state.animations.island_expand.target - target).abs() > 0.01 {
                    rt.state.animations.island_expand.set_target(target);
                    rt.state.animations.wake();
                    rt.ensure_anim_timer(true);
                }
                handled = true;
            }
            WM_MOUSELEAVE => {
                rt.island_mouse_tracked = false;
                rt.state.animations.island_expand.set_target(0.0);
                rt.state.animations.wake();
                rt.ensure_anim_timer(true);
                handled = true;
            }
            WM_LBUTTONUP => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                match island_hit_test(&rt.state, px, py) {
                    IslandHit::MediaPrev => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipPrev);
                    }
                    IslandHit::MediaPlayPause => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::TogglePlayPause);
                    }
                    IslandHit::MediaNext => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipNext);
                    }
                    IslandHit::OpenClipboard => {
                        let anchor = rt.state.layout.window_w * 0.5;
                        rt.open_popover(PopoverKind::Clipboard, anchor);
                    }
                    IslandHit::ShelfFile(i) => {
                        if let Some(p) = rt.state.file_shelf.get(i).cloned() {
                            let _ = copy_files_to_clipboard(&[p.clone()]);
                            reveal_in_explorer(&p);
                        }
                    }
                    IslandHit::TrashShelf => {
                        if !rt.state.file_shelf.is_empty() {
                            let paths = std::mem::take(&mut rt.state.file_shelf);
                            let _ = move_to_recycle_bin(&paths);
                            rt.render_island_window();
                        }
                    }
                    IslandHit::ClearShelf => {
                        rt.state.file_shelf.clear();
                        rt.render_island_window();
                    }
                    IslandHit::Body => {
                        let next = if rt.state.animations.island_expand.target > 0.5 {
                            0.0
                        } else {
                            1.0
                        };
                        rt.state.animations.island_expand.set_target(next);
                        rt.state.animations.wake();
                        rt.ensure_anim_timer(true);
                    }
                    IslandHit::None => {}
                }
                handled = true;
            }
            WM_DROPFILES => {
                let hdrop = HDROP(wparam.0 as *mut core::ffi::c_void);
                let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
                for i in 0..count.min(6) {
                    let mut buf = [0u16; 512];
                    let len = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if len > 0 {
                        let path = String::from_utf16_lossy(&buf[..len as usize]);
                        if !rt.state.file_shelf.contains(&path) {
                            rt.state.file_shelf.push(path);
                        }
                    }
                }
                DragFinish(hdrop);
                rt.state.animations.island_expand.set_target(1.0);
                rt.state.animations.wake();
                rt.ensure_anim_timer(true);
                rt.render_island_window();
                handled = true;
            }
            _ => {}
        }
    });
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn customizer_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = false;
    let mut custom_res: Option<LRESULT> = None;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };
        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        match msg {
            WM_LBUTTONUP => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                match customizer_hit_test(&rt.state, rt.customizer_tab, rt.city_page, px, py) {
                    CustomizerHit::Close => rt.close_customizer(),
                    CustomizerHit::SelectTab(t) => {
                        rt.customizer_tab = t;
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleDesktopWidget(kind) => {
                        if let Some(w) = rt.desktop_cfg.widgets.iter_mut().find(|w| w.kind == kind) {
                            w.enabled = !w.enabled;
                            let _ = rt.desktop_cfg.save_atomic();
                            rt.render_desktop_window();
                            rt.render_customizer_window();
                        }
                    }
                    CustomizerHit::ToggleDesktopSnap => {
                        rt.desktop_cfg.snap_to_grid = !rt.desktop_cfg.snap_to_grid;
                        let _ = rt.desktop_cfg.save_atomic();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleDesktopZen => {
                        rt.desktop_cfg.zen_mode = !rt.desktop_cfg.zen_mode;
                        let _ = rt.desktop_cfg.save_atomic();
                        rt.render_desktop_window();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ResetDesktopLayout => {
                        let s = rt.monitor.scale_factor();
                        rt.desktop_cfg = DesktopWidgetsConfig::default_for_screen(
                            rt.monitor.width() as f32 / s,
                            rt.monitor.height() as f32 / s,
                        );
                        let _ = rt.desktop_cfg.save_atomic();
                        rt.render_desktop_window();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleWidget(wid) => {
                        if let Some(pos) = rt.state.config.dock_widgets.iter().position(|w| w.id == wid) {
                            if rt.state.config.dock_widgets.len() > 1 {
                                rt.state.config.dock_widgets.remove(pos);
                            }
                        } else {
                            rt.state.config.dock_widgets.push(WidgetPlacement::new(wid));
                        }
                        let _ = rt.state.config.save_atomic();
                        rt.relayout_and_render();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::MoveLeft(i) => {
                        if i > 0 && i < rt.state.config.dock_widgets.len() {
                            rt.state.config.dock_widgets.swap(i, i - 1);
                            let _ = rt.state.config.save_atomic();
                            rt.relayout_and_render();
                            rt.render_customizer_window();
                        }
                    }
                    CustomizerHit::MoveRight(i) => {
                        if i + 1 < rt.state.config.dock_widgets.len() {
                            rt.state.config.dock_widgets.swap(i, i + 1);
                            let _ = rt.state.config.save_atomic();
                            rt.relayout_and_render();
                            rt.render_customizer_window();
                        }
                    }
                    CustomizerHit::RemoveActive(i) => {
                        if i < rt.state.config.dock_widgets.len() && rt.state.config.dock_widgets.len() > 1 {
                            rt.state.config.dock_widgets.remove(i);
                            let _ = rt.state.config.save_atomic();
                            rt.relayout_and_render();
                            rt.render_customizer_window();
                        }
                    }
                    CustomizerHit::SetSize(sz) => {
                        rt.apply_size(sz);
                        rt.render_customizer_window();
                    }
                    CustomizerHit::SetOpacity(op) => {
                        rt.state.config.glass_opacity = op;
                        let _ = rt.state.config.save_atomic();
                        rt.relayout_and_render();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleAutoHide => {
                        rt.state.config.auto_hide = !rt.state.config.auto_hide;
                        let _ = rt.state.config.save_atomic();
                        rt.evaluate_auto_hide();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleIsland => {
                        rt.state.config.island_enabled = !rt.state.config.island_enabled;
                        let _ = rt.state.config.save_atomic();
                        if !rt.state.config.island_enabled {
                            rt.island_surface = None;
                        }
                        rt.render_island_window();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleStartup => {
                        rt.state.config.launch_at_startup = !rt.state.config.launch_at_startup;
                        let _ = set_launch_at_startup(rt.state.config.launch_at_startup);
                        let _ = rt.state.config.save_atomic();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::SetTaskbarMode(mode) => {
                        rt.state.config.taskbar_mode = mode;
                        rt.taskbar_guard.apply_mode(mode);
                        let _ = rt.state.config.save_atomic();
                        rt.relayout_and_render();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::SetCity(idx) => {
                        if let Some(&(city, lat, lon)) = CITIES.get(idx) {
                            rt.state.config.weather_city = city.to_string();
                            rt.state.config.weather_lat = lat;
                            rt.state.config.weather_lon = lon;
                            let _ = rt.state.config.save_atomic();
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::RefreshWeather { lat, lon });
                            rt.relayout_and_render();
                            rt.render_desktop_window();
                            rt.render_customizer_window();
                        }
                    }
                    CustomizerHit::CityPrevPage => {
                        let pages = city_page_count();
                        rt.city_page = if rt.city_page == 0 {
                            pages.saturating_sub(1)
                        } else {
                            rt.city_page - 1
                        };
                        rt.render_customizer_window();
                    }
                    CustomizerHit::CityNextPage => {
                        let pages = city_page_count();
                        rt.city_page = (rt.city_page + 1) % pages.max(1);
                        rt.render_customizer_window();
                    }
                    CustomizerHit::TogglePet => {
                        rt.state.config.pet.enabled = !rt.state.config.pet.enabled;
                        let _ = rt.state.config.save_atomic();
                        if rt.update_pet_frame() {
                            rt.ensure_anim_timer(true);
                        }
                        rt.render_customizer_window();
                    }
                    CustomizerHit::CyclePetHabitat => {
                        let next = match rt.state.config.pet.habitat {
                            PetHabitat::DockPerch => PetHabitat::IslandPerch,
                            PetHabitat::IslandPerch => PetHabitat::FreeRoam,
                            PetHabitat::FreeRoam => PetHabitat::DockPerch,
                        };
                        rt.state.config.pet.habitat = next;
                        rt.pet_anim.walking = false;
                        let _ = rt.state.config.save_atomic();
                        if rt.update_pet_frame() {
                            rt.ensure_anim_timer(true);
                        }
                        rt.render_customizer_window();
                    }
                    CustomizerHit::CyclePetSize => {
                        let next = match rt.state.config.pet.size {
                            PetSize::Mini => PetSize::Normal,
                            PetSize::Normal => PetSize::Large,
                            PetSize::Large => PetSize::Mini,
                        };
                        rt.state.config.pet.size = next;
                        let _ = rt.state.config.save_atomic();
                        if rt.update_pet_frame() {
                            rt.ensure_anim_timer(true);
                        }
                        rt.render_customizer_window();
                    }
                    CustomizerHit::TogglePetSleep => {
                        rt.state.config.pet.sleep = !rt.state.config.pet.sleep;
                        let _ = rt.state.config.save_atomic();
                        if rt.update_pet_frame() {
                            rt.ensure_anim_timer(true);
                        }
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ApplyPreset(preset) => {
                        preset.apply(&mut rt.state.config, &mut rt.desktop_cfg);
                        let _ = rt.state.config.save_atomic();
                        let _ = rt.desktop_cfg.save_atomic();
                        rt.evaluate_auto_hide();
                        rt.relayout_and_render();
                        rt.render_island_window();
                        rt.render_desktop_window();
                        if rt.update_pet_frame() {
                            rt.ensure_anim_timer(true);
                        }
                        rt.render_customizer_window();
                    }
                    CustomizerHit::ToggleAdaptiveTint => {
                        rt.state.config.adaptive_wallpaper_tint =
                            !rt.state.config.adaptive_wallpaper_tint;
                        if rt.state.config.adaptive_wallpaper_tint {
                            rt.state.wallpaper_accent = read_wallpaper_accent();
                        }
                        let _ = rt.state.config.save_atomic();
                        rt.relayout_and_render();
                        rt.render_island_window();
                        let _ = rt.update_pet_frame();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::CycleHydrationInterval => {
                        rt.state.config.pet.hydration_interval_mins =
                            match rt.state.config.pet.hydration_interval_mins {
                                0 => 45,
                                45 => 90,
                                90 => 120,
                                _ => 0,
                            };
                        rt.hydration_last_reset = Instant::now();
                        rt.hydration_active = false;
                        let _ = rt.state.config.save_atomic();
                        rt.render_customizer_window();
                    }
                    CustomizerHit::None => {}
                }
                handled = true;
            }
            WM_KEYDOWN => {
                if wparam.0 == 0x1B {
                    rt.close_customizer();
                }
                handled = true;
            }
            _ => {}
        }
    });
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn popover_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = false;
    let mut custom_res: Option<LRESULT> = None;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };
        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        match msg {
            WM_ACTIVATE => {
                // Click outside popover automatically closes it
                if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE {
                    rt.close_popover();
                }
                handled = true;
            }
            WM_LBUTTONDOWN => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                if matches!(rt.state.active_popover, Some(PopoverKind::ControlPanel)) {
                    match popover_hit_test(&rt.state, &PopoverKind::ControlPanel, px, py) {
                        PopoverHit::CpBrightness(pct) => {
                            rt.popover_slider_drag = Some(0);
                            let _ = SetCapture(hwnd);
                            rt.state.system.brightness_percent = pct;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SetBrightness(pct));
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        PopoverHit::CpVolume(pct) => {
                            rt.popover_slider_drag = Some(1);
                            let _ = SetCapture(hwnd);
                            rt.state.media.volume_percent = pct;
                            rt.state.media.muted = false;
                            let _ = rt
                                .worker
                                .cmd_tx
                                .send(WorkerCommand::SetVolume(pct as f32 / 100.0));
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        _ => {
                            // Tactile press-down squish (0.93x) on any Control Panel pill/circle
                            let pressed = cp_control_at(px, py);
                            if pressed != rt.state.cp_pressed {
                                rt.state.cp_pressed = pressed;
                                rt.render_popover_window();
                            }
                        }
                    }
                } else if let Some(kind) = rt.state.active_popover.as_ref() {
                    if matches!(kind, PopoverKind::Wifi | PopoverKind::Bluetooth) {
                        let pressed = list_control_at(kind, &rt.state, px, py);
                        if pressed != rt.state.cp_pressed {
                            rt.state.cp_pressed = pressed;
                            rt.render_popover_window();
                        }
                    }
                }
                handled = true;
            }
            WM_LBUTTONUP => {
                if rt.popover_slider_drag.take().is_some() {
                    let _ = ReleaseCapture();
                    handled = true;
                    return;
                }
                if rt.state.cp_pressed.take().is_some() {
                    rt.render_popover_window();
                }
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                if let Some(kind) = rt.state.active_popover.clone() {
                    match popover_hit_test(&rt.state, &kind, px, py) {
                        PopoverHit::Close => rt.close_popover(),
                        PopoverHit::Refresh => {
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::RefreshWeather {
                                lat: rt.state.config.weather_lat,
                                lon: rt.state.config.weather_lon,
                            });
                        }
                        PopoverHit::ChangeCity => {
                            let cur = CITIES
                                .iter()
                                .position(|(c, _, _)| {
                                    c.eq_ignore_ascii_case(&rt.state.config.weather_city)
                                })
                                .unwrap_or(0);
                            let (city, lat, lon) = CITIES[(cur + 1) % CITIES.len()];
                            rt.state.config.weather_city = city.to_string();
                            rt.state.config.weather_lat = lat;
                            rt.state.config.weather_lon = lon;
                            let _ = rt.state.config.save_atomic();
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::RefreshWeather { lat, lon });
                            rt.relayout_and_render();
                            rt.render_popover_window();
                        }
                        PopoverHit::StartLaunch(path) => {
                            launch_path(&path);
                            rt.close_popover();
                        }
                        PopoverHit::StartPower(action) => {
                            if let Some((armed_k, at)) = rt.state.power_armed {
                                if armed_k == action && at.elapsed() <= Duration::from_secs(3) {
                                    rt.state.power_armed = None;
                                    rt.close_popover();
                                    power_action(action);
                                    handled = true;
                                    return;
                                }
                            }
                            rt.state.power_armed = Some((action, Instant::now()));
                            rt.render_popover_window();
                        }
                        PopoverHit::WifiToggleRadio => {
                            rt.state.system.wifi_enabled = !rt.state.system.wifi_enabled;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::ToggleWifi);
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        PopoverHit::WifiScan => {
                            rt.state.wifi_scanning = true;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::ScanWifi);
                            rt.ensure_anim_timer(true);
                            rt.render_popover_window();
                        }
                        PopoverHit::WifiConnect(ssid) => {
                            rt.state.wifi_busy_ssid = Some(ssid.clone());
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::ConnectWifi(ssid));
                            rt.ensure_anim_timer(true);
                            rt.render_popover_window();
                        }
                        PopoverHit::WifiDisconnect => {
                            rt.state.wifi_busy_ssid = rt
                                .state
                                .wifi_networks
                                .iter()
                                .find(|n| n.connected)
                                .map(|n| n.ssid.clone());
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::DisconnectWifi);
                            rt.ensure_anim_timer(true);
                            rt.render_popover_window();
                        }
                        PopoverHit::WifiOpenAdvanced => {
                            open_ms_settings("ms-settings:network-wifi");
                            rt.close_popover();
                        }
                        PopoverHit::BtToggleRadio => {
                            rt.state.system.bluetooth_enabled = !rt.state.system.bluetooth_enabled;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::ToggleBluetooth);
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        PopoverHit::BtScan => {
                            rt.state.bt_scanning = true;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::ScanBluetooth);
                            rt.ensure_anim_timer(true);
                            rt.render_popover_window();
                        }
                        PopoverHit::BtToggleDevice { address, connect } => {
                            rt.state.bt_busy_addr = Some(address);
                            let _ = rt
                                .worker
                                .cmd_tx
                                .send(WorkerCommand::SetBtConnection { address, connect });
                            rt.ensure_anim_timer(true);
                            rt.render_popover_window();
                        }
                        PopoverHit::BtOpenAdvanced => {
                            open_ms_settings("ms-settings:bluetooth");
                            rt.close_popover();
                        }
                        PopoverHit::AudioSelectOutput(id) => {
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SetAudioOutput(id));
                        }
                        PopoverHit::AudioOpenAdvanced => {
                            open_ms_settings("ms-settings:sound");
                            rt.close_popover();
                        }
                        PopoverHit::CpOpenWifi => {
                            let anchor = rt
                                .state
                                .layout
                                .control_panel_btn
                                .map(|r| r.x + r.w * 0.5)
                                .unwrap_or(rt.state.layout.total_width - 40.0);
                            rt.open_popover(PopoverKind::Wifi, anchor);
                        }
                        PopoverHit::CpOpenBluetooth => {
                            let anchor = rt
                                .state
                                .layout
                                .control_panel_btn
                                .map(|r| r.x + r.w * 0.5)
                                .unwrap_or(rt.state.layout.total_width - 40.0);
                            rt.open_popover(PopoverKind::Bluetooth, anchor);
                        }
                        PopoverHit::CpOpenAudio => {
                            let anchor = rt
                                .state
                                .layout
                                .control_panel_btn
                                .map(|r| r.x + r.w * 0.5)
                                .unwrap_or(rt.state.layout.total_width - 40.0);
                            rt.open_popover(PopoverKind::AudioOutput, anchor);
                        }
                        PopoverHit::CpToggleAutoHide => {
                            rt.state.config.auto_hide = !rt.state.config.auto_hide;
                            let _ = rt.state.config.save_atomic();
                            rt.evaluate_auto_hide();
                            rt.render_popover_window();
                        }
                        PopoverHit::CpToggleZen => {
                            rt.desktop_cfg.zen_mode = !rt.desktop_cfg.zen_mode;
                            rt.state.desktop_zen = rt.desktop_cfg.zen_mode;
                            let _ = rt.desktop_cfg.save_atomic();
                            rt.render_desktop_window();
                            rt.render_popover_window();
                        }
                        PopoverHit::CpBrightness(pct) => {
                            rt.state.system.brightness_percent = pct;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SetBrightness(pct));
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        PopoverHit::CpVolume(pct) => {
                            rt.state.media.volume_percent = pct;
                            rt.state.media.muted = false;
                            let _ = rt
                                .worker
                                .cmd_tx
                                .send(WorkerCommand::SetVolume(pct as f32 / 100.0));
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        PopoverHit::CpToggleMute => {
                            rt.state.media.muted = !rt.state.media.muted;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::ToggleMute);
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                        PopoverHit::CpMediaPrev => {
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipPrev);
                        }
                        PopoverHit::CpMediaPlayPause => {
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::TogglePlayPause);
                        }
                        PopoverHit::CpMediaNext => {
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipNext);
                        }
                        PopoverHit::CpOpenSettings => {
                            open_ms_settings("ms-settings:");
                            rt.close_popover();
                        }
                        PopoverHit::CpOpenCustomizer => {
                            rt.close_popover();
                            rt.open_customizer();
                        }
                        PopoverHit::CpLockPc => {
                            rt.close_popover();
                            lock_workstation();
                        }
                        PopoverHit::CpCycleTheme => {
                            let next = match rt.state.config.theme {
                                DockTheme::LiquidGlass => DockTheme::IosGlass,
                                DockTheme::IosGlass => DockTheme::Midnight,
                                DockTheme::Midnight => DockTheme::Black,
                                DockTheme::Black => DockTheme::White,
                                DockTheme::White => DockTheme::LiquidGlass,
                            };
                            rt.apply_theme(next);
                            rt.render_popover_window();
                        }
                        PopoverHit::CpTogglePomodoro => {
                            rt.engine.timers.toggle_pomodoro();
                            rt.render_dock_fast();
                            rt.render_popover_window();
                        }
                        PopoverHit::CpLaunchCalc => {
                            launch_path("calc.exe");
                            rt.close_popover();
                        }
                        PopoverHit::CpScreenshot => {
                            rt.close_popover();
                            launch_path("ms-screenclip:");
                        }
                        PopoverHit::TrayFocusApp(i) => {
                            if let Some(app) = rt.state.tray_apps.get(i).cloned() {
                                rt.close_popover();
                                focus_tray_app(app.hwnd, &app.exe_path);
                            }
                        }
                        PopoverHit::TrayRefresh => {
                            rt.state.tray_apps = collect_tray_apps(rt.dock_hwnd);
                            rt.render_popover_window();
                        }
                        PopoverHit::TrayOpenSettings => {
                            open_ms_settings("ms-settings:taskbar");
                            rt.close_popover();
                        }
                        PopoverHit::ClipboardCopy(i) => {
                            if let Some(txt) = rt.state.clipboard_history.get(i).cloned() {
                                let _ = write_clipboard_text(&txt);
                                rt.state.clipboard_copied_idx = Some((i, Instant::now()));
                                rt.render_popover_window();
                            }
                        }
                        PopoverHit::ClipboardClearAll => {
                            rt.state.clipboard_history.clear();
                            rt.state.clipboard_copied_idx = None;
                            rt.render_popover_window();
                        }
                        PopoverHit::QuickNoteSave => {
                            let body = rt.state.quick_note_input.trim().to_string();
                            if !body.is_empty() {
                                rt.state.config.note.body = body;
                                let _ = rt.state.config.save_atomic();
                                rt.render_desktop_window();
                            }
                            rt.close_popover();
                        }
                        PopoverHit::CalendarPrevMonth => {
                            if let PopoverKind::Calendar { year, month } = kind {
                                let (ny, nm) = if month == 1 { (year - 1, 12) } else { (year, month - 1) };
                                rt.state.active_popover =
                                    Some(PopoverKind::Calendar { year: ny, month: nm });
                                rt.render_popover_window();
                            }
                        }
                        PopoverHit::CalendarNextMonth => {
                            if let PopoverKind::Calendar { year, month } = kind {
                                let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
                                rt.state.active_popover =
                                    Some(PopoverKind::Calendar { year: ny, month: nm });
                                rt.render_popover_window();
                            }
                        }
                        PopoverHit::CalendarToday => {
                            let now = Local::now();
                            rt.state.active_popover = Some(PopoverKind::Calendar {
                                year: now.year(),
                                month: now.month(),
                            });
                            rt.render_popover_window();
                        }
                        PopoverHit::CalendarInputFocus => {
                            rt.state.calendar_input_active = true;
                            let _ = SetForegroundWindow(hwnd);
                            rt.render_popover_window();
                        }
                        PopoverHit::CalendarAddEvent => {
                            rt.add_calendar_event();
                            rt.render_popover_window();
                        }
                        PopoverHit::CalendarDeleteEvent(i) => {
                            if i < rt.state.config.events.len() {
                                rt.state.config.events.remove(i);
                                let _ = rt.state.config.save_atomic();
                            }
                            rt.render_popover_window();
                        }
                        PopoverHit::None => {}
                    }
                }
                handled = true;
            }
            WM_MOUSEMOVE => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                if let Some(which) = rt.popover_slider_drag {
                    if which == 0 {
                        let pct = (((px - 50.0) / 244.0).clamp(0.0, 1.0) * 100.0).round() as u8;
                        if pct != rt.state.system.brightness_percent {
                            rt.state.system.brightness_percent = pct;
                            let _ = rt.worker.cmd_tx.send(WorkerCommand::SetBrightness(pct));
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                    } else if which == 1 {
                        let pct = (((px - 50.0) / 216.0).clamp(0.0, 1.0) * 100.0).round() as u8;
                        if pct != rt.state.media.volume_percent || rt.state.media.muted {
                            rt.state.media.volume_percent = pct;
                            rt.state.media.muted = false;
                            let _ = rt
                                .worker
                                .cmd_tx
                                .send(WorkerCommand::SetVolume(pct as f32 / 100.0));
                            rt.render_popover_window();
                            rt.render_dock_fast();
                        }
                    }
                } else if matches!(rt.state.active_popover, Some(PopoverKind::ControlPanel)) {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    let hov = cp_control_at(px, py);
                    if hov != rt.state.cp_hovered {
                        rt.state.cp_hovered = hov;
                        rt.render_popover_window();
                    }
                } else if matches!(
                    rt.state.active_popover,
                    Some(PopoverKind::Wifi | PopoverKind::Bluetooth)
                ) {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    if let Some(kind) = rt.state.active_popover.as_ref() {
                        let hov = list_control_at(kind, &rt.state, px, py);
                        if hov != rt.state.cp_hovered {
                            rt.state.cp_hovered = hov;
                            rt.render_popover_window();
                        }
                    }
                } else if matches!(rt.state.active_popover, Some(PopoverKind::Start)) {
                    let hov = start_hover_index(&rt.state, px, py);
                    if hov != rt.state.start_hovered {
                        rt.state.start_hovered = hov;
                        if let Some(idx) = hov {
                            rt.state.start_selected = idx;
                        }
                        rt.render_popover_window();
                    }
                }
                handled = true;
            }
            WM_MOUSELEAVE => {
                if rt.state.cp_hovered.take().is_some() || rt.state.cp_pressed.take().is_some() {
                    rt.render_popover_window();
                }
                handled = true;
            }
            WM_KEYDOWN => {
                if matches!(rt.state.active_popover, Some(PopoverKind::Start)) {
                    let len = pane_ui::popover_renderer::filtered_start_apps(&rt.state).len();
                    match wparam.0 {
                        0x1B => rt.close_popover(), // Esc
                        0x25 if len > 0 => {
                            // Left
                            rt.state.start_selected = rt.state.start_selected.saturating_sub(1);
                            rt.state.start_hovered = None;
                            rt.render_popover_window();
                        }
                        0x27 if len > 0 => {
                            // Right
                            rt.state.start_selected = (rt.state.start_selected + 1).min(len - 1);
                            rt.state.start_hovered = None;
                            rt.render_popover_window();
                        }
                        0x26 if len > 0 => {
                            // Up
                            rt.state.start_selected = rt.state.start_selected.saturating_sub(3);
                            rt.state.start_hovered = None;
                            rt.render_popover_window();
                        }
                        0x28 if len > 0 => {
                            // Down
                            rt.state.start_selected = (rt.state.start_selected + 3).min(len - 1);
                            rt.state.start_hovered = None;
                            rt.render_popover_window();
                        }
                        _ => {}
                    }
                }
                handled = true;
            }
            WM_CHAR => {
                if let Some(ch) = char::from_u32(wparam.0 as u32) {
                    if matches!(rt.state.active_popover, Some(PopoverKind::Start)) {
                        match ch {
                            '\x1b' => rt.close_popover(),
                            '\x08' => {
                                rt.state.start_query.pop();
                                rt.state.start_selected = 0;
                                rt.state.start_hovered = None;
                                rt.render_popover_window();
                            }
                            '\r' => {
                                let apps = pane_ui::popover_renderer::filtered_start_apps(&rt.state);
                                if !apps.is_empty() {
                                    let idx = rt.state.start_selected.min(apps.len() - 1);
                                    let p = apps[idx].path.clone();
                                    launch_path(&p);
                                    rt.close_popover();
                                }
                            }
                            c if !c.is_control() && rt.state.start_query.chars().count() < 32 => {
                                rt.state.start_query.push(c);
                                rt.state.start_selected = 0;
                                rt.state.start_hovered = None;
                                rt.render_popover_window();
                            }
                            _ => {}
                        }
                    } else if matches!(rt.state.active_popover, Some(PopoverKind::QuickNote)) {
                        match ch {
                            '\x1b' => rt.close_popover(),
                            '\r' => {
                                let body = rt.state.quick_note_input.trim().to_string();
                                if !body.is_empty() {
                                    rt.state.config.note.body = body;
                                    let _ = rt.state.config.save_atomic();
                                    rt.render_desktop_window();
                                }
                                rt.close_popover();
                            }
                            '\x08' => {
                                rt.state.quick_note_input.pop();
                                rt.render_popover_window();
                            }
                            c if !c.is_control() && rt.state.quick_note_input.chars().count() < 160 => {
                                rt.state.quick_note_input.push(c);
                                rt.render_popover_window();
                            }
                            _ => {}
                        }
                    } else if matches!(rt.state.active_popover, Some(PopoverKind::Calendar { .. }))
                        && rt.state.calendar_input_active
                    {
                        match ch {
                            '\r' => rt.add_calendar_event(),
                            '\x08' => {
                                rt.state.calendar_input.pop();
                            }
                            '\x1b' => rt.state.calendar_input_active = false,
                            c if !c.is_control() && rt.state.calendar_input.chars().count() < 40 => {
                                rt.state.calendar_input.push(c);
                            }
                            _ => {}
                        }
                        rt.render_popover_window();
                    }
                }
                handled = true;
            }
            _ => {}
        }
    });
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn desktop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_WINDOWPOSCHANGING {
        if lparam.0 != 0 {
            let wp = &mut *(lparam.0 as *mut WINDOWPOS);
            wp.hwndInsertAfter = HWND_BOTTOM;
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    if msg == WM_RBUTTONUP {
        let target: Option<(usize, bool, bool)> = APP.with(|cell| {
            let Ok(opt) = cell.try_borrow() else {
                return None;
            };
            let rt = opt.as_ref()?;
            let scale = (dpi_for_window(hwnd) as f32) / 96.0;
            let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
            let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
            let idx = match desktop_hit_test(&rt.desktop_cfg, px, py) {
                DesktopHit::None => return None,
                DesktopHit::WidgetBody(i)
                | DesktopHit::CalendarPrev(i)
                | DesktopHit::CalendarNext(i)
                | DesktopHit::MediaPrev(i)
                | DesktopHit::MediaPlayPause(i)
                | DesktopHit::MediaNext(i)
                | DesktopHit::StickyInput(i)
                | DesktopHit::StickyTodo(i, _) => i,
            };
            let w = rt.desktop_cfg.widgets.get(idx)?;
            Some((idx, w.locked, w.kind == DesktopWidgetKind::GiantClock))
        });

        if let Some((idx, locked, is_clock)) = target {
            let cmd = TrayIcon::show_desktop_widget_menu(hwnd, locked, is_clock);
            if cmd != 0 {
                APP.with(|cell| {
                    let Ok(mut opt) = cell.try_borrow_mut() else {
                        return;
                    };
                    let Some(rt) = opt.as_mut() else {
                        return;
                    };
                    match cmd {
                        DW_CMD_LOCK => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.locked = !w.locked;
                            }
                        }
                        DW_CMD_SNAP => {
                            rt.desktop_cfg.snap_to_grid = !rt.desktop_cfg.snap_to_grid;
                        }
                        DW_CMD_SCALE_SM => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.scale = WidgetScale::Small;
                            }
                        }
                        DW_CMD_SCALE_MD => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.scale = WidgetScale::Medium;
                            }
                        }
                        DW_CMD_SCALE_LG => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.scale = WidgetScale::Large;
                            }
                        }
                        DW_CMD_STYLE_DARK => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.style = DesktopWidgetStyle::FrostedDark;
                            }
                        }
                        DW_CMD_STYLE_LIGHT => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.style = DesktopWidgetStyle::FrostedLight;
                            }
                        }
                        DW_CMD_STYLE_TYPO => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.style = DesktopWidgetStyle::MinimalistTypographic;
                            }
                        }
                        DW_CMD_CLK_STACKED => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.clock_style = ClockStyle::StackedBold;
                            }
                        }
                        DW_CMD_CLK_SPLIT => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.clock_style = ClockStyle::SplitModern;
                            }
                        }
                        DW_CMD_CLK_ANALOG => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.clock_style = ClockStyle::AnalogGlass;
                            }
                        }
                        DW_CMD_HIDE => {
                            if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                                w.enabled = false;
                            }
                        }
                        DW_CMD_SETTINGS => {
                            rt.customizer_tab = 1;
                            rt.open_customizer();
                        }
                        _ => {}
                    }
                    let _ = rt.desktop_cfg.save_atomic();
                    rt.render_desktop_window();
                    if rt.state.customizer_open {
                        rt.render_customizer_window();
                    }
                });
            }
        }
        return LRESULT(0);
    }

    let mut handled = false;
    let mut custom_res: Option<LRESULT> = None;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };
        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        match msg {
            WM_NCHITTEST => {
                let sx = (lparam.0 & 0xFFFF) as i16 as i32;
                let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let px = (sx - rt.monitor.rect.left) as f32 / scale;
                let py = (sy - rt.monitor.rect.top) as f32 / scale;
                if desktop_hit_test(&rt.desktop_cfg, px, py) != DesktopHit::None {
                    custom_res = Some(LRESULT(HTCLIENT as isize));
                } else {
                    custom_res = Some(LRESULT(HTTRANSPARENT as isize));
                }
                handled = true;
            }
            WM_LBUTTONDOWN => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                match desktop_hit_test(&rt.desktop_cfg, px, py) {
                    DesktopHit::CalendarPrev(_) => {
                        if rt.desktop_cal_month == 1 {
                            rt.desktop_cal_year -= 1;
                            rt.desktop_cal_month = 12;
                        } else {
                            rt.desktop_cal_month -= 1;
                        }
                        rt.render_desktop_window();
                    }
                    DesktopHit::CalendarNext(_) => {
                        if rt.desktop_cal_month == 12 {
                            rt.desktop_cal_year += 1;
                            rt.desktop_cal_month = 1;
                        } else {
                            rt.desktop_cal_month += 1;
                        }
                        rt.render_desktop_window();
                    }
                    DesktopHit::MediaPrev(_) => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipPrev);
                    }
                    DesktopHit::MediaPlayPause(_) => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::TogglePlayPause);
                    }
                    DesktopHit::MediaNext(_) => {
                        let _ = rt.worker.cmd_tx.send(WorkerCommand::SkipNext);
                    }
                    DesktopHit::StickyInput(_) => {
                        rt.desktop_sticky_focus = true;
                        let _ = SetForegroundWindow(hwnd);
                        rt.render_desktop_window();
                    }
                    DesktopHit::StickyTodo(_, ti) => {
                        if let Some(t) = rt.state.config.todos.get_mut(ti) {
                            t.done = !t.done;
                            let _ = rt.state.config.save_atomic();
                            rt.render_desktop_window();
                            rt.relayout_and_render();
                        }
                    }
                    DesktopHit::WidgetBody(idx) => {
                        rt.desktop_sticky_focus = false;
                        if let Some(w) = rt.desktop_cfg.widgets.get(idx) {
                            if !w.locked {
                                rt.desktop_drag = Some((idx, px - w.x, py - w.y));
                                let _ = SetCapture(hwnd);
                                rt.render_desktop_window();
                            }
                        }
                    }
                    DesktopHit::None => {
                        rt.desktop_sticky_focus = false;
                    }
                }
                handled = true;
            }
            WM_MOUSEMOVE => {
                if let Some((idx, ox, oy)) = rt.desktop_drag {
                    let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                    let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                    let scr_w = rt.monitor.width() as f32 / scale;
                    let scr_h = rt.monitor.height() as f32 / scale;
                    let snap = rt.desktop_cfg.snap_to_grid;
                    if let Some(w) = rt.desktop_cfg.widgets.get_mut(idx) {
                        let (bw, bh) = w.kind.base_size();
                        let ww = bw * w.scale.factor();
                        let wh = bh * w.scale.factor();
                        let mut nx = (px - ox).clamp(8.0, (scr_w - ww - 8.0).max(8.0));
                        let mut ny = (py - oy).clamp(8.0, (scr_h - wh - 8.0).max(8.0));
                        if snap {
                            nx = (nx / 16.0).round() * 16.0;
                            ny = (ny / 16.0).round() * 16.0;
                        }
                        w.x = nx;
                        w.y = ny;
                    }
                    rt.render_desktop_window();
                }
                handled = true;
            }
            WM_LBUTTONUP => {
                if rt.desktop_drag.take().is_some() {
                    let _ = ReleaseCapture();
                    let _ = rt.desktop_cfg.save_atomic();
                    rt.render_desktop_window();
                }
                handled = true;
            }
            WM_CHAR => {
                if rt.desktop_sticky_focus {
                    if let Some(ch) = char::from_u32(wparam.0 as u32) {
                        match ch {
                            '\x1b' => {
                                rt.desktop_sticky_focus = false;
                            }
                            '\x08' => {
                                rt.desktop_cfg.sticky_text.pop();
                                let _ = rt.desktop_cfg.save_atomic();
                            }
                            '\r' => {
                                if rt.desktop_cfg.sticky_text.chars().count() < 160 {
                                    rt.desktop_cfg.sticky_text.push(' ');
                                    let _ = rt.desktop_cfg.save_atomic();
                                }
                            }
                            c if !c.is_control()
                                && rt.desktop_cfg.sticky_text.chars().count() < 160 =>
                            {
                                rt.desktop_cfg.sticky_text.push(c);
                                let _ = rt.desktop_cfg.save_atomic();
                            }
                            _ => {}
                        }
                        rt.render_desktop_window();
                    }
                }
                handled = true;
            }
            _ => {}
        }
    });
    if let Some(res) = custom_res {
        res
    } else if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn preview_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let mut handled = false;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };
        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        match msg {
            WM_MOUSEMOVE => {
                if !rt.preview_hovered {
                    rt.preview_hovered = true;
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                let app_ref = rt.preview_app_idx.and_then(|idx| rt.state.apps.get(idx));
                let close_hov = preview_hit_test(app_ref, px, py) == PreviewHit::Close;
                if close_hov != rt.preview_close_hovered {
                    rt.preview_close_hovered = close_hov;
                    if let (Some(idx), Some(surf)) = (rt.preview_app_idx, &rt.preview_surface) {
                        if let Some(app) = rt.state.apps.get(idx) {
                            render_preview(&rt.gpu, surf, &rt.state, app, close_hov);
                        }
                    }
                }
                handled = true;
            }
            WM_MOUSELEAVE => {
                rt.preview_hovered = false;
                rt.preview_close_hovered = false;
                let mut pt = POINT::default();
                let mut drc = RECT::default();
                let in_dock = GetCursorPos(&mut pt).is_ok()
                    && GetWindowRect(rt.dock_hwnd, &mut drc).is_ok()
                    && pt.x >= drc.left
                    && pt.x <= drc.right
                    && pt.y >= drc.top
                    && pt.y <= drc.bottom;
                if !in_dock {
                    rt.hide_app_preview();
                }
                handled = true;
            }
            WM_LBUTTONUP => {
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                if let Some(app_idx) = rt.preview_app_idx {
                    let app_ref = rt.state.apps.get(app_idx);
                    match preview_hit_test(app_ref, px, py) {
                        PreviewHit::Close => {
                            if let Some(app) = rt.state.apps.get(app_idx).cloned() {
                                rt.hide_app_preview();
                                rt.state.animations.trigger_app_close(app_idx + 1);
                                rt.ensure_anim_timer(true);
                                close_app_window(&app);
                            }
                        }
                        PreviewHit::FocusWindow(h) => {
                            rt.hide_app_preview();
                            focus_window_hwnd(h);
                        }
                        PreviewHit::CloseWindow(h) => {
                            rt.hide_app_preview();
                            close_window_hwnd(h);
                        }
                        PreviewHit::Body => {
                            rt.trigger_app_click(app_idx);
                        }
                        PreviewHit::None => {}
                    }
                }
                handled = true;
            }
            _ => {}
        }
    });
    if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

unsafe extern "system" fn transition_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn pet_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_RBUTTONUP {
        let menu_info = APP.with(|cell| {
            let Ok(opt) = cell.try_borrow() else {
                return None;
            };
            let rt = opt.as_ref()?;
            let hab = match rt.state.config.pet.habitat {
                PetHabitat::DockPerch => 0u8,
                PetHabitat::IslandPerch => 1u8,
                PetHabitat::FreeRoam => 2u8,
            };
            let sz = match rt.state.config.pet.size {
                PetSize::Mini => 0u8,
                PetSize::Normal => 1u8,
                PetSize::Large => 2u8,
            };
            Some((
                hab,
                sz,
                rt.state.config.pet.sleep,
                rt.state.config.pet.anchor_active_window,
                rt.state.config.pet.auto_walk,
                rt.state.config.pet.mute_sound,
            ))
        });
        if let Some((hab, sz, sleep, anchored, auto_walk, muted)) = menu_info {
            let cmd = TrayIcon::show_pet_menu(hwnd, hab, sz, sleep, anchored, auto_walk, muted);
            if cmd != 0 {
                APP.with(|cell| {
                    if let Ok(mut opt) = cell.try_borrow_mut() {
                        if let Some(rt) = opt.as_mut() {
                            rt.handle_pet_command(cmd);
                        }
                    }
                });
            }
        }
        return LRESULT(0);
    }

    if msg == WM_DROPFILES {
        let hdrop = HDROP(wparam.0 as *mut core::ffi::c_void);
        let count = DragQueryFileW(hdrop, 0xFFFF_FFFF, None);
        let mut files: Vec<String> = Vec::new();
        for i in 0..count.min(16) {
            let len = DragQueryFileW(hdrop, i, None);
            if len > 0 {
                let mut buf = vec![0u16; len as usize + 1];
                let _ = DragQueryFileW(hdrop, i, Some(&mut buf));
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                if !s.is_empty() {
                    files.push(s);
                }
            }
        }
        DragFinish(hdrop);

        if !files.is_empty() {
            APP.with(|cell| {
                if let Ok(mut opt) = cell.try_borrow_mut() {
                    if let Some(rt) = opt.as_mut() {
                        let s_dip = rt.state.config.pet.size.px();
                        rt.pet_anim.poke(pet_window_dip(s_dip), s_dip);
                        rt.pet_file_hover = false;
                        rt.ensure_anim_timer(true);
                    }
                }
            });
            let cmd = TrayIcon::show_pet_drop_menu(hwnd, files.len());
            match cmd {
                PET_DROP_SHELF => {
                    APP.with(|cell| {
                        if let Ok(mut opt) = cell.try_borrow_mut() {
                            if let Some(rt) = opt.as_mut() {
                                for p in &files {
                                    if !rt.state.file_shelf.iter().any(|x| x == p) {
                                        rt.state.file_shelf.push(p.clone());
                                    }
                                }
                                if rt.state.file_shelf.len() > 8 {
                                    let drain = rt.state.file_shelf.len() - 8;
                                    rt.state.file_shelf.drain(0..drain);
                                }
                                if !rt.state.config.island_enabled {
                                    rt.state.config.island_enabled = true;
                                    let _ = rt.state.config.save_atomic();
                                }
                                rt.state.animations.island_expand.set_target(1.0);
                                rt.state.animations.wake();
                                rt.render_island_window();
                                rt.ensure_anim_timer(true);
                            }
                        }
                    });
                }
                PET_DROP_TRASH => {
                    let _ = move_to_recycle_bin(&files);
                }
                _ => {}
            }
        }
        return LRESULT(0);
    }

    let mut handled = false;
    let mut custom_res: Option<LRESULT> = None;
    APP.with(|cell| {
        let Ok(mut opt) = cell.try_borrow_mut() else {
            return;
        };
        let Some(rt) = opt.as_mut() else {
            return;
        };
        let scale = (dpi_for_window(hwnd) as f32) / 96.0;
        let sprite_dip = rt.state.config.pet.size.px();
        let (win_w_dip, win_h_dip) = pet_window_size(sprite_dip, rt.hydration_active);
        let sr = pet_sprite_rect_in(win_w_dip, win_h_dip, sprite_dip);

        match msg {
            WM_NCHITTEST => {
                if rt.pet_dragging || rt.hydration_active {
                    custom_res = Some(LRESULT(HTCLIENT as isize));
                    handled = true;
                    return;
                }
                let sx = (lparam.0 & 0xFFFF) as i16 as i32;
                let sy = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
                let mut rc = RECT::default();
                let _ = GetWindowRect(hwnd, &mut rc);
                let lx = (sx - rc.left) as f32 / scale;
                let ly = (sy - rc.top) as f32 / scale;
                let pad = 6.0;
                let hit = lx >= sr.x - pad
                    && lx <= sr.right() + pad
                    && ly >= sr.y - pad
                    && ly <= sr.bottom() + pad;
                custom_res = Some(LRESULT(if hit {
                    HTCLIENT as isize
                } else {
                    HTTRANSPARENT as isize
                }));
                handled = true;
            }
            WM_MOUSEMOVE => {
                if !rt.pet_mouse_tracked {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    rt.pet_mouse_tracked = true;
                }
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / scale;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / scale;
                rt.pet_hover_body = sr.contains(px, py);
                rt.pet_hover_head = rt.pet_hover_body && py <= sr.y + sr.h * 0.52;
                rt.pet_head_cursor_x = if rt.pet_hover_head { Some(px) } else { None };

                if rt.pet_dragging {
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let gx = pt.x as f32;
                    let gy = pt.y as f32;
                    let dx_start = gx - rt.pet_drag_start.0;
                    let dy_start = gy - rt.pet_drag_start.1;
                    if !rt.pet_drag_moved && (dx_start * dx_start + dy_start * dy_start) > 36.0 {
                        rt.pet_drag_moved = true;
                    }
                    if rt.pet_drag_moved {
                        let vx = (gx - rt.pet_last_drag_x) * 60.0;
                        rt.pet_drag_vx = rt.pet_drag_vx * 0.5 + vx * 0.5;
                        rt.pet_last_drag_x = gx;
                        rt.pet_anim.x = gx - rt.pet_drag_offset.0;
                        rt.pet_anim.y = gy - rt.pet_drag_offset.1;
                        rt.pet_anim.target_x = rt.pet_anim.x;
                    }
                }
                rt.ensure_anim_timer(true);
                handled = true;
            }
            WM_MOUSELEAVE => {
                rt.pet_mouse_tracked = false;
                rt.pet_hover_body = false;
                rt.pet_hover_head = false;
                rt.pet_head_cursor_x = None;
                handled = true;
            }
            WM_LBUTTONDOWN => {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                rt.pet_dragging = true;
                rt.pet_drag_moved = false;
                rt.pet_drag_start = (pt.x as f32, pt.y as f32);
                rt.pet_last_drag_x = pt.x as f32;
                rt.pet_drag_offset = (pt.x as f32 - rt.pet_anim.x, pt.y as f32 - rt.pet_anim.y);
                rt.pet_drag_vx = 0.0;
                let _ = SetCapture(hwnd);
                rt.ensure_anim_timer(true);
                handled = true;
            }
            WM_LBUTTONUP => {
                if rt.pet_dragging {
                    rt.pet_dragging = false;
                    let _ = ReleaseCapture();
                    if rt.pet_drag_moved {
                        rt.state.config.pet.habitat = PetHabitat::FreeRoam;
                        rt.state.config.pet.anchor_active_window = false;
                        rt.state.config.pet.free_x = rt.pet_anim.x;
                        rt.state.config.pet.free_y = rt.pet_anim.y;
                        let _ = rt.state.config.save_atomic();
                        if rt.state.customizer_open {
                            rt.render_customizer_window();
                        }
                    } else {
                        if rt.hydration_active {
                            rt.hydration_active = false;
                            rt.hydration_last_reset = Instant::now();
                        }
                        let is_dbl = rt
                            .pet_last_click
                            .map(|t| t.elapsed() <= Duration::from_millis(380))
                            .unwrap_or(false);
                        rt.pet_last_click = Some(Instant::now());
                        if is_dbl {
                            rt.pet_last_click = None;
                            rt.state.quick_note_input = rt.state.config.note.body.clone();
                            let anchor = rt.state.layout.window_w * 0.5;
                            rt.open_popover(PopoverKind::QuickNote, anchor);
                            let _ = SetForegroundWindow(rt.popover_hwnd);
                        } else {
                            rt.pet_anim.poke(win_w_dip, sprite_dip);
                            if !rt.state.config.pet.mute_sound && !rt.state.config.pet.sleep {
                                play_meow();
                            }
                        }
                    }
                    rt.ensure_anim_timer(true);
                }
                handled = true;
            }
            _ => {}
        }
    });

    if let Some(r) = custom_res {
        r
    } else if handled {
        LRESULT(0)
    } else {
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }
}

fn parse_event_input(text: &str, default_time: &str) -> (String, String) {
    let mut parts = text.splitn(2, ' ');
    if let (Some(first), Some(rest)) = (parts.next(), parts.next()) {
        if let Some((h, m)) = first.split_once(':') {
            if let (Ok(h), Ok(m)) = (h.parse::<u32>(), m.parse::<u32>()) {
                if h < 24 && m < 60 && !rest.trim().is_empty() {
                    return (format!("{h:02}:{m:02}"), rest.trim().to_string());
                }
            }
        }
    }
    (default_time.to_string(), text.to_string())
}

fn register_class(
    hinstance: windows::Win32::Foundation::HINSTANCE,
    name: PCWSTR,
    wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    cursor: windows::Win32::UI::WindowsAndMessaging::HCURSOR,
) {
    unsafe {
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            hCursor: cursor,
            lpszClassName: name,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
    }
}

#[allow(clippy::too_many_arguments)]
fn create_layered_window(
    hinstance: windows::Win32::Foundation::HINSTANCE,
    class_name: PCWSTR,
    title: PCWSTR,
    ex_style: windows::Win32::UI::WindowsAndMessaging::WINDOW_EX_STYLE,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Option<HWND> {
    unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            title,
            WS_POPUP,
            x,
            y,
            w,
            h,
            HWND::default(),
            None,
            hinstance,
            None,
        )
        .ok()
    }
}
