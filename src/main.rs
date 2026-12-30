#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
#[cfg(windows)]
mod capture;
#[cfg(windows)]
mod render;
type R<T> = Result<T, Box<dyn std::error::Error>>;
#[cfg(windows)]
mod app {
    use windows::{
        core::{w, HSTRING, PCWSTR},
        Win32::{
            Foundation::*,
            System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW, WinRT::*},
            UI::{Controls::*, WindowsAndMessaging::*},
        },
    };
    const CONFIRM: &str = concat!(
        "Allow Windows Graphics Capture for the LMU window?\r\n\r\n",
        "Use only where permitted. Anti-cheat compatibility is unverified. ",
        "Capture can add latency. Do not start during a race.\r\n\r\n",
        "Switch to LMU within 15 seconds. Ctrl + Alt + F10 stops scaling."
    );
    unsafe fn msg(h: HWND, s: &str, style: MESSAGEBOX_STYLE) -> bool {
        MessageBoxW(h, &HSTRING::from(s), w!("GTX 10 Upscale Pack"), style) == IDYES
    }
    unsafe extern "system" fn dialog(h: HWND, code: u32, a: WPARAM, _: LPARAM) -> isize {
        match code {
            WM_INITDIALOG => {
                let _ = CheckRadioButton(h, 1010, 1011, 1010);
                return 1;
            }
            WM_CLOSE => {
                let _ = EndDialog(h, 0);
            }
            WM_COMMAND => match (a.0 & 0xffff) as i32 {
                2 => {
                    let _ = EndDialog(h, 0);
                }
                1012 => {
                    let fast = IsDlgButtonChecked(h, 1011) == 1;
                    if msg(h, CONFIRM, MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2) {
                        let _ = ShowWindow(h, SW_HIDE);
                        let result = crate::capture::run(fast);
                        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                        let summary = match result {
                            Ok(s) => s,
                            Err(e) => format!("Capture stopped. {e}"),
                        };
                        let _ = SetDlgItemTextW(h, 1013, &HSTRING::from(summary));
                    }
                }
                _ => return 0,
            },
            _ => return 0,
        }
        1
    }
    pub unsafe fn run() {
        let Ok(_lock) = CreateMutexW(None, false, w!("Local\\GTX10UpscalePack01")) else {
            return;
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            msg(HWND::default(), "An upscaler is already running.", MB_OK);
            return;
        }
        if let Err(e) = RoInitialize(RO_INIT_MULTITHREADED) {
            msg(HWND::default(), &e.to_string(), MB_OK);
            return;
        }
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        });
        if DialogBoxParamW(
            HINSTANCE(instance.0),
            PCWSTR(101 as *const u16),
            None,
            Some(dialog),
            LPARAM(0),
        ) == -1
        {
            msg(
                HWND::default(),
                "The application dialog could not be opened.",
                MB_OK | MB_ICONERROR,
            );
        }
        RoUninitialize();
        let _ = CloseHandle(_lock);
    }
}
fn main() {
    #[cfg(windows)]
    unsafe {
        app::run()
    }
}
