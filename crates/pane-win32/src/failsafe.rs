use windows::Win32::Foundation::BOOL;
use windows::Win32::System::Console::SetConsoleCtrlHandler;

use crate::taskbar::restore_taskbar_global;

unsafe extern "system" fn console_ctrl_handler(_ctrl_type: u32) -> BOOL {
    restore_taskbar_global();
    BOOL(0)
}

/// Installs OS-level console/logoff/shutdown control handlers so the native Windows
/// taskbar (`Shell_TrayWnd` & `Shell_SecondaryTrayWnd`) is guaranteed to be restored
/// if the process receives a termination, logoff, or shutdown signal.
pub fn install_failsafe_handlers() {
    unsafe {
        let _ = SetConsoleCtrlHandler(Some(console_ctrl_handler), true);
    }
}
