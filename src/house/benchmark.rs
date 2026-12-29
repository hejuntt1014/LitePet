//! Offscreen comparison with the production desktop renderer. This fixture
//! never calls the Explorer host or switches the user's wallpaper.
use super::*;
use anyhow::{Result, ensure};
use std::{sync::mpsc, time::Instant};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

struct Sample {
    air: Value,
}
impl Render for Sample {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().relative().child(litepet_scenery::layer(
            "sea-train",
            &self.air,
            true,
            true,
            window,
            cx,
        ))
    }
}

type Requests = async_channel::Receiver<mpsc::SyncSender<Value>>;
pub(crate) struct Renderer {
    request: async_channel::Sender<mpsc::SyncSender<Value>>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Renderer {
    pub(crate) fn start(resolution: [i32; 2], air: Value) -> Result<Self> {
        let (request, inbox) = async_channel::unbounded();
        let (created, rx) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("LitePet scene test".into())
            .stack_size(32 * 1024 * 1024)
            .spawn(move || render(resolution, air, inbox, created))?;
        rx.recv_timeout(Duration::from_secs(18))??;
        Ok(Self {
            request,
            worker: Some(worker),
        })
    }
    pub(crate) fn metrics(&self) -> Result<Value> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.request
            .try_send(tx)
            .map_err(|_| anyhow::anyhow!("renderer is no longer running"))?;
        Ok(rx.recv_timeout(Duration::from_secs(8))?)
    }
}
impl Drop for Renderer {
    fn drop(&mut self) {
        self.request.close();
        if let Some(thread) = self.worker.take() {
            let _ = thread.join();
        }
    }
}

fn render([width, height]: [i32; 2], mut air: Value, inbox: Requests, created: mpsc::SyncSender<Result<()>>) {
    air["fps"] = json!(24);
    air["interactive"] = json!(false);
    gpui_platform::application().run(move |cx| {
        let start = Instant::now();
        let result = cx.open_window(
            gpui::WindowOptions {
                show: false,
                focus: false,
                titlebar: None,
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(1024.), px(640.)),
                ))),
                ..Default::default()
            },
            |window, cx| {
                window
                    .spawn(cx, async move |cx| {
                        while let Ok(respond) = inbox.recv().await {
                            let _ = cx.update(|window, cx| {
                                let count = litepet_scenery::frames(window, true, cx);
                                let extent = window.viewport_size();
                                let scale = window.scale_factor();
                                let pixels = [
                                    (f32::from(extent.width) * scale).round() as i32,
                                    (f32::from(extent.height) * scale).round() as i32,
                                ];
                                let _ = respond.send(
                                    json!({"theme":"sea-train","engine":"gpui","pixels":pixels,"frames":count,
                            "time":start.elapsed().as_millis(),"roles":{},"visible":window.is_visible()}),
                                );
                            });
                        }
                        let _ = cx.update(|window, cx| {
                            litepet_scenery::clear(true, cx);
                            window.remove_window();
                            cx.quit();
                        });
                    })
                    .detach();
                cx.new(|_| Sample { air })
            },
        );
        let ready = result.and_then(|handle| {
            handle.update(cx, |_, window, cx| {
                let options = Placement {
                    rect: [0, 0, width, height],
                    maximized: false,
                    isolated: true,
                };
                let hwnd = host::place(window, options)? as HWND;
                unsafe {
                    SetWindowLongPtrW(
                        hwnd,
                        GWL_STYLE,
                        (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN) as isize,
                    );
                    let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
                    ensure!(
                        SetWindowPos(
                            hwnd,
                            std::ptr::null_mut(),
                            left - width - 240,
                            0,
                            width,
                            height,
                            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
                        ) != 0
                    );
                    let mut rect = RECT::default();
                    ensure!(GetWindowRect(hwnd, &mut rect) != 0 && rect.right <= left);
                    ensure!(
                        GetClientRect(hwnd, &mut rect) != 0 && rect.right == width && rect.bottom == height,
                        "GPUI benchmark expected {width} x {height}, got {} x {}",
                        rect.right,
                        rect.bottom
                    );
                }
                window.bounds_changed(cx);
                window.refresh();
                Ok(())
            })?
        });
        let ok = ready.is_ok();
        if created.send(ready).is_err() || !ok {
            cx.quit();
        }
    });
}

/// Use the browser renderer's exact logical-pixel rounding and quality cap.
pub(crate) fn standard_size([width, height]: [i32; 2], dpi: u32) -> [i32; 2] {
    let scale = dpi as f64 / 96.;
    let w = (width as f64 / scale).round();
    let h = (height as f64 / scale).round();
    let ratio = scale.min((2560. * 1440. / (w * h)).sqrt());
    [(w * ratio).round() as i32, (h * ratio).round() as i32]
}

#[test]
fn matching_standard_target() {
    assert_eq!(standard_size([2880, 1800], 168), [2428, 1518]);
}
