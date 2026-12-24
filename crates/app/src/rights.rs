//! Tự lo quyền chạy trên Windows để người dùng chỉ cần mở một tệp exe.
//!
//! - Exe mang nhãn toàn vẹn Low (nằm trong thư mục bị hạn chế) ⇒ tiến trình bị cắt khỏi phím / chuột và không ghi được cấu
//!   hình. `repair` xin UAC một lần, gỡ nhãn khỏi đúng tệp exe rồi mở lại app ở quyền thường.
//! - Game chạy quyền cao hơn ⇒ `relaunch_elevated` mở lại app bằng quyền quản trị.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{GetNamedSecurityInfoW, SE_FILE_OBJECT};
use windows_sys::Win32::Security::{
    ACE_HEADER, ACL, GetAce, GetSidSubAuthority, GetTokenInformation, LABEL_SECURITY_INFORMATION,
    SYSTEM_MANDATORY_LABEL_ACE, TOKEN_ELEVATION, TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    TokenElevation, TokenIntegrityLevel,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcessToken, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

const MEDIUM_RID: u32 = 0x2000;
/// `SYSTEM_MANDATORY_LABEL_ACE_TYPE`.
const LABEL_ACE_TYPE: u8 = 0x11;

/// Tiến trình này có đang chạy dưới mức toàn vẹn Medium không.
pub fn is_low_integrity() -> bool {
    // Đệm u64 để TOKEN_MANDATORY_LABEL (chứa con trỏ) nằm đúng lề; SID nằm ngay sau trong cùng đệm.
    let mut buffer = [0u64; 16];
    // SAFETY: đọc thành công thì đệm chứa TOKEN_MANDATORY_LABEL trỏ tới SID nằm trong chính đệm đó, còn sống.
    token_info(TokenIntegrityLevel, &mut buffer)
        && unsafe {
            let label = &*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>();
            *GetSidSubAuthority(label.Label.Sid, 0) < MEDIUM_RID
        }
}

pub fn is_elevated() -> bool {
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    token_info(TokenElevation, &mut elevation) && elevation.TokenIsElevated != 0
}

/// Đọc một mục trong token của chính tiến trình vào `out`.
fn token_info<T>(class: TOKEN_INFORMATION_CLASS, out: &mut T) -> bool {
    let mut token: HANDLE = null_mut();
    let mut written = 0u32;
    // SAFETY: `out` là vùng nhớ của ta, đúng cỡ `size_of::<T>()`; token mở ra được đóng trước khi trả về.
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let ok = GetTokenInformation(token, class, (&raw mut *out).cast(), size_of::<T>() as u32, &mut written);
        CloseHandle(token);
        ok != 0
    }
}

/// Tệp có mang nhãn toàn vẹn dưới Medium không (không nhãn = Medium).
fn has_low_label(path: &Path) -> bool {
    let path = wide(path.as_os_str());
    let mut sacl: *mut ACL = null_mut();
    let mut descriptor = null_mut();
    // SAFETY: `path` kết thúc bằng 0; `sacl` trỏ vào `descriptor`, chỉ đọc trước khi LocalFree. ACE nhãn có SID bắt đầu ở
    // trường `SidStart`.
    unsafe {
        let status = GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            LABEL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            &mut sacl,
            &mut descriptor,
        );
        if status != 0 {
            return false;
        }
        let mut ace = null_mut();
        let low = !sacl.is_null()
            && (*sacl).AceCount > 0
            && GetAce(sacl, 0, &mut ace) != 0
            && (*ace.cast::<ACE_HEADER>()).AceType == LABEL_ACE_TYPE
            && {
                let label = ace.cast::<SYSTEM_MANDATORY_LABEL_ACE>();
                *GetSidSubAuthority((&raw mut (*label).SidStart).cast(), 0) < MEDIUM_RID
            };
        LocalFree(descriptor);
        low
    }
}

/// Gỡ nhãn Low khỏi exe (hỏi UAC) rồi mở lại. `true` ⇒ bản mới đang mở, tiến trình này phải thoát.
///
/// Chỉ làm khi chính tệp exe mang nhãn Low: gỡ rồi thì không còn điều kiện để hỏi lại, nên không bao giờ lặp.
pub fn repair() -> bool {
    let (Ok(exe), Some(system)) = (std::env::current_exe(), system_dir()) else {
        return false;
    };
    if !is_low_integrity() || !has_low_label(&exe) {
        return false;
    }
    let Some(params) = repair_command(&exe, &system) else {
        return false;
    };
    run_as_admin(&system.join("cmd.exe"), &params, true)
}

/// Mở lại app bằng quyền quản trị (hỏi UAC). `true` ⇒ tiến trình này phải thoát.
pub fn relaunch_elevated() -> bool {
    std::env::current_exe().is_ok_and(|exe| run_as_admin(&exe, "", false))
}

/// Tham số cho `cmd.exe`: gỡ nhãn, được thì nhờ Explorer mở lại exe. Explorer mở bằng quyền thường của người dùng, còn tiến
/// trình Low tự mở thì bản mới vẫn là Low. `%` trong đường dẫn sẽ bị `cmd` thay thế ⇒ từ chối.
fn repair_command(exe: &Path, system: &Path) -> Option<String> {
    let exe = exe.to_str().filter(|p| !p.contains(['%', '"']))?;
    let icacls = system.join("icacls.exe");
    let explorer = system.parent()?.join("explorer.exe");
    Some(format!(
        r#"/d /c ""{}" "{exe}" /setintegritylevel M && start "" "{}" "{exe}"""#,
        icacls.to_str()?,
        explorer.to_str()?,
    ))
}

/// Chạy `program` qua UAC. `wait` ⇒ đợi xong và chỉ coi là được khi mã thoát 0. Người dùng từ chối ⇒ `false`.
fn run_as_admin(program: &Path, params: &str, wait: bool) -> bool {
    let (verb, program, params) = (wide("runas".as_ref()), wide(program.as_os_str()), wide(params.as_ref()));
    // SAFETY: các chuỗi kết thúc bằng 0 và sống suốt lời gọi; handle tiến trình trả về được đóng.
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = program.as_ptr();
        info.lpParameters = params.as_ptr();
        info.lpDirectory = null();
        info.nShow = if wait { SW_HIDE } else { SW_SHOWNORMAL };
        if ShellExecuteExW(&mut info) == 0 {
            return false;
        }
        if info.hProcess.is_null() {
            return !wait;
        }
        let mut code = 0u32;
        let done = !wait
            || (WaitForSingleObject(info.hProcess, INFINITE) == 0
                && GetExitCodeProcess(info.hProcess, &mut code) != 0
                && code == 0);
        CloseHandle(info.hProcess);
        done
    }
}

fn system_dir() -> Option<PathBuf> {
    let mut buffer = [0u16; 260];
    // SAFETY: đệm và độ dài khớp nhau.
    let len = unsafe { GetSystemDirectoryW(buffer.as_mut_ptr(), buffer.len() as u32) } as usize;
    (1..buffer.len()).contains(&len).then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..len])))
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    text.encode_wide().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_command_quotes_paths() {
        let command = repair_command(Path::new(r"D:\My Games & co\tft-overlay.exe"), Path::new(r"C:\Windows\System32"));
        assert_eq!(
            command.as_deref(),
            Some(
                r#"/d /c ""C:\Windows\System32\icacls.exe" "D:\My Games & co\tft-overlay.exe" /setintegritylevel M && start "" "C:\Windows\explorer.exe" "D:\My Games & co\tft-overlay.exe"""#
            )
        );
        assert_eq!(repair_command(Path::new(r"D:\%TEMP%\a.exe"), Path::new(r"C:\Windows\System32")), None);
    }

    /// Hạ nhãn một tệp tạm xuống Low rồi chạy đúng lệnh sửa (không qua UAC, bỏ phần mở lại) để chắc `cmd` hiểu cách trích dẫn.
    #[test]
    fn repair_command_clears_low_label() {
        use std::os::windows::process::CommandExt;
        let file = std::env::temp_dir().join(format!("tft overlay & rights {}.txt", std::process::id()));
        std::fs::write(&file, "x").unwrap();
        let system = system_dir().unwrap();
        let lowered = std::process::Command::new(system.join("icacls.exe"))
            .arg(&file)
            .args(["/setintegritylevel", "L"])
            .output()
            .unwrap();
        assert!(lowered.status.success());
        assert!(has_low_label(&file));

        let command = repair_command(&file, &system).unwrap();
        let (repair, _) = command.split_once(" && ").unwrap();
        let status = std::process::Command::new(system.join("cmd.exe")).raw_arg(format!("{repair}\"")).status().unwrap();
        assert!(status.success());
        assert!(!has_low_label(&file));
        std::fs::remove_file(&file).unwrap();
    }
}
