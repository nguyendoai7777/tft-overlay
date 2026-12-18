//! Đọc `/lol-gameflow/v1/gameflow-phase` từ LCU API local qua WinHTTP (Windows, chỉ đọc).

use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::{
    SECURITY_FLAG_IGNORE_CERT_CN_INVALID, SECURITY_FLAG_IGNORE_CERT_DATE_INVALID,
    SECURITY_FLAG_IGNORE_UNKNOWN_CA, WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_ADDREQ_FLAG_ADD,
    WINHTTP_FLAG_SECURE, WINHTTP_OPTION_SECURITY_FLAGS, WinHttpAddRequestHeaders,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts,
};

use crate::lcu::{GameflowPhase, LockfileInfo, basic_auth_header, discover_lockfile};

/// Truy vấn trạng thái gameflow hiện tại từ League Client local nếu `lockfile` tồn tại.
pub fn poll_phase() -> Option<GameflowPhase> {
    let info = discover_lockfile()?;
    let body = fetch_gameflow_phase(&info)?;
    Some(GameflowPhase::parse(&body))
}

fn fetch_gameflow_phase(info: &LockfileInfo) -> Option<String> {
    let agent = wide("tft-overlay");
    let host = wide("127.0.0.1");
    let method = wide("GET");
    let path = wide("/lol-gameflow/v1/gameflow-phase");
    let auth = wide(&format!("Authorization: {}\r\n", basic_auth_header(&info.password)));

    // SAFETY: thao tác WinHTTP chuẩn; mọi handle được đóng bằng WinHttpCloseHandle trước khi trả về.
    unsafe {
        let session = WinHttpOpen(agent.as_ptr(), WINHTTP_ACCESS_TYPE_NO_PROXY, null(), null(), 0);
        if session.is_null() {
            return None;
        }
        WinHttpSetTimeouts(session, 500, 500, 500, 500);

        let connect = WinHttpConnect(session, host.as_ptr(), info.port, 0);
        if connect.is_null() {
            WinHttpCloseHandle(session);
            return None;
        }

        let request = WinHttpOpenRequest(
            connect,
            method.as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        );
        if request.is_null() {
            WinHttpCloseHandle(connect);
            WinHttpCloseHandle(session);
            return None;
        }

        // LCU dùng chứng chỉ tự ký ở 127.0.0.1.
        let mut flags: u32 = SECURITY_FLAG_IGNORE_UNKNOWN_CA
            | SECURITY_FLAG_IGNORE_CERT_CN_INVALID
            | SECURITY_FLAG_IGNORE_CERT_DATE_INVALID;
        WinHttpSetOption(
            request,
            WINHTTP_OPTION_SECURITY_FLAGS,
            (&mut flags as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        WinHttpAddRequestHeaders(
            request,
            auth.as_ptr(),
            u32::MAX,
            WINHTTP_ADDREQ_FLAG_ADD,
        );

        let mut body = Vec::new();
        let sent = WinHttpSendRequest(request, null(), 0, null_mut(), 0, 0, 0);
        if sent != 0 && WinHttpReceiveResponse(request, null_mut()) != 0 {
            let mut avail: u32 = 0;
            while WinHttpQueryDataAvailable(request, &mut avail) != 0 && avail > 0 {
                let to_read = avail.min(1024);
                let mut chunk = vec![0u8; to_read as usize];
                let mut read: u32 = 0;
                if WinHttpReadData(request, chunk.as_mut_ptr().cast(), to_read, &mut read) == 0
                    || read == 0
                {
                    break;
                }
                body.extend_from_slice(&chunk[..read as usize]);
                if body.len() >= 256 {
                    break;
                }
            }
        }

        WinHttpCloseHandle(request);
        WinHttpCloseHandle(connect);
        WinHttpCloseHandle(session);

        if body.is_empty() {
            None
        } else {
            String::from_utf8(body).ok()
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
