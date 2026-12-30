use super::{
    Pause, Quality,
    desktop::{Display, Window},
};
use crate::house::scenes::gpu::DesktopScene;
use anyhow::Result;
use litepet_desktop::{Device, Output};
use raw_window_handle::HasWindowHandle;
use serde_json::Value;
use std::time::{Duration, Instant};

pub(super) struct Renderer {
    output: Output,
    pub board: Option<super::organizer::Grid>,
    display: Display,
    pub frames: u64,
    pub id: String,
    quality: Quality,
    pub dirty: bool,
    scene: Option<DesktopScene>,
    decoding: Option<std::sync::mpsc::Receiver<Result<DesktopScene>>>,
    last: Option<Instant>,
    next: Instant,
    pending: bool,
    scale: f32,
}
impl Renderer {
    pub fn new(device: &Device, window: &Window, display: Display) -> Result<Self> {
        let b = display.bounds;
        // Surface owns the window and drops the GPU output before its HWND.
        let mut output = unsafe {
            device.attach(
                window.window_handle()?.as_raw(),
                Some(raw_window_handle::RawDisplayHandle::Windows(
                    raw_window_handle::WindowsDisplayHandle::new(),
                )),
                b.width as u32,
                b.height as u32,
            )?
        };
        output.frame.label_rasterizer = Some(crate::native::text_mask);
        let scale = crate::native::dpi(window.hwnd) as f32 / 96.;
        Ok(Self {
            board: None,
            output,
            display,
            scale,
            frames: 0,
            id: String::new(),
            quality: Quality::Standard,
            dirty: true,
            scene: None,
            decoding: None,
            last: None,
            next: Instant::now(),
            pending: false,
        })
    }
    pub fn configure(&mut self, id: &str, quality: Quality) {
        if self.id != id {
            self.id = id.to_owned();
            self.scene = None;
            self.decoding = None;
            self.frames = 0;
            self.output.frame.forget_scene();
        }
        self.quality = quality;
        self.dirty = true;
        self.resume();
    }
    pub fn resume(&mut self) {
        self.last = None;
        self.next = Instant::now();
    }
    pub fn draw(
        &mut self,
        now: Instant,
        pause: Pause,
        pointer: Option<(i32, i32)>,
        climate: &Value,
    ) -> Result<bool> {
        if let Some(board) = &mut self.board {
            if self.dirty {
                board.settings = serde_json::from_value(climate["groups"].clone()).unwrap_or_default()
            }
            self.dirty |= board.update(now)?;
            if !board.ready {
                return Ok(false);
            }
        }
        let animated = pause == Pause::No && self.id != "system";
        if !self.dirty && ((!animated && !self.pending) || now < self.next) {
            return Ok(false);
        }
        let b = self.display.bounds;
        let w = b.width as f32;
        let h = b.height as f32;
        let air = &climate["atmosphere"];
        if self.scene.is_none() {
            if self.decoding.is_none() {
                let (tx, rx) = std::sync::mpsc::channel();
                let id = self.id.clone();
                let config = air.clone();
                std::thread::Builder::new()
                    .name("wallpaper-art".into())
                    .spawn(move || {
                        let _ = tx.send(DesktopScene::new(&id, &config, w, h));
                    })?;
                self.decoding = Some(rx);
            }
            match self.decoding.as_ref().unwrap().try_recv() {
                Ok(scene) => {
                    self.scene = Some(scene?);
                    self.decoding = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => return Ok(false),
                Err(e) => return Err(e.into()),
            }
        }
        let dt = self
            .last
            .map_or(0., |t| now.saturating_duration_since(t).as_secs_f32().min(0.12));
        let frame = &mut self.output.frame;
        frame.begin(w, h);
        self.pending =
            self.scene
                .as_mut()
                .unwrap()
                .draw(frame, [w, h], air, dt, animated, pointer, self.scale);
        let work = self.display.work;
        if let Some(board) = &mut self.board {
            board.draw(frame, &self.id)
        }
        let blocked = if climate["badge"].is_object() || climate["lines"].is_object() {
            self.board
                .as_ref()
                .map(|board| board.blocks())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        super::widgets::paint(
            frame,
            climate,
            &self.id,
            self.scale,
            [
                (work.x - b.x) as f32,
                (work.y - b.y) as f32,
                work.width as f32,
                work.height as f32,
            ],
            &blocked,
        );
        #[cfg(all(feature = "qa-capture", debug_assertions))]
        if super::fixture::active()
            && std::env::args().any(|v| v == "--capture")
            && (self.frames == 1
                || self.frames == 10
                || self.frames == 25
                || (self.frames == 4 && self.id.contains("train")))
        {
            let out = std::path::Path::new("target/qa/wgpu");
            std::fs::create_dir_all(out)?;
            self.output.capture = Some(out.join(format!("{}.png", self.id)));
        }
        if !self.output.present()? {
            return Ok(false);
        }
        self.dirty = false;
        self.frames += 1;
        self.last = Some(now);
        let period = Duration::from_secs_f64(1. / self.quality.fps() as f64);
        if now >= self.next {
            self.next = if now.saturating_duration_since(self.next) > period {
                now + period
            } else {
                self.next + period
            };
        }
        Ok(true)
    }
}
