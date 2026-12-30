use crate::{
    render::{Crop, Renderer},
    R,
};
use std::{
    sync::mpsc::{sync_channel, RecvTimeoutError},
    time::{Duration, Instant},
};
use windows::{
    core::{factory, w},
    Foundation::TypedEventHandler,
    Graphics::{Capture::*, DirectX::DirectXPixelFormat},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{Diagnostics::ToolHelp::*, WinRT::Graphics::Capture::IGraphicsCaptureItemInterop},
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

fn approved(exe: &str) -> bool {
    matches!(
        exe.to_ascii_lowercase().as_str(),
        "le mans ultimate.exe" | "lemansultimate.exe"
    )
}
unsafe fn foreground() -> (HWND, u32) {
    let h = GetForegroundWindow();
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    (h, pid)
}
unsafe fn is_game(pid: u32) -> R<bool> {
    let h = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?;
    let mut e = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut r = Process32FirstW(h, &mut e);
    let mut ok = false;
    while r.is_ok() {
        if e.th32ProcessID == pid {
            let n = e
                .szExeFile
                .iter()
                .position(|&i| i == 0)
                .unwrap_or(e.szExeFile.len());
            ok = approved(&String::from_utf16_lossy(&e.szExeFile[..n]));
            break;
        }
        r = Process32NextW(h, &mut e);
    }
    let _ = CloseHandle(h);
    Ok(ok)
}
unsafe fn pump() -> bool {
    let mut m = MSG::default();
    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
        if m.message == WM_HOTKEY || m.message == WM_QUIT || m.message == WM_CLOSE {
            return false;
        }
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    true
}
fn crop(client: RECT, bounds: RECT, fw: i32, fh: i32) -> Option<Crop> {
    let w = client.right - client.left;
    let h = client.bottom - client.top;
    let x = client.left - bounds.left;
    let y = client.top - bounds.top;
    if bounds.right - bounds.left != fw
        || bounds.bottom - bounds.top != fh
        || w < 320
        || h < 200
        || x < 0
        || y < 0
        || x + w > fw
        || y + h > fh
    {
        return None;
    }
    Some(Crop {
        left: x,
        top: y,
        width: w,
        height: h,
        frame_w: fw,
        frame_h: fh,
    })
}
unsafe fn layout(hwnd: HWND, fw: i32, fh: i32) -> R<(Crop, RECT)> {
    let mut mon = MONITORINFO {
        cbSize: std::mem::size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mon).ok()?;
    let (mut client, mut full, mut dwm) = (RECT::default(), RECT::default(), RECT::default());
    GetClientRect(hwnd, &mut client)?;
    let mut pt = POINT::default();
    ClientToScreen(hwnd, &mut pt).ok()?;
    client.left += pt.x;
    client.right += pt.x;
    client.top += pt.y;
    client.bottom += pt.y;
    GetWindowRect(hwnd, &mut full)?;
    let _ = DwmGetWindowAttribute(
        hwnd,
        DWMWA_EXTENDED_FRAME_BOUNDS,
        (&mut dwm as *mut RECT).cast(),
        std::mem::size_of::<RECT>() as u32,
    );
    let c = [dwm, full, client]
        .into_iter()
        .find_map(|r| crop(client, r, fw, fh))
        .ok_or("Unsupported window geometry. Use windowed SDR and keep the game on one screen.")?;
    let screen = mon.rcMonitor;
    if c.width > screen.right - screen.left
        || c.height > screen.bottom - screen.top
        || (c.width == screen.right - screen.left && c.height == screen.bottom - screen.top)
    {
        return Err("Choose a smaller windowed resolution in LMU before starting.".into());
    }
    Ok((c, screen))
}

struct Output(HWND);
impl Drop for Output {
    fn drop(&mut self) {
        unsafe {
            let _ = UnregisterHotKey(self.0, 41);
            let _ = DestroyWindow(self.0);
        }
    }
}
struct Session(GraphicsCaptureSession, Direct3D11CaptureFramePool);
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.0.Close();
        let _ = self.1.Close();
    }
}

pub unsafe fn run(fast: bool) -> R<String> {
    if !GraphicsCaptureSession::IsSupported()? {
        return Err("Windows Graphics Capture unavailable.".into());
    }
    let start = Instant::now();
    let target = loop {
        if !pump() || start.elapsed() > Duration::from_secs(15) {
            return Err("No active LMU window. Nothing was captured.".into());
        }
        let fg = foreground();
        if fg.1 != 0
            && is_game(fg.1)?
            && IsWindowVisible(fg.0).as_bool()
            && !IsIconic(fg.0).as_bool()
        {
            break fg;
        }
        std::thread::sleep(Duration::from_millis(120))
    };
    let interop: IGraphicsCaptureItemInterop =
        factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
    let item: GraphicsCaptureItem = interop.CreateForWindow(target.0)?;
    let size = item.Size()?;
    let (rect, screen) = layout(target.0, size.Width, size.Height)?;
    let width = screen.right - screen.left;
    let height = screen.bottom - screen.top;
    let output = Output(CreateWindowExW(
        WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        w!("STATIC"),
        w!("GTX 10 Upscale Pack"),
        WS_POPUP,
        screen.left,
        screen.top,
        width,
        height,
        None,
        None,
        None,
        None,
    )?);
    RegisterHotKey(
        output.0,
        41,
        MOD_CONTROL | MOD_ALT | MOD_NOREPEAT,
        VK_F10.0 as u32,
    )?;
    let mut gpu = Renderer::new(output.0, width, height, rect, fast)?;
    let device = gpu.capture_device()?;
    let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(
        &device,
        DirectXPixelFormat::B8G8R8A8UIntNormalized,
        2,
        size,
    )?;
    let session = Session(pool.CreateCaptureSession(&item)?, pool);
    let _ = session.0.SetIsCursorCaptureEnabled(false);
    let (send, recv) = sync_channel(1);
    let token = session
        .1
        .FrameArrived(&TypedEventHandler::new(move |_, _| {
            let _ = send.try_send(());
            Ok(())
        }))?;
    if foreground() != target || !is_game(target.1)? {
        return Err("Focus changed. Capture cancelled.".into());
    }
    session.0.StartCapture()?;
    let mut shown = 0u64;
    let mut busy = 0u64;
    let mut skipped = 0u64;
    let mut last = Instant::now();
    while pump()
        && foreground() == target
        && IsWindowVisible(target.0).as_bool()
        && !IsIconic(target.0).as_bool()
    {
        if last.elapsed() > Duration::from_secs(4) {
            return Err(
                "No new frames. Scaling stopped. Check the game window and capture permissions."
                    .into(),
            );
        }
        match recv.recv_timeout(Duration::from_millis(9)) {
            Err(RecvTimeoutError::Timeout) => continue,
            Err(_) => break,
            Ok(_) => (),
        }
        if foreground() != target {
            break;
        }
        let Ok(mut frame) = session.1.TryGetNextFrame() else {
            continue;
        };
        if let Ok(newer) = session.1.TryGetNextFrame() {
            frame.Close()?;
            frame = newer;
            skipped += 1;
        }
        if frame.ContentSize()? != size {
            return Err("LMU window resized. Start again.".into());
        }
        last = Instant::now();
        if !gpu.draw(&frame)? {
            busy += 1
        } else {
            if shown == 0 && foreground() == target {
                SetWindowPos(
                    output.0,
                    HWND_TOPMOST,
                    screen.left,
                    screen.top,
                    width,
                    height,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE,
                )?;
            }
            shown += 1
        }
        frame.Close()?;
    }
    let _ = session.1.RemoveFrameArrived(token);
    Ok(format!(
        "Stopped. {} x {} to {} x {}.\r\nSubmitted {} frames. Skipped {} stale and {} busy frames.",
        rect.width, rect.height, width, height, shown, skipped, busy
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn game_only() {
        assert!(approved("Le Mans Ultimate.exe"));
        assert!(!approved("Game.exe"));
        assert!(!approved("Le Mans Ultimate.exe.old"));
        assert!(!approved("LMU.exe"))
    }
    #[test]
    fn bordered_window() {
        let c = RECT {
            left: 10,
            top: 40,
            right: 1610,
            bottom: 940,
        };
        let b = RECT {
            left: 9,
            top: 9,
            right: 1611,
            bottom: 941,
        };
        let result = crop(c, b, 1602, 932).unwrap();
        assert_eq!(
            (result.left, result.top, result.width, result.height),
            (1, 31, 1600, 900)
        );
        assert!(crop(c, b, 1920, 1080).is_none());
        assert_eq!(crop(c, c, 1600, 900).unwrap().left, 0);
    }
}
