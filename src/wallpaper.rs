//! A passive wallpaper receives only artwork, light and weather. An optional
//! organizer on the primary screen adds a separate, local desktop channel.
mod board;
mod load;
pub(crate) use board::Request;
use serde_json::{Value, json};
mod desktop;
mod document;
#[cfg(any(test, debug_assertions))]
pub(crate) mod fixture;
mod gpu;
mod organizer;
mod scene;
pub(crate) mod widgets;
use crate::themes;
use anyhow::{Result, ensure};
use desktop::{Display, Host};
use scene::Surface;
use serde::{Deserialize, Serialize};

use std::{
    path::Path,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    #[default]
    Primary,
    All,
    Span,
}
#[derive(Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Quality {
    Eco,
    #[default]
    Standard,
    High,
}
impl Quality {
    fn fps(self) -> u32 {
        match self {
            Self::Eco => 12,
            Self::Standard => 24,
            Self::High => 30,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub enabled: bool,
    pub follow: bool,
    pub theme: String,
    pub target: Target,
    pub quality: Quality,
    pub interactive: bool,
    pub pause_covered: bool,
    pub pause_battery: bool,
    pub pause_busy: bool,
    // Older profiles persisted compatibility=false even when the user never selected a renderer.
    // Only an explicit opt-in can activate the experimental backend.
    pub experimental_wgpu: bool,
    pub widgets: litepet_desktop::widgets::Layout,
    pub organizer: bool,
    pub groups: crate::desk::style::Settings,
    pub sync_weather: bool,
    pub weather: crate::weather::Options,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: true,
            follow: true,
            theme: "star-train".into(),
            target: Target::default(),
            quality: Quality::Standard,
            interactive: false,
            pause_covered: true,
            pause_battery: true,
            pause_busy: true,
            experimental_wgpu: false,
            widgets: Default::default(),
            organizer: false,
            groups: Default::default(),
            sync_weather: true,
            weather: Default::default(),
        }
    }
}
impl Options {
    pub(crate) fn running(&self) -> bool {
        self.enabled
            || (self.widgets.keep
                && (self.organizer
                    || self.weather.show_widget()
                    || self.widgets.items[1..].iter().any(|item| item.show)))
    }
    pub fn active_theme<'a>(&'a self, main: &'a str) -> &'a str {
        if self.follow { main } else { &self.theme }
    }
    // A surface above Explorer must not cover a second monitor without
    // offering icon controls there. Preserve the span preference for exit.
    fn coverage(&self) -> Target {
        if !self.enabled {
            Target::Primary
        } else if self.organizer && self.target == Target::Span {
            Target::All
        } else {
            self.target
        }
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(themes::valid(&self.theme), "请先选择一个壁纸主题");
        ensure!(self.widgets.valid(), "桌面组件设置超出范围");
        self.groups.validate()?;
        self.weather.validate()
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Pause {
    #[default]
    No,
    User,
    Covered,
    Battery,
    Busy,
    Inactive,
}
pub(crate) fn system_background() -> image::RgbImage {
    let image = dirs::config_dir().and_then(|root| {
        let path = root.join("Microsoft/Windows/Themes/TranscodedWallpaper");
        let reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        let mut reader = reader;
        reader.limits(limits);
        Some(reader.decode().ok()?.into_rgb8())
    });
    image.unwrap_or_else(|| {
        use windows_sys::Win32::Graphics::Gdi::{COLOR_DESKTOP, GetSysColor};
        let c = unsafe { GetSysColor(COLOR_DESKTOP) };
        image::RgbImage::from_pixel(2, 2, image::Rgb([c as u8, (c >> 8) as u8, (c >> 16) as u8]))
    })
}
fn background_assets(id: &str, season: &str) -> Value {
    if id != "system" {
        return themes::for_season(id, season);
    }
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut bytes = Vec::new();
    let mut card = themes::palette("default");
    card["id"] = json!("system");
    if image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 96)
        .encode_image(&system_background())
        .is_ok()
    {
        card["image"] = json!(format!("data:image/jpeg;base64,{}", STANDARD.encode(bytes)));
    }
    card
}
fn pause_reason(options: &Options, manual: bool, battery: bool, covered: bool, busy: bool) -> Pause {
    if manual {
        Pause::User
    } else if battery && options.pause_battery {
        Pause::Battery
    } else if covered && options.pause_covered {
        Pause::Covered
    } else if busy && options.pause_busy {
        Pause::Busy
    } else {
        Pause::No
    }
}

struct DesktopScenes {
    host: Host,
    displays: Vec<Display>,
    layers: Vec<Surface>,
    theme: String,
    quality: Quality,
    target: Target,
    organizer: bool,
    season: String,
    climate_version: Option<u64>,
    experimental_wgpu: bool,
}
impl DesktopScenes {
    fn start(home: &Path, opts: &Options, folder: Option<&Path>, force_webview: bool) -> Result<Self> {
        let host = Host::find()?;
        let displays = desktop::displays(opts.coverage());
        ensure!(!displays.is_empty(), "未找到可用的显示器");
        let device = if opts.experimental_wgpu && !force_webview {
            match litepet_desktop::Device::new() {
                Ok(device) => Some(device),
                Err(e) => {
                    eprintln!("wgpu: {e}");
                    None
                }
            }
        } else {
            None
        };
        let layers = displays
            .iter()
            .map(|&d| {
                Surface::open_with(
                    home,
                    host,
                    d,
                    opts.organizer && d.primary,
                    folder,
                    device.as_ref(),
                )
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            host,
            displays,
            layers,
            theme: String::new(),
            quality: opts.quality,
            target: opts.coverage(),
            organizer: opts.organizer,
            season: String::new(),
            climate_version: None,
            experimental_wgpu: opts.experimental_wgpu,
        })
    }
    fn live(&self) -> bool {
        self.host.alive() && self.layers.iter().all(|l| l.window.mounted())
    }
    fn verify(&mut self, opts: &Options) -> Result<bool> {
        if !self.live() || self.displays != desktop::displays(opts.coverage()) {
            return Ok(false);
        }
        for layer in &mut self.layers {
            if !layer.window.placed() {
                layer.window.place()?;
            }
        }
        Ok(true)
    }
    fn change(&mut self, opts: &Options, id: &str, climate: &Value, version: u64) -> bool {
        let changed = self.climate_version != Some(version);
        if !changed && self.theme == id && self.quality == opts.quality {
            return false;
        }
        let season = climate["atmosphere"]["season"].as_str().unwrap_or("auto");
        let reload =
            self.theme != id || (matches!(id, "sea-train" | "sea-train-night") && self.season != season);
        let assets =
            (reload && self.layers.iter().any(|l| l.gpu.is_none())).then(|| background_assets(id, season));
        for layer in &mut self.layers {
            if changed || reload {
                layer.set_climate(climate);
            }
            if reload || self.quality != opts.quality {
                layer.set_scene(id, assets.as_ref(), opts.quality);
            }
        }
        self.climate_version = Some(version);
        self.season = season.into();
        self.theme = id.into();
        self.quality = opts.quality;
        true
    }
    fn power(&mut self, opts: &Options, manual: bool, inactive: bool, busy: bool) -> Result<()> {
        if inactive {
            for layer in &mut self.layers {
                layer.set_pause(Pause::Inactive)?;
            }
            return Ok(());
        }
        let battery = opts.pause_battery && desktop::on_battery();
        let scan = opts.pause_covered && !manual && !battery;
        let windows = if scan { desktop::opaque_windows() } else { vec![] };
        let span = (scan && self.target == Target::Span).then(|| desktop::displays(Target::All));
        for (d, l) in self.displays.iter().zip(&mut self.layers) {
            let using_groups = l.window.organizer && desktop::pointer().is_some_and(|p| l.window.hit(p));
            l.interaction(opts.interactive || using_groups);
            let screens = span.as_deref().unwrap_or_else(|| std::slice::from_ref(d));
            let covered = desktop::covered(screens, &windows);
            l.set_pause(pause_reason(opts, manual, battery, covered, busy))?;
        }
        Ok(())
    }
    fn pointer(&mut self, opts: &Options) {
        if self.layers.iter().all(|l| l.pause != Pause::No) {
            return;
        }
        let pos = opts.interactive.then(desktop::pointer).flatten().filter(|p| {
            self.host.contains_pointer(*p)
                || self.layers.iter().any(|s| s.window.organizer && s.window.hit(*p))
        });
        for (layer, d) in self.layers.iter_mut().zip(&self.displays) {
            let b = d.bounds;
            layer.mouse(pos.filter(|&p| b.has(p)).map(|p| (p.x - b.x, p.y - b.y)));
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Status {
    mode: &'static str,
    reason: Pause,
    screens: usize,
    paused: usize,
    manual: bool,
    error: Option<String>,
    retry: bool,
    fallback: bool,
}
#[derive(Default)]
pub struct Wallpaper {
    scenes: Option<DesktopScenes>,
    climate: Value,
    climate_version: u64,
    folder: Option<std::path::PathBuf>,
    manual: bool,
    inactive: bool,
    error: Option<String>,
    retry_at: Option<Instant>,
    checked: Option<Instant>,
    pointer_at: Option<Instant>,
    load: load::Load,
    last_status: Option<Status>,
    failures: u8,
    force_webview: bool,
    pub(crate) widgets: widgets::Sources,
}
impl Wallpaper {
    pub fn widget_values(&mut self, lines: Value) {
        if self.climate.is_object() && self.climate["lines"] != lines {
            self.climate["lines"] = lines;
            self.climate_version = self.climate_version.wrapping_add(1);
        }
    }
    pub fn set_conditions(&mut self, settings: &Options, status: &Value) {
        let opts = &settings.weather;
        let badge = if opts.show_widget() && status["current"].is_object() {
            json!({"place":status["place"],"current":status["current"],"stale":status["stale"]})
        } else {
            Value::Null
        };
        let climate = json!({
            "lines":self.climate["lines"],
            "atmosphere":status["atmosphere"],"badge":badge,
            "weather":{"mode":opts.mode,"season":opts.season,"time":opts.time},
            "widgets":settings.widgets, "groups":settings.groups
        });
        if climate != self.climate {
            self.climate = climate;
            self.climate_version = self.climate_version.wrapping_add(1);
        }
    }
    pub fn air(&self) -> &Value {
        &self.climate["atmosphere"]
    }
    pub fn season(&self) -> &str {
        self.air()["season"].as_str().unwrap_or("auto")
    }
    pub fn independent_styles(&self) -> Vec<(u64, &str)> {
        self.scenes
            .as_ref()
            .and_then(|s| s.layers.first())
            .map(Surface::independent_styles)
            .unwrap_or_default()
    }

    pub fn follow_defaults(&self, ids: &[u64]) -> Result<()> {
        self.scenes
            .as_ref()
            .and_then(|s| s.layers.first())
            .ok_or_else(|| anyhow::anyhow!("桌面收纳未开启"))?
            .follow_defaults(ids)
    }

    pub fn take_requests(&mut self) -> Vec<Request> {
        self.scenes
            .as_mut()
            .and_then(|s| s.layers.first_mut())
            .map(Surface::take_requests)
            .unwrap_or_default()
    }
    #[cfg(any(test, debug_assertions))]
    pub fn isolated(folder: std::path::PathBuf) -> Self {
        Self {
            folder: Some(folder),
            ..Default::default()
        }
    }
    pub fn manual(&self) -> bool {
        self.manual
    }
    pub fn native_animating(&self) -> bool {
        self.scenes.as_ref().is_some_and(|s| {
            s.layers.iter().any(|l| {
                l.gpu.as_ref().is_some_and(|g| {
                    (g.id != "system" && l.pause == Pause::No)
                        || (g.board.is_some() && desktop::pointer().is_some_and(|p| l.window.hit(p)))
                })
            })
        })
    }
    pub fn accepts_pointer(&self) -> bool {
        self.scenes
            .as_ref()
            .is_some_and(|s| s.layers.iter().any(|l| l.pause == Pause::No && l.painted()))
    }
    pub fn toggle_pause(&mut self) {
        self.manual = !self.manual;
        self.checked = None;
    }
    pub fn suspend(&mut self, paused: bool) {
        self.inactive = paused;
        self.checked = None;
        if !paused {
            self.refresh()
        }
    }
    pub fn reset_renderer(&mut self) {
        self.force_webview = false;
        self.scenes = None;
        self.refresh();
    }
    pub fn refresh(&mut self) {
        self.error = None;
        self.retry_at = None;
        self.checked = None;
        self.failures = 0;
    }
    pub fn shell_changed(&mut self) {
        self.scenes = None;
        self.refresh();
    }
    pub fn stop(&mut self) {
        *self = Self {
            inactive: self.inactive,
            climate: self.climate.take(),
            climate_version: self.climate_version,
            folder: self.folder.take(),
            ..Default::default()
        };
    }
    pub fn status(&self) -> Status {
        let mut mode = "off";
        let mut count = 0;
        let mut paused = 0;
        let mut reason = Pause::No;
        if self.error.is_some() {
            mode = "error"
        }
        if let Some(runtime) = &self.scenes {
            count = runtime.layers.len();
            for l in &runtime.layers {
                if l.pause != Pause::No {
                    paused += 1;
                    reason = l.pause;
                }
            }
            mode = if !runtime.layers.iter().all(|l| l.painted()) {
                "loading"
            } else if count == paused {
                "paused"
            } else {
                "playing"
            };
        }
        Status {
            mode,
            reason,
            screens: count,
            paused,
            manual: self.manual,
            error: self.error.clone(),
            retry: self.retry_at.is_some(),
            fallback: self
                .scenes
                .as_ref()
                .is_some_and(|r| r.experimental_wgpu && r.layers.iter().any(|s| s.gpu.is_none())),
        }
    }
    pub fn update(&mut self, home: &Path, opts: &Options, main: &str, t: Instant) -> bool {
        if !opts.running() {
            if self.scenes.is_none() && self.error.is_none() {
                return false;
            }
            self.stop();
            return true;
        }
        // Sleeping and detached displays may temporarily have no shell or
        // monitor. Do not consume reconnect attempts while the session is off.
        if self.inactive {
            if let Some(scenes) = self.scenes.as_mut()
                && (!scenes.layers.iter().all(Surface::painted)
                    || scenes.power(opts, self.manual, true, false).is_err())
            {
                self.scenes = None;
            }
        } else if self.error.is_some() && self.retry_at.is_none_or(|until| t < until) {
            return false;
        } else if let Err(e) = self.run(home, opts, main, t) {
            if self
                .scenes
                .as_ref()
                .is_some_and(|s| s.layers.iter().any(|l| l.gpu.is_some()))
            {
                self.force_webview = true;
                eprintln!("壁纸回退到 WebView2: {e:#}");
            }
            self.scenes = None;
            self.error = Some(e.to_string());
            self.failures = self.failures.saturating_add(1);
            self.retry_at = [2, 8, 30]
                .get(self.failures as usize - 1)
                .map(|&secs| t + Duration::from_secs(secs));
        }
        let status = self.status();
        if self.last_status.as_ref() == Some(&status) {
            return false;
        }
        self.last_status = Some(status);
        true
    }
    fn run(&mut self, home: &Path, opts: &Options, main: &str, t: Instant) -> Result<()> {
        opts.validate()?;
        let id = if opts.enabled {
            opts.active_theme(main)
        } else {
            "system"
        };
        let check = self
            .checked
            .is_none_or(|last| t.duration_since(last) >= Duration::from_millis(800));
        if let Some(r) = &mut self.scenes
            && (r.experimental_wgpu != opts.experimental_wgpu
                || r.target != opts.coverage()
                || r.organizer != opts.organizer
                || (check && !r.verify(opts)?))
        {
            self.scenes = None;
        }
        let create = self.scenes.is_none();
        if create {
            self.scenes = Some(DesktopScenes::start(
                home,
                opts,
                self.folder.as_deref(),
                self.force_webview,
            )?);
            self.error = None;
            self.retry_at = None;
        }
        let scenes = self.scenes.as_mut().unwrap();
        if scenes.change(opts, id, &self.climate, self.climate_version) {
            self.load.show(t);
        }
        for layer in &mut scenes.layers {
            layer.pump(t)?;
        }
        let opened = scenes
            .layers
            .iter_mut()
            .fold(false, |any, l| l.take_opened() || any);
        if opened {
            self.load.opened(t);
        }
        if check || create || opened {
            self.checked = Some(t);
            if check && opts.pause_busy {
                self.load.sample();
            }
            scenes.power(opts, self.manual, self.inactive, self.load.busy(t))?;
        }
        if scenes.layers.iter().all(Surface::painted) {
            self.failures = 0
        }
        if self
            .pointer_at
            .is_none_or(|last| t.duration_since(last) >= Duration::from_millis(42))
        {
            self.pointer_at = Some(t);
            scenes.pointer(opts);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn organizer_does_not_cover_secondary_screens() {
        let mut options = Options {
            target: Target::Span,
            organizer: true,
            ..Default::default()
        };
        assert_eq!(options.coverage(), Target::All);
        options.organizer = false;
        assert_eq!(options.coverage(), Target::Span);
    }
    #[test]
    fn defaults_leave_icons_alone_and_respect_independent_selection() {
        let mut prefs: Options = serde_json::from_str("{}").unwrap();
        assert!(prefs.enabled && !prefs.organizer);
        assert_eq!(prefs.active_theme("winter"), "winter");
        prefs.follow = false;
        assert_eq!(prefs.active_theme("winter"), "star-train");
        prefs.theme = "unknown".into();
        assert!(prefs.validate().is_err());
    }
    #[test]
    fn reconnects_after_sleep_without_consuming_retries_or_overriding_manual_pause() {
        let mut w = Wallpaper {
            manual: true,
            failures: 4,
            error: Some("offline".into()),
            ..Default::default()
        };
        let settings = Options {
            enabled: true,
            ..Default::default()
        };
        w.suspend(true);
        w.update(Path::new("."), &settings, "spring", Instant::now());
        assert_eq!(w.failures, 4);
        assert!(w.scenes.is_none());
        w.suspend(false);
        assert!(w.manual && !w.inactive);
        assert!(w.error.is_none() && w.retry_at.is_none() && w.checked.is_none());
        assert_eq!(w.failures, 0);
    }
    #[test]
    fn pausing_has_a_stable_reason_and_resumes_when_clear() {
        let mut p = Options::default();
        assert_eq!(pause_reason(&p, false, false, false, false), Pause::No);
        assert_eq!(pause_reason(&p, false, true, true, false), Pause::Battery);
        assert_eq!(pause_reason(&p, true, true, true, false), Pause::User);
        p.pause_battery = false;
        assert_eq!(pause_reason(&p, false, true, true, false), Pause::Covered);
        p.pause_covered = false;
        assert_eq!(pause_reason(&p, false, true, true, false), Pause::No);
    }
}

#[cfg(debug_assertions)]
#[path = "wallpaper/smoke.rs"]
mod check;
#[cfg(debug_assertions)]
pub use check::{organizer as organizer_smoke, run as smoke};
