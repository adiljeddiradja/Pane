use windows::core::{w, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryDataAvailable, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
    WINHTTP_FLAG_SECURE,
};

use crate::to_wide_null;

/// Ultra-lightweight native Windows Schannel HTTPS GET client using WinHTTP (zero external TLS bloat).
pub fn https_get(host: &str, path: &str, headers: &[(&str, &str)]) -> Option<String> {
    unsafe {
        let session = WinHttpOpen(
            w!("Pane/1.0"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        );
        if session.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session, 4000, 4000, 5000, 5000);

        let w_host = to_wide_null(host);
        let connect = WinHttpConnect(session, PCWSTR(w_host.as_ptr()), 443, 0);
        if connect.is_null() {
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        let w_path = to_wide_null(path);
        let req = WinHttpOpenRequest(
            connect,
            w!("GET"),
            PCWSTR(w_path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        );
        if req.is_null() {
            let _ = WinHttpCloseHandle(connect);
            let _ = WinHttpCloseHandle(session);
            return None;
        }

        for (k, v) in headers {
            let line = format!("{k}: {v}\r\n");
            let w_line = to_wide_null(&line);
            let _ = WinHttpAddRequestHeaders(
                req,
                &w_line[..w_line.len() - 1],
                WINHTTP_ADDREQ_FLAG_ADD,
            );
        }

        let mut body = Vec::new();
        let sent = WinHttpSendRequest(req, None, None, 0, 0, 0).is_ok();
        if sent && WinHttpReceiveResponse(req, std::ptr::null_mut()).is_ok() {
            loop {
                let mut avail = 0u32;
                if WinHttpQueryDataAvailable(req, &mut avail).is_err() || avail == 0 {
                    break;
                }
                let to_read = avail.min(16384) as usize;
                let mut chunk = vec![0u8; to_read];
                let mut read = 0u32;
                if WinHttpReadData(req, chunk.as_mut_ptr() as *mut _, to_read as u32, &mut read)
                    .is_ok()
                    && read > 0
                {
                    body.extend_from_slice(&chunk[..read as usize]);
                } else {
                    break;
                }
            }
        }

        let _ = WinHttpCloseHandle(req);
        let _ = WinHttpCloseHandle(connect);
        let _ = WinHttpCloseHandle(session);

        if body.is_empty() {
            None
        } else {
            String::from_utf8(body).ok()
        }
    }
}
