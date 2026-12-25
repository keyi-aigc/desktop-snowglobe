//! macOS: the picture is a window at desktop level, under the icons. A clear window just above the icons takes the
//! mouse, but only while the pointer is over a round place of the scene.
use crate::{Circle, Msg, State, Touch};
use objc2::{class, msg_send, runtime::AnyObject};
use objc2_foundation::NSPoint;
use std::{cell::Cell, fs, path::PathBuf, time::{Duration, Instant}};
use tao::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::{ElementState, Event, MouseButton, WindowEvent},
    event_loop::{EventLoop, EventLoopProxy, EventLoopWindowTarget},
    platform::macos::{ActivationPolicy, EventLoopExtMacOS, WindowBuilderExtMacOS, WindowExtMacOS},
    window::{Window, WindowBuilder},
};

pub const TICK_MS: u64 = 40;
const ID: &str = "io.github.desktop-snowglobe";
const DESKTOP: i32 = 2; // kCGDesktopWindowLevelKey
const ICONS: i32 = 18; // kCGDesktopIconWindowLevelKey

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowLevelForKey(key: i32) -> i32;
}

pub struct Desktop {
    window: Window,
    hand: Window,
    origin: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    scale: f64,
    circles: Vec<Circle>,
    enabled: bool,
    open: bool,
    at: Cell<(f64, f64)>,
    held: Cell<bool>,
    last: Cell<Option<Instant>>,
    ticks: u32,
}

pub fn data_dir() -> Option<PathBuf> {
    None
}

pub fn clean_up(_: bool) {}

pub fn settings_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support/DesktopSnowglobe"))
}

/// Opening an .app twice only brings the first one forward.
pub fn only_one() -> bool {
    true
}

fn level(w: &Window, level: isize, through: bool) {
    let w = w.ns_window() as *mut AnyObject;
    // on every space, stays put in Mission Control, not in the window cycle
    let behaviour: usize = 1 | 1 << 4 | 1 << 6;
    unsafe {
        let _: () = msg_send![w, setLevel: level];
        let _: () = msg_send![w, setCollectionBehavior: behaviour];
        let _: () = msg_send![w, setIgnoresMouseEvents: through];
    }
}

impl Desktop {
    pub fn new(event_loop: &mut EventLoop<Msg>) -> Desktop {
        event_loop.set_activation_policy(ActivationPolicy::Accessory); // no icon in the Dock
        let monitor = event_loop.primary_monitor().or_else(|| event_loop.available_monitors().next()).expect("no monitor");
        let (origin, size) = (monitor.position(), monitor.size());
        let make = |clear: bool| {
            WindowBuilder::new()
                .with_title("Desktop Snowglobe")
                .with_decorations(false)
                .with_resizable(false)
                .with_has_shadow(false)
                .with_transparent(clear)
                .with_visible(false)
                .with_focused(false)
                .with_position(origin)
                .with_inner_size(size)
                .build(event_loop)
                .expect("window")
        };
        let (window, hand) = (make(false), make(true));
        Desktop {
            window,
            hand,
            origin,
            size,
            scale: monitor.scale_factor(),
            circles: Vec::new(),
            enabled: true,
            open: false,
            at: Cell::new((0., 0.)),
            held: Cell::new(false),
            last: Cell::new(None),
            ticks: 0,
        }
    }

    pub fn window(&self) -> &Window {
        &self.window
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn area(&self) -> [i32; 4] {
        [self.origin.x, self.origin.y, self.size.width as i32, self.size.height as i32]
    }

    /// macOS tells nobody where the icons are without asking the user for more rights. It lines them up at the right edge,
    /// so one column there counts as taken.
    pub fn usual_icons(&self) -> Vec<[i32; 4]> {
        let (w, h) = (self.size.width as f64 / self.scale, self.size.height as f64 / self.scale);
        vec![[w as i32 - 110, 0, 110, h as i32]]
    }

    pub fn show(&mut self, _: &EventLoopWindowTarget<Msg>) {
        let (back, icons) = unsafe { (CGWindowLevelForKey(DESKTOP), CGWindowLevelForKey(ICONS)) };
        level(&self.window, back as isize, true);
        level(&self.hand, icons as isize + 1, true);
        for w in [&self.window, &self.hand] {
            w.set_outer_position(self.origin);
            w.set_inner_size(self.size);
            // orderFrontRegardless shows a window without making the program active
            let _: () = unsafe { msg_send![w.ns_window() as *mut AnyObject, orderFrontRegardless] };
        }
    }

    pub fn touch_from(&self, event: &Event<Msg>) -> Option<Touch> {
        let Event::WindowEvent { window_id, event, .. } = event else { return None };
        if *window_id != self.hand.id() {
            return None;
        }
        let (x, y) = self.at.get();
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.at.set((position.x, position.y));
                Some(Touch::Move(position.x, position.y))
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                self.held.set(true);
                let now = Instant::now();
                let twice = self.last.replace(Some(now)).is_some_and(|t| now - t < Duration::from_millis(350));
                Some(if twice { Touch::Double(x, y) } else { Touch::Down(x, y) })
            }
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } => {
                self.held.set(false);
                Some(Touch::Up(x, y))
            }
            _ => None,
        }
    }

    pub fn set_circles(&mut self, c: Vec<Circle>) {
        self.circles = c;
    }

    pub fn set_enabled(&mut self, on: bool) {
        self.enabled = on;
    }

    /// Opens the clear window to the mouse over a round place.
    pub fn tick(&mut self) -> State {
        self.ticks = self.ticks.wrapping_add(1);
        if self.ticks.is_multiple_of(50) {
            if let Some(m) = self.window.primary_monitor() {
                if m.size() != self.size || m.position() != self.origin || m.scale_factor() != self.scale {
                    return State::Changed;
                }
            }
        }
        unsafe {
            let hand = self.hand.ns_window() as *mut AnyObject;
            if !self.held.get() {
                let p: NSPoint = msg_send![class!(NSEvent), mouseLocation];
                let p: NSPoint = msg_send![hand, convertPointFromScreen: p];
                let (x, y) = (p.x, self.size.height as f64 / self.scale - p.y);
                let over = self.enabled && self.circles.iter().any(|c| (x - c[0]).hypot(y - c[1]) <= c[2]);
                if over != self.open {
                    self.open = over;
                    let _: () = msg_send![hand, setIgnoresMouseEvents: !over];
                }
            }
            let seen: usize = msg_send![self.window.ns_window() as *mut AnyObject, occlusionState];
            if seen & (1 << 1) == 0 {
                State::Covered
            } else {
                State::Seen
            }
        }
    }

    pub fn close(&mut self) {
        self.hand.set_visible(false);
        self.window.set_visible(false);
    }
}

pub fn watch_icons(_: EventLoopProxy<Msg>) {}

pub fn rest(_: bool) {}

fn agent() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(format!("Library/LaunchAgents/{ID}.plist")))
}

pub fn opens_at_login() -> bool {
    agent().is_some_and(|p| p.exists())
}

pub fn open_at_login(on: bool) {
    let (Some(path), Ok(exe)) = (agent(), std::env::current_exe()) else { return };
    if !on {
        fs::remove_file(path).ok();
        return;
    }
    let exe = exe.display().to_string().replace('&', "&amp;").replace('<', "&lt;");
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).ok();
    }
    fs::write(
        path,
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>{ID}</string><key>ProgramArguments</key><array><string>{exe}</string></array><key>RunAtLoad</key><true/></dict></plist>\n"
        ),
    )
    .ok();
}
