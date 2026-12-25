#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! A web scene as a live desktop: drawn under the icons, with round places that can be grabbed.
mod character;
#[cfg(windows)]
mod icons;
mod pack;
mod settings;
#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(target_os = "macos", path = "macos.rs")]
mod platform;

use platform::Desktop;
use std::{borrow::Cow, sync::Arc, time::{Duration, Instant}};
use tao::{
    event::{Event, StartCause},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    window::Window,
};
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    Icon, TrayIconBuilder,
};
use wry::{http::Response, WebContext, WebView, WebViewBuilder};

/// Pixels of the monitor, from its top left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Down(f64, f64),
    Move(f64, f64),
    Up(f64, f64),
    Double(f64, f64),
}

#[derive(Debug)]
pub enum Msg {
    Touch(Touch),
    Page(String),
    /// where the icons are: left, top, width, height in pixels of the whole desktop
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Icons(Vec<[i32; 4]>),
    Menu(String),
    Tick,
}

/// What the once-in-a-while look at the desktop found.
#[derive(Clone, Copy, PartialEq)]
pub enum State {
    Seen,
    Covered,
    /// the screen has another size now, or the desktop was taken down and put up again
    Changed,
}

/// A round place that can be touched: x, y, radius in CSS pixels.
pub type Circle = [f64; 3];

fn circles(text: &str) -> Vec<Circle> {
    text.split(';')
        .filter_map(|c| {
            let v: Vec<f64> = c.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            let c: Circle = v.try_into().ok()?;
            (c.iter().all(|n| n.is_finite() && n.abs() < 1e5) && c[2] > 0.).then_some(c)
        })
        .take(16)
        .collect()
}

fn open(context: &mut WebContext, window: &Window, scene: Arc<pack::Scene>, to_page: EventLoopProxy<Msg>) -> wry::Result<WebView> {
    let builder = WebViewBuilder::new_with_web_context(context);
    // for tests, see SNOWGLOBE_TRY in windows.rs
    #[cfg(all(windows, debug_assertions))]
    let builder = match std::env::var("SNOWGLOBE_ARGS") {
        Ok(a) => wry::WebViewBuilderExtWindows::with_additional_browser_args(builder, a),
        _ => builder,
    };
    builder
        .with_custom_protocol("globe".into(), move |_, request| {
            let path = request.uri().path().to_string();
            let (file, kind) = if path == "/character" {
                let picture = character::read();
                let kind = character::mime(picture.as_deref().unwrap_or_default());
                (picture.map(Cow::Owned), kind)
            } else {
                (scene.get(&path), pack::mime(&path))
            };
            let (code, body) = match file {
                Some(b) => (200, b),
                None => (404, Cow::Borrowed(&b"not found"[..])),
            };
            Response::builder().status(code).header("Content-Type", kind).header("Cache-Control", "no-store").body(body).unwrap()
        })
        .with_initialization_script(include_str!("bridge.js"))
        .with_ipc_handler(move |m| {
            to_page.send_event(Msg::Page(m.body().clone())).ok();
        })
        // a scene shows its own files and nothing else
        .with_navigation_handler(|url| url.starts_with("globe://localhost") || url.starts_with("http://globe.localhost"))
        .with_autoplay(true)
        .with_focused(false)
        .with_devtools(cfg!(debug_assertions))
        .with_url("globe://localhost/")
        .build(window)
}

fn main() {
    if !platform::only_one() {
        return;
    }
    let mut event_loop = EventLoopBuilder::<Msg>::with_user_event().build();
    let mut desktop = Desktop::new(&mut event_loop);

    let scene = Arc::new(pack::Scene::find());
    // An old browser process that was cut off may still hold its folder: wait a moment, then use another folder.
    let mut context = WebContext::new(platform::data_dir());
    let mut tries = 0;
    let view = loop {
        match open(&mut context, desktop.window(), scene.clone(), event_loop.create_proxy()) {
            Ok(v) => break v,
            Err(e) if tries == 20 => panic!("the web view could not start: {e}"),
            Err(_) => std::thread::sleep(Duration::from_millis(400)),
        }
        tries += 1;
        if tries == 10 {
            context = WebContext::new(platform::data_dir().map(|d| d.join(format!("spare-{}", std::process::id()))));
        }
    };
    platform::clean_up(tries >= 10);
    let mut view = Some(view);

    let mut saved = settings::Settings::load();
    desktop.set_enabled(saved.play);
    let sound = CheckMenuItem::with_id("sound", "声音  Sound", true, saved.sound, None);
    let play = CheckMenuItem::with_id("play", "可以拖动  Can be grabbed", true, saved.play, None);
    let places = [("auto", "自动避开图标  Automatic"), ("left", "左  Left"), ("center", "中  Middle"), ("right", "右  Right")].map(|(id, name)| CheckMenuItem::with_id(id, name, true, saved.place == id, None));
    let place = Submenu::with_items("位置  Position", true, &[&places[0], &places[1], &places[2], &places[3]]).expect("menu");
    let login = CheckMenuItem::with_id("login", "开机自动打开  Open at login", true, platform::opens_at_login(), None);
    let menu = Menu::new();
    menu.append_items(&[&place, &sound, &play, &login, &MenuItem::with_id("character", "换掉萝卜卜…  Change Luobobu…", true, None), &PredefinedMenuItem::separator(), &MenuItem::with_id("quit", "退出  Quit", true, None)])
        .expect("menu");
    let to_menu = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |e: MenuEvent| {
        to_menu.send_event(Msg::Menu(e.id.0.clone())).ok();
    })));
    let clock = event_loop.create_proxy();
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(platform::TICK_MS));
        if clock.send_event(Msg::Tick).is_err() {
            return;
        }
    });

    let mut tray = None;
    let mut paused = false;
    let mut taken = desktop.usual_icons();
    platform::watch_icons(event_loop.create_proxy());
    let (mut figure, mut looked) = (0, Instant::now());
    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        let run = |js: String| {
            if let Some(v) = &view {
                v.evaluate_script(&js).ok();
            }
        };
        if let Some(t) = desktop.touch_from(&event) {
            pass(&run, t, desktop.scale());
        }
        match event {
            Event::NewEvents(StartCause::Init) => {
                let icon = Icon::from_rgba(include_bytes!("../assets/tray.rgba").to_vec(), 64, 64).expect("icon");
                tray = TrayIconBuilder::new().with_menu(Box::new(menu.clone())).with_icon(icon).with_tooltip("水晶球桌面  Desktop Snowglobe").build().ok();
                desktop.show(target);
            }
            Event::UserEvent(Msg::Touch(t)) => pass(&run, t, desktop.scale()),
            Event::UserEvent(Msg::Page(text)) => {
                if let Some(list) = text.strip_prefix("region ") {
                    desktop.set_circles(circles(list));
                } else if text == "ready" {
                    figure = character::stamp();
                    run(format!("__desktop.icons({taken:?});__desktop.place('{}');__desktop.sound({});__desktop.character({figure})", saved.place, saved.sound));
                }
            }
            Event::UserEvent(Msg::Icons(list)) => {
                taken = on_monitor(&list, desktop.area(), desktop.scale());
                run(format!("window.__desktop&&__desktop.icons({taken:?})"));
            }
            Event::UserEvent(Msg::Menu(id)) => match id.as_str() {
                "sound" => {
                    saved.sound = sound.is_checked();
                    saved.store();
                    run(format!("__desktop.sound({})", saved.sound));
                }
                "play" => {
                    saved.play = play.is_checked();
                    saved.store();
                    desktop.set_enabled(saved.play);
                }
                "auto" | "left" | "center" | "right" => {
                    places.iter().for_each(|p| p.set_checked(p.id().0 == id));
                    saved.place = id;
                    saved.store();
                    run(format!("__desktop.place('{}')", saved.place));
                }
                "login" => {
                    platform::open_at_login(login.is_checked());
                    login.set_checked(platform::opens_at_login());
                }
                "character" => character::show_folder(),
                "quit" => {
                    tray = None;
                    desktop.close();
                    view = None;
                    *flow = ControlFlow::Exit;
                }
                _ => {}
            },
            Event::UserEvent(Msg::Tick) => {
                let state = desktop.tick();
                if state == State::Changed {
                    tray = None;
                    desktop.close();
                    view = None; // closes its browser process properly
                    if let Ok(exe) = std::env::current_exe() {
                        std::process::Command::new(exe).arg("--again").spawn().ok();
                    }
                    *flow = ControlFlow::Exit;
                    return;
                }
                let covered = state == State::Covered;
                if covered != paused {
                    paused = covered;
                    platform::rest(covered);
                    run(format!("__desktop.pause({covered})"));
                }
                if looked.elapsed() > Duration::from_secs(1) {
                    looked = Instant::now();
                    let now = character::stamp();
                    if now != figure {
                        figure = now;
                        run(format!("__desktop.character({now})"));
                    }
                }
            }
            _ => {}
        }
        let _ = &tray;
    });
}

/// The icons that lie on our monitor, in CSS pixels from its corner. `area` is left, top, width, height.
fn on_monitor(list: &[[i32; 4]], area: [i32; 4], scale: f64) -> Vec<[i32; 4]> {
    list.iter()
        .map(|i| [i[0] - area[0], i[1] - area[1], i[2], i[3]])
        .filter(|i| i[0] + i[2] > 0 && i[1] + i[3] > 0 && i[0] < area[2] && i[1] < area[3])
        .map(|i| i.map(|v| (v as f64 / scale).round() as i32))
        .collect()
}

fn pass(run: &impl Fn(String), t: Touch, scale: f64) {
    let (name, x, y) = match t {
        Touch::Down(x, y) => ("down", x, y),
        Touch::Move(x, y) => ("move", x, y),
        Touch::Up(x, y) => ("up", x, y),
        Touch::Double(x, y) => ("double", x, y),
    };
    run(format!("window.__desktop&&__desktop.{name}({:.1},{:.1})", x / scale, y / scale));
}

#[cfg(test)]
mod tests {
    use super::{circles, on_monitor};

    #[test]
    fn icons_of_other_monitors_do_not_count() {
        let list = [[0, 0, 100, 150], [-300, 40, 100, 150], [3850, 10, 100, 150], [1900, 300, 100, 150]];
        assert_eq!(on_monitor(&list, [0, 0, 3840, 2160], 2.), vec![[0, 0, 50, 75], [950, 150, 50, 75]]);
        assert_eq!(on_monitor(&list, [3840, 0, 1920, 1080], 1.), vec![[10, 10, 100, 150]]);
    }

    #[test]
    fn regions_are_read_and_junk_is_dropped() {
        assert_eq!(circles("10,20,30;1,2,3"), vec![[10., 20., 30.], [1., 2., 3.]]);
        assert_eq!(circles("10,20;a,b,c;1,2,0;1,2,NaN;5,6,7"), vec![[5., 6., 7.]]);
        assert!(circles("").is_empty());
    }
}
