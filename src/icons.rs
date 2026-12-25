//! Windows: where the icons of the desktop stand, asked from Explorer the documented way (IFolderView).
//! The scene uses it to find the free part of the desktop. Only places are read, no names.
use crate::Msg;
use std::{sync::atomic::{AtomicBool, Ordering}, time::Duration};
use tao::event_loop::EventLoopProxy;
use windows::{
    core::Interface,
    Win32::{
        Foundation::POINT,
        System::{Com::*, Variant::VARIANT},
        UI::Shell::*,
    },
};
use windows_sys::Win32::{Foundation::HWND, Graphics::Gdi::ClientToScreen, UI::WindowsAndMessaging::{FindWindowExW, IsWindowVisible}};

/// Nobody looks at the desktop, so there is no need to ask.
pub static REST: AtomicBool = AtomicBool::new(false);
const MOST: i32 = 2000;

/// Left, top, width and height of every icon with its name, in pixels of the whole desktop.
fn read() -> windows::core::Result<Vec<[i32; 4]>> {
    unsafe {
        let shell: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let (desktop, nothing, mut window) = (VARIANT::from(0i32), VARIANT::default(), 0);
        let found = shell.FindWindowSW(&desktop, &nothing, SWC_DESKTOP, &mut window, SWFO_NEEDDISPATCH)?;
        let browser: IShellBrowser = found.cast::<IServiceProvider>()?.QueryService(&SID_STopLevelBrowser)?;
        let shown = browser.QueryActiveShellView()?;
        let class: Vec<u16> = "SysListView32\0".encode_utf16().collect();
        let list = FindWindowExW(shown.GetWindow()?.0 as HWND, std::ptr::null_mut(), class.as_ptr(), std::ptr::null());
        // "Show desktop icons" is switched off
        if !list.is_null() && IsWindowVisible(list) == 0 {
            return Ok(Vec::new());
        }
        let mut corner = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        ClientToScreen(list, &mut corner);
        let view: IFolderView = shown.cast()?;
        let mut cell = POINT::default();
        view.GetSpacing(&mut cell)?;
        let mut all = Vec::new();
        for i in 0..view.ItemCount(SVGIO_ALLVIEW)?.min(MOST) {
            let item = view.Item(i)?;
            let at = view.GetItemPosition(item);
            CoTaskMemFree(Some(item as _));
            let at = at?;
            all.push([at.x + corner.x, at.y + corner.y, cell.x, cell.y]);
        }
        Ok(all)
    }
}

/// Looks every few seconds. An icon that is being moved counts once it has come to rest.
pub fn watch(to_page: EventLoopProxy<Msg>) {
    std::thread::spawn(move || {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok() };
        let (mut told, mut before) = (None, None);
        loop {
            if !REST.load(Ordering::Relaxed) {
                if let Ok(now) = read() {
                    let still = before.as_ref() == Some(&now) || told.is_none();
                    if still && told.as_ref() != Some(&now) {
                        if to_page.send_event(Msg::Icons(now.clone())).is_err() {
                            return;
                        }
                        told = Some(now.clone());
                    }
                    before = Some(now);
                }
            }
            std::thread::sleep(Duration::from_millis(2500));
        }
    });
}
