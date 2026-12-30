//! Opt-in process-tree measurements. The script starts a fresh optimized
//! process per case. No startup links, desktop files or user profiles are used.
use super::*;
use crate::launch::Mode;
use std::{io::Write, ptr::null_mut};
use tempfile::tempdir;
use windows_sys::Win32::{
    System::Ole::{OleInitialize, OleUninitialize},
    UI::WindowsAndMessaging::{
        GWL_EXSTYLE, GetSystemMetrics, GetWindowLongPtrW, IsWindowVisible, PostMessageW, SM_CXSCREEN,
        SM_CYSCREEN, SetWindowLongPtrW, WM_CLOSE, WS_EX_TRANSPARENT,
    },
};

struct Sta;
impl Drop for Sta {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Scenario {
    Pet,
    Wallpaper,
    Both,
    Groups,
    Panel,
    House,
    Closed,
    Native,
    NativeFull,
}

fn run(mode: Scenario) -> Result<()> {
    let pet = matches!(mode, Scenario::Pet | Scenario::Both);
    use crate::house::benchmark;
    let wall = matches!(
        mode,
        Scenario::Wallpaper | Scenario::Both | Scenario::Groups | Scenario::Panel
    );
    let gpui_wall = matches!(mode, Scenario::Native | Scenario::NativeFull);
    let with_panel = matches!(mode, Scenario::Panel | Scenario::House | Scenario::Closed);
    let organizer = mode == Scenario::Groups;
    ensure!(
        unsafe { OleInitialize(null_mut()) } >= 0,
        "OLE initialization failed"
    );
    let _sta = Sta;
    let folder = tempdir()?;
    let profile = format!("Measure-{}", std::process::id());
    let desktop = Desktop::start(&profile, Mode::Autostart)?.context("measurement profile busy")?;
    // A temporary test instance must not accept desktop commands or get in
    // the way of a real session while the recording is in progress.
    desktop.hide_tray();
    for hwnd in [desktop.main.hwnd, desktop.tip.hwnd] {
        unsafe {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_TRANSPARENT as isize);
            ensure!(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_TRANSPARENT as isize != 0);
        }
    }
    let _host = crate::wallpaper::fixture::isolate()?;
    let mut app = App::open(folder.path().to_owned(), desktop, false)?;
    app.vault.prefs.wallpaper.enabled = wall;
    if wall {
        let files = folder.path().join("shortcuts");
        std::fs::create_dir(&files)?;
        if organizer {
            for i in 1..=25 {
                std::fs::write(files.join(format!("Sample {i}.txt")), b"")?;
            }
        }
        app.wallpaper = crate::wallpaper::Wallpaper::isolated(files);
    }
    app.vault.prefs.ai = false;
    app.vault.prefs.play.quiet = false;
    app.pet.soul.senses.prefs.quiet = false;
    app.visible(pet);
    if with_panel {
        app.open_page("home")?;
    }
    if wall {
        app.set_wallpaper(crate::wallpaper::Options {
            enabled: true,
            follow: false,
            theme: "sea-train".into(),
            target: crate::wallpaper::Target::Primary,
            pause_battery: false,
            pause_busy: false,
            pause_covered: false,
            organizer,
            ..Default::default()
        })?;
    }
    let screen = unsafe { [GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)] };
    let resolution = if mode == Scenario::NativeFull {
        screen
    } else {
        benchmark::standard_size(screen, native::dpi(app.desktop.main.hwnd))
    };
    let prototype = gpui_wall
        .then(|| benchmark::Renderer::start(resolution, app.wallpaper.air().clone()))
        .transpose()?;
    let started = Instant::now();
    loop {
        ensure!(
            started.elapsed() < Duration::from_secs(30),
            "desktop did not become ready"
        );
        ensure!(native::process(), "message loop closed");
        for e in native::drain() {
            app.event(e)?;
        }
        app.tick()?;
        let status = json!(app.wallpaper.status());
        ensure!(status["mode"] != "error", "wallpaper error: {status}");
        if (unsafe { IsWindowVisible(app.desktop.main.hwnd) } != 0) == pet
            && (!with_panel || app.panel.as_ref().is_some_and(|panel| panel.ready))
            && status["mode"] == if wall { "playing" } else { "off" }
        {
            break;
        }
    }
    if mode == Scenario::Closed {
        let hwnd = app.panel.as_ref().unwrap().hwnd();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            ensure!(native::process());
            for ev in native::drain() {
                app.event(ev)?;
            }
            app.tick()?;
        }
        unsafe {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        while app.panel.is_some()
            || unsafe { windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(hwnd) } != 0
        {
            ensure!(
                start.elapsed() < Duration::from_secs(14) && native::process(),
                "control window did not release"
            );
            for ev in native::drain() {
                app.event(ev)?;
            }
            app.tick()?;
        }
    }
    let with_panel = with_panel && mode != Scenario::Closed;
    let area = native::work_area(0, 0);
    let hwnd = app.desktop.main.hwnd as usize;
    let render = if let Some(scene) = &prototype {
        let mut sample = scene.metrics()?;
        while sample["frames"].as_u64().unwrap_or(0) < 2 {
            ensure!(
                started.elapsed() < Duration::from_secs(30) && native::process(),
                "scene did not start"
            );
            app.tick()?;
            sample = scene.metrics()?;
        }
        ensure!(
            sample["pixels"] == json!(resolution),
            "unexpected render resolution {sample}"
        );
        sample
    } else {
        app.wallpaper.metrics()?
    };
    let shared = app.panel.as_ref().map(|_| false);
    let info = json!({"shared":shared,"panel":if with_panel {"gpui"} else {"off"},"render":render,"offscreen":true,"pid":std::process::id(),"hwnd":hwnd,"pet":pet,"wall":wall||gpui_wall,"webview":wall && render["renderer"]!="wgpu",
        "screen":screen,
        "dpi":native::dpi(app.desktop.main.hwnd),"work":[area.right-area.left,area.bottom-area.top],
        "version":env!("CARGO_PKG_VERSION"),"size":app.vault.prefs.size,
        "quality": app.vault.prefs.wallpaper.quality});
    println!("LITEPET_READY {info}");
    std::io::stdout().flush()?;
    // If the caller goes away, tear down the temporary wallpaper and pet.
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(180));
        unsafe {
            PostMessageW(hwnd as _, WM_CLOSE, 0, 0);
        }
    });
    app.run()?;
    let status = json!(app.wallpaper.status());
    ensure!(
        app.panel.is_some() == with_panel && app.player.is_none(),
        "unexpected UI"
    );
    ensure!(app.vault.prefs.show == pet, "pet setting changed");
    ensure!(
        app.vault.prefs.wallpaper.enabled == wall,
        "wallpaper setting changed"
    );
    ensure!(
        status["mode"] == if wall { "playing" } else { "off" },
        "unexpected final state: {status}"
    );
    let end = if let Some(scene) = &prototype {
        scene.metrics()?
    } else {
        app.wallpaper.metrics()?
    };
    if organizer {
        ensure!(
            end["items"] == 25,
            "expected 25 files in the isolated organizer: {end}"
        );
        ensure!(end["scrollbars"] == false, "visible group scrollbar");
    }
    if wall && let Some(panel) = &app.panel {
        app.wallpaper.check_minimize_and_resume(panel)?;
    }
    println!("LITEPET_DONE {end}");
    Ok(())
}

#[test]
#[ignore = "interactive Windows startup and second-instance test"]
fn launch_and_reopen() -> Result<()> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, SW_SHOWMINNOACTIVE, ShowWindow};
    ensure!(
        unsafe { OleInitialize(null_mut()) } >= 0,
        "OLE initialization failed"
    );
    let _sta = Sta;
    let folder = tempdir()?;
    let _host = crate::wallpaper::fixture::isolate()?;
    let path = folder.path().to_owned();
    let unique = Uuid::new_v4();
    for mode in [Mode::Manual, Mode::Autostart, Mode::Manual] {
        let existing = path.join("settings.sqlite3").is_file();
        let profile = format!("Launch-{unique}-{mode:?}-{existing}");
        let start = |reason| crate::start_instance(path.clone(), &profile, reason, false);
        let mut app = start(mode)?.context("unexpected existing instance")?;
        app.desktop.hide_tray();
        assert_eq!(app.panel.is_some(), mode == Mode::Manual);
        if let Some(p) = &app.panel {
            ensure!(unsafe { IsWindowVisible(p.hwnd()) } != 0, "missing manual window");
            assert_eq!(p.page, "home");
        }
        assert!(!app.vault.prefs.show);
        assert_eq!(unsafe { IsWindowVisible(app.desktop.main.hwnd) }, 0);
        assert!(start(Mode::Autostart)?.is_none());
        let step = |app: &mut App| -> Result<()> {
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(400) {
                ensure!(native::process(), "message loop closed");
                for event in native::drain() {
                    app.event(event)?;
                }
                app.tick()?;
            }
            Ok(())
        };
        step(&mut app)?;
        assert_eq!(app.panel.is_some(), mode == Mode::Manual);
        if mode == Mode::Autostart {
            assert!(start(Mode::Manual)?.is_none());
            step(&mut app)?;
            assert_eq!(app.panel.as_ref().unwrap().page, "home");
            assert!(start(Mode::Page("settings"))?.is_none());
            step(&mut app)?;
            let hwnd = app.panel.as_ref().unwrap().hwnd();
            unsafe { ShowWindow(hwnd, SW_SHOWMINNOACTIVE) };
            assert!(start(Mode::Autostart)?.is_none());
            step(&mut app)?;
            assert!(unsafe { IsIconic(hwnd) } != 0);
            assert!(start(Mode::Manual)?.is_none());
            step(&mut app)?;
            assert_eq!(unsafe { IsIconic(hwnd) }, 0);
            assert_eq!(app.panel.as_ref().unwrap().page, "settings");
            assert_eq!(app.panel.as_ref().unwrap().hwnd(), hwnd);
        }
        app.event(native::Event::Close)?;
        app.flush()?;
        println!("startup={mode:?}, previous profile={existing} passed");
    }
    Ok(())
}

#[test]
#[ignore = "off-screen Windows resource measurement"]
fn pet() -> Result<()> {
    run(Scenario::Pet)
}
#[test]
#[ignore = "off-screen Windows resource measurement"]
fn wallpaper() -> Result<()> {
    run(Scenario::Wallpaper)
}
#[test]
#[ignore = "off-screen Windows resource measurement"]
fn both() -> Result<()> {
    run(Scenario::Both)
}
#[test]
#[ignore = "off-screen wallpaper and groups measurement"]
fn groups() -> Result<()> {
    run(Scenario::Groups)
}
#[test]
#[ignore = "off-screen control panel and wallpaper measurement"]
fn panel() -> Result<()> {
    run(Scenario::Panel)
}

#[test]
#[ignore = "off-screen GPUI control panel"]
fn house() -> Result<()> {
    run(Scenario::House)
}

#[test]
#[ignore = "off-screen control panel returned to tray"]
fn closed() -> Result<()> {
    run(Scenario::Closed)
}

#[test]
#[ignore = "off-screen GPUI sea train, standard render target"]
fn native() -> Result<()> {
    run(Scenario::Native)
}

#[test]
#[ignore = "off-screen GPUI sea train, full physical render target"]
fn native_full() -> Result<()> {
    run(Scenario::NativeFull)
}
