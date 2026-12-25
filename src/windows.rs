//! Windows: the picture sits between the wallpaper and the icons. A nearly invisible round window above the icons
//! takes the mouse, so that grabbing the globe never draws Explorer's selection box.
use crate::{Circle, Msg, State, Touch};
use std::{cell::RefCell, path::PathBuf, ptr::null, ptr::null_mut, time::Duration};
use tao::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::Event,
    event_loop::{EventLoop, EventLoopProxy, EventLoopWindowTarget},
    platform::windows::{WindowBuilderExtWindows, WindowExtWindows},
    window::{Window, WindowBuilder},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::CreateMutexW},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub const TICK_MS: u64 = 700;
const NAME: &str = "DesktopSnowglobe";

thread_local! {
    static HAND: RefCell<Option<Hand>> = const { RefCell::new(None) };
}
struct Hand {
    proxy: EventLoopProxy<Msg>,
    held: bool,
    /// how far the mouse went since the button came down
    from: (i32, i32),
    moved: bool,
    twice: bool,
    /// Explorer's list of icons
    icons: HWND,
    /// top left corner of the touch window on the monitor
    x: i32,
    y: i32,
}

pub struct Desktop {
    window: Window,
    progman: HWND,
    /// the window that holds the icons
    icons: HWND,
    touch: HWND,
    /// the icon layer, when it lies next to our picture inside Progman
    list: HWND,
    area: RECT,
    scale: f64,
    circles: Vec<Circle>,
    enabled: bool,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// For tests in a debug build: SNOWGLOBE_TRY=1 runs beside a finished copy, in a window out of sight.
fn trying() -> bool {
    cfg!(debug_assertions) && std::env::var_os("SNOWGLOBE_TRY").is_some()
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(if trying() { "DesktopSnowglobe-try" } else { NAME }))
}

/// Removes spare browser folders of earlier runs, unless this run needs one itself.
pub fn clean_up(spare_in_use: bool) {
    let Some(files) = data_dir().filter(|_| !spare_in_use).and_then(|d| std::fs::read_dir(d).ok()) else { return };
    for f in files.flatten() {
        if f.file_name().to_string_lossy().starts_with("spare-") {
            std::fs::remove_dir_all(f.path()).ok();
        }
    }
}

pub fn settings_dir() -> Option<PathBuf> {
    data_dir()
}

/// False when the program already runs. After Explorer restarts, the new copy waits for the old one to leave.
pub fn only_one() -> bool {
    if trying() {
        return true;
    }
    let name = wide("Local\\DesktopSnowglobe");
    for _ in 0..40 {
        let again = unsafe {
            let m = CreateMutexW(null(), 0, name.as_ptr());
            let again = GetLastError() == ERROR_ALREADY_EXISTS;
            if again {
                CloseHandle(m);
            }
            again
        };
        if !again {
            return true;
        }
        if !std::env::args().any(|a| a == "--again") {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    false
}

unsafe fn child(parent: HWND, class: &str) -> HWND {
    FindWindowExW(parent, null_mut(), wide(class).as_ptr(), null())
}

unsafe extern "system" fn find_icons(w: HWND, out: LPARAM) -> BOOL {
    if child(w, "SHELLDLL_DefView").is_null() {
        return 1;
    }
    *(out as *mut HWND) = w;
    0
}

impl Desktop {
    pub fn new(event_loop: &mut EventLoop<Msg>) -> Desktop {
        let monitor = event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next()).expect("no monitor");
        let (p, s) = (monitor.position(), monitor.size());
        let window = WindowBuilder::new()
            .with_title(NAME)
            .with_decorations(false)
            .with_undecorated_shadow(false)
            .with_resizable(false)
            .with_skip_taskbar(true)
            .with_visible(false)
            .with_focused(false)
            .with_position(PhysicalPosition::new(p.x, p.y))
            .with_inner_size(PhysicalSize::new(s.width, s.height))
            .build(event_loop)
            .expect("window");
        let proxy = event_loop.create_proxy();
        HAND.with(|h| *h.borrow_mut() = Some(Hand { proxy, held: false, from: (0, 0), moved: false, twice: false, icons: null_mut(), x: 0, y: 0 }));
        Desktop {
            window,
            progman: null_mut(),
            icons: null_mut(),
            touch: null_mut(),
            list: null_mut(),
            area: RECT { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 },
            scale: monitor.scale_factor(),
            circles: Vec::new(),
            enabled: true,
        }
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Left, top, width and height of the monitor.
    pub fn area(&self) -> [i32; 4] {
        let a = self.area;
        [a.left, a.top, a.right - a.left, a.bottom - a.top]
    }

    /// Nothing to go by until Explorer has answered: a moment later the real places arrive.
    pub fn usual_icons(&self) -> Vec<[i32; 4]> {
        Vec::new()
    }

    pub fn touch_from(&self, _: &Event<Msg>) -> Option<Touch> {
        None
    }

    pub fn show(&mut self, _: &EventLoopWindowTarget<Msg>) {
        if trying() {
            self.window.set_outer_position(PhysicalPosition::new(-9000, 0));
            self.window.set_visible(true);
            return;
        }
        unsafe {
            // after signing in, Explorer may need a moment
            for _ in 0..60 {
                self.progman = FindWindowW(wide("Progman").as_ptr(), null());
                if !self.progman.is_null() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            let view = self.window.hwnd() as HWND;
            let mut r = 0usize;
            SendMessageTimeoutW(self.progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut r);

            let style = GetWindowLongPtrW(view, GWL_STYLE) & !((WS_POPUP | WS_CAPTION | WS_THICKFRAME | WS_SYSMENU) as isize);
            SetWindowLongPtrW(view, GWL_STYLE, style | (WS_CHILD | WS_CLIPCHILDREN) as isize);
            let ex = GetWindowLongPtrW(view, GWL_EXSTYLE) & !(WS_EX_APPWINDOW as isize);
            // since Windows 11 24H2 everything lives inside Progman: icons, our picture, wallpaper
            let raised = GetWindowLongPtrW(self.progman, GWL_EXSTYLE) & WS_EX_NOREDIRECTIONBITMAP as isize != 0;
            if raised {
                SetWindowLongPtrW(view, GWL_EXSTYLE, ex | (WS_EX_LAYERED | WS_EX_NOACTIVATE) as isize);
                SetLayeredWindowAttributes(view, 0, 255, LWA_ALPHA);
                SetParent(view, self.progman);
                self.icons = self.progman;
                self.list = child(self.progman, "SHELLDLL_DefView");
                self.place(view, if self.list.is_null() { HWND_TOP } else { self.list });
            } else {
                SetWindowLongPtrW(view, GWL_EXSTYLE, ex | WS_EX_NOACTIVATE as isize);
                let mut icons: HWND = null_mut();
                EnumWindows(Some(find_icons), &mut icons as *mut HWND as LPARAM);
                self.icons = if icons.is_null() { self.progman } else { icons };
                let back = FindWindowExW(null_mut(), self.icons, wide("WorkerW").as_ptr(), null());
                SetParent(view, if back.is_null() { self.progman } else { back });
                self.place(view, HWND_BOTTOM);
            }
            self.make_touch();
        }
        self.window.set_visible(true);
        unsafe { self.keep_order() };
        self.update_touch();
    }

    /// From top to bottom: touch window, icons, our picture, wallpaper. Explorer sometimes shuffles them.
    unsafe fn keep_order(&self) {
        const STAY: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let view = self.window.hwnd() as HWND;
        if !self.list.is_null() && GetWindow(self.list, GW_HWNDNEXT) != view {
            SetWindowPos(view, self.list, 0, 0, 0, 0, STAY);
        }
        if IsWindowVisible(self.touch) != 0 && !GetWindow(self.touch, GW_HWNDPREV).is_null() {
            SetWindowPos(self.touch, HWND_TOP, 0, 0, 0, 0, STAY);
        }
    }

    /// Fill the monitor. Children count from the corner of their parent.
    unsafe fn place(&self, w: HWND, after: HWND) {
        let a = self.area;
        let mut p = POINT { x: a.left, y: a.top };
        ScreenToClient(GetParent(w), &mut p);
        SetWindowPos(w, after, p.x, p.y, a.right - a.left, a.bottom - a.top, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }

    unsafe fn make_touch(&mut self) {
        let (class, module) = (wide("SnowglobeTouch"), GetModuleHandleW(null()));
        let c = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(on_touch),
            hInstance: module,
            hCursor: LoadCursorW(null_mut(), IDC_HAND),
            hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH,
            lpszClassName: class.as_ptr(),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hIcon: null_mut(),
            lpszMenuName: null(),
        };
        RegisterClassW(&c);
        self.touch = CreateWindowExW(WS_EX_LAYERED | WS_EX_NOACTIVATE, class.as_ptr(), class.as_ptr(), WS_CHILD, 0, 0, 1, 1, self.icons, null_mut(), module, null());
        if !self.touch.is_null() {
            SetLayeredWindowAttributes(self.touch, 0, 1, LWA_ALPHA);
        }
        let list = child(child(self.icons, "SHELLDLL_DefView"), "SysListView32");
        HAND.with(|h| h.borrow_mut().as_mut().map(|h| h.icons = list));
    }

    pub fn set_circles(&mut self, c: Vec<Circle>) {
        if c != self.circles {
            self.circles = c;
            self.update_touch();
        }
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
        self.update_touch();
    }

    fn update_touch(&mut self) {
        if self.touch.is_null() {
            return;
        }
        let k = self.scale;
        let c: Vec<[i32; 4]> = self.circles.iter().map(|c| [(c[0] - c[2]) * k, (c[1] - c[2]) * k, (c[0] + c[2]) * k, (c[1] + c[2]) * k].map(|v| v.round() as i32)).collect();
        unsafe {
            if c.is_empty() || !self.enabled {
                ShowWindow(self.touch, SW_HIDE);
                return;
            }
            let (x, y) = (c.iter().map(|c| c[0]).min().unwrap(), c.iter().map(|c| c[1]).min().unwrap());
            let (r, b) = (c.iter().map(|c| c[2]).max().unwrap(), c.iter().map(|c| c[3]).max().unwrap());
            let shape = CreateRectRgn(0, 0, 0, 0);
            for c in &c {
                let one = CreateEllipticRgn(c[0] - x, c[1] - y, c[2] - x, c[3] - y);
                CombineRgn(shape, shape, one, RGN_OR);
                DeleteObject(one);
            }
            SetWindowRgn(self.touch, shape, 0); // the window owns the region now
            HAND.with(|h| {
                if let Some(h) = h.borrow_mut().as_mut() {
                    (h.x, h.y) = (x, y);
                }
            });
            let mut p = POINT { x: self.area.left + x, y: self.area.top + y };
            ScreenToClient(self.icons, &mut p);
            SetWindowPos(self.touch, HWND_TOP, p.x, p.y, r - x, b - y, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        }
    }

    pub fn tick(&mut self) -> State {
        unsafe {
            if self.progman.is_null() {
                return State::Seen;
            }
            if IsWindow(self.window.hwnd() as HWND) == 0 || IsWindow(self.progman) == 0 {
                return State::Changed; // Explorer went away and took our windows with it
            }
            self.keep_order();
            if cfg!(debug_assertions) && std::env::var_os("SNOWGLOBE_AWAKE").is_some() {
                return State::Seen;
            }
            if self.covered() {
                return State::Covered;
            }
            // a full screen game may change the size for a while, so this is only asked with the desktop in view
            match self.window.primary_monitor() {
                Some(m) if (m.size().width as i32, m.size().height as i32) != (self.area.right - self.area.left, self.area.bottom - self.area.top) || m.scale_factor() != self.scale => State::Changed,
                _ => State::Seen,
            }
        }
    }

    /// True while a window covers the whole monitor and drawing would be wasted.
    unsafe fn covered(&self) -> bool {
        let front = GetForegroundWindow();
        if front.is_null() || front == self.progman || front == self.icons || IsWindowVisible(front) == 0 {
            return false;
        }
        let mut name = [0u16; 32];
        let n = GetClassNameW(front, name.as_mut_ptr(), 32).max(0) as usize;
        if matches!(String::from_utf16_lossy(&name[..n]).as_str(), "WorkerW" | "Progman" | "Shell_TrayWnd" | "XamlExplorerHostIslandWindow") {
            return false;
        }
        let (a, mut r) = (self.area, RECT { left: 0, top: 0, right: 0, bottom: 0 });
        GetWindowRect(front, &mut r);
        let same = r.left < a.right && r.right > a.left && r.top < a.bottom && r.bottom > a.top;
        same && (IsZoomed(front) != 0 || (r.left <= a.left && r.top <= a.top && r.right >= a.right && r.bottom >= a.bottom))
    }

    pub fn close(&mut self) {
        unsafe {
            if IsWindow(self.touch) != 0 {
                DestroyWindow(self.touch);
            }
            ShowWindow(self.window.hwnd() as HWND, SW_HIDE);
        }
    }
}

/// A plain click, not a drag, also goes to the icon that may lie under the mouse.
unsafe fn click_icon(touch: HWND, at: LPARAM, messages: &[u32]) {
    let icons = HAND.with(|h| h.borrow().as_ref().map_or(null_mut(), |h| h.icons));
    if icons.is_null() {
        return;
    }
    let mut p = POINT { x: (at & 0xffff) as i16 as i32, y: (at >> 16 & 0xffff) as i16 as i32 };
    ClientToScreen(touch, &mut p);
    ScreenToClient(icons, &mut p);
    let at = ((p.y as u32) << 16 | p.x as u32 & 0xffff) as i32 as LPARAM;
    for &m in messages {
        let down = match m {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => 1,
            WM_RBUTTONDOWN => 2,
            _ => 0,
        };
        PostMessageW(icons, m, down, at);
    }
}

unsafe extern "system" fn on_touch(w: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = |h: &Hand| (((lp & 0xffff) as i16 as i32 + h.x) as f64, ((lp >> 16 & 0xffff) as i16 as i32 + h.y) as f64);
    let tell = |f: &dyn Fn(&mut Hand) -> Option<Touch>| {
        HAND.with(|h| {
            if let Some(h) = h.borrow_mut().as_mut() {
                if let Some(t) = f(h) {
                    h.proxy.send_event(Msg::Touch(t)).ok();
                }
            }
        })
    };
    match m {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            SetCapture(w);
            tell(&|h| {
                h.held = true;
                let (x, y) = at(h);
                (h.from, h.moved, h.twice) = ((x as i32, y as i32), false, m == WM_LBUTTONDBLCLK);
                if h.twice {
                    h.proxy.send_event(Msg::Touch(Touch::Double(x, y))).ok();
                }
                Some(Touch::Down(x, y))
            });
        }
        WM_MOUSEMOVE => tell(&|h| {
            let (x, y) = at(h);
            h.moved |= (x as i32 - h.from.0).abs() + (y as i32 - h.from.1).abs() > 8;
            Some(Touch::Move(x, y))
        }),
        WM_LBUTTONUP | WM_CAPTURECHANGED => {
            let mut p = POINT { x: 0, y: 0 };
            GetCursorPos(&mut p);
            ScreenToClient(w, &mut p);
            let (mut was, mut click, mut twice) = (false, false, false);
            HAND.with(|h| {
                if let Some(h) = h.borrow_mut().as_mut() {
                    was = std::mem::take(&mut h.held);
                    (click, twice) = (!h.moved, h.twice);
                    if was {
                        h.proxy.send_event(Msg::Touch(Touch::Up((p.x + h.x) as f64, (p.y + h.y) as f64))).ok();
                    }
                }
            });
            if was && m == WM_LBUTTONUP {
                ReleaseCapture();
                if click {
                    click_icon(w, lp, &[if twice { WM_LBUTTONDBLCLK } else { WM_LBUTTONDOWN }, WM_LBUTTONUP]);
                }
            }
        }
        WM_RBUTTONUP => click_icon(w, lp, &[WM_RBUTTONDOWN, WM_RBUTTONUP]),
        _ => return DefWindowProcW(w, m, wp, lp),
    }
    0
}

pub fn watch_icons(to_page: EventLoopProxy<Msg>) {
    crate::icons::watch(to_page);
}

pub fn rest(on: bool) {
    crate::icons::REST.store(on, std::sync::atomic::Ordering::Relaxed);
}

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

pub fn opens_at_login() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == ERROR_SUCCESS }
}

pub fn open_at_login(on: bool) {
    let Ok(exe) = std::env::current_exe() else { return };
    let line = wide(&format!("\"{}\"", exe.display()));
    unsafe {
        if on {
            RegSetKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr(), REG_SZ, line.as_ptr().cast(), (line.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(RUN).as_ptr(), wide(NAME).as_ptr());
        }
    }
}
