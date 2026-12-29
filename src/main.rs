#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![recursion_limit = "256"]

#[cfg(not(windows))]
compile_error!(
    "The desktop application currently requires Windows x64. Build litepet-core separately on other systems."
);

mod a3_inference;
mod agent;
mod app;
mod backup;
mod behavior;
mod desk;
mod evolution;
mod games;
mod hd;
mod house;
mod household;
mod launch;
mod native;
mod packages;
mod playground;
mod provider;
mod senses;
mod store;
mod studio;
mod themes;
mod train;
mod wallpaper;
mod weather;

fn main() {
    if let Err(error) = run() {
        #[cfg(debug_assertions)]
        eprintln!("{error:#}");
        if std::env::args()
            .any(|s| matches!(s.as_str(), "--smoke" | "--wallpaper-smoke" | "--organizer-smoke"))
        {
            std::process::exit(1)
        }
        native::alert(&format!("{error:#}"))
    }
}

fn run() -> anyhow::Result<()> {
    use anyhow::Context;
    use windows_sys::Win32::System::Ole::{OleInitialize, OleUninitialize};
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                OleUninitialize();
            }
        }
    }
    let home = dirs::data_local_dir()
        .context("无法找到本机数据目录")?
        .join("LitePet");
    let mut launch = launch::Mode::parse(std::env::args().skip(1));
    #[cfg(debug_assertions)]
    let smoke = std::env::args().any(|s| s == "--smoke");
    #[cfg(not(debug_assertions))]
    let smoke = false;
    let home = if smoke {
        launch = launch::Mode::Manual;
        std::env::temp_dir().join(format!("LitePetQA-{}", uuid::Uuid::new_v4()))
    } else {
        home
    };
    let profile = if smoke { "QA" } else { "Default" };
    anyhow::ensure!(
        unsafe { OleInitialize(std::ptr::null()) } >= 0,
        "无法初始化 Windows 桌面服务"
    );
    let _ole = Apartment;
    #[cfg(debug_assertions)]
    if std::env::args().any(|s| s == "--wallpaper-smoke") {
        return wallpaper::smoke();
    }
    #[cfg(debug_assertions)]
    if std::env::args().any(|s| s == "--organizer-smoke") {
        return wallpaper::organizer_smoke();
    }
    #[cfg(debug_assertions)]
    let _isolated = smoke.then(wallpaper::fixture::isolate).transpose()?;
    if let Some(mut app) = start_instance(home, profile, launch, smoke)? {
        app.run()?;
    }
    Ok(())
}

fn start_instance(
    home: std::path::PathBuf,
    profile: &str,
    launch: launch::Mode,
    smoke: bool,
) -> anyhow::Result<Option<app::App>> {
    let Some(desktop) = native::Desktop::start(profile, launch)? else {
        return Ok(None);
    };
    let mut app = app::App::open(home, desktop, smoke)?;
    if let Some(page) = launch.first_page()
        && let Err(error) = app.open_page(page)
    {
        if smoke {
            return Err(error);
        }
        // The tray and desktop actor can run if the window failed to open.
        native::alert(&format!("{error:#}"));
    }
    Ok(Some(app))
}
