//! GPUI must own the dispatcher thread on which its Direct3D context was created.
use super::*;
use anyhow::{Result, ensure};
use gpui::{TitlebarOptions, WindowOptions};
use gpui_component::Root;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::sync::mpsc;
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

#[derive(Clone, Copy)]
pub(crate) struct Placement {
    pub rect: [i32; 4],
    pub maximized: bool,
    pub isolated: bool,
}

pub(super) fn place(window: &Window, options: Placement) -> Result<isize> {
    let RawWindowHandle::Win32(native) = HasWindowHandle::window_handle(window)
        .map_err(|_| anyhow::anyhow!("小屋窗口不可用"))?
        .as_raw()
    else {
        anyhow::bail!("没有 Windows 窗口句柄")
    };
    let hwnd = native.hwnd.get() as HWND;
    let [mut x, y, width, height] = options.rect;
    unsafe {
        if options.isolated {
            let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
            SetWindowLongPtrW(
                hwnd,
                GWL_EXSTYLE,
                ((style & !WS_EX_APPWINDOW) | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) as isize,
            );
            x = GetSystemMetrics(SM_XVIRTUALSCREEN) - width - 200;
        }
        ensure!(
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_FRAMECHANGED
            ) != 0,
            "无法设置小屋位置"
        );
        if options.isolated {
            let mut r = RECT::default();
            ensure!(
                GetWindowRect(hwnd, &mut r) != 0 && r.right <= GetSystemMetrics(SM_XVIRTUALSCREEN),
                "测试窗口与桌面重叠"
            );
        }
        let instance = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(std::ptr::null());
        let app_icon = LoadIconW(instance, 1usize as _);
        if !app_icon.is_null() {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as usize, app_icon as isize);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as usize, app_icon as isize);
        }
        ShowWindow(
            hwnd,
            if options.isolated {
                SW_SHOWNOACTIVATE
            } else if options.maximized {
                SW_SHOWMAXIMIZED
            } else {
                SW_SHOW
            },
        );
        if !options.isolated {
            SetForegroundWindow(hwnd);
        }
    }
    Ok(hwnd as isize)
}

#[cfg(debug_assertions)]
pub(super) fn test_size(mode: &str, window: &mut Window, cx: &mut App) -> Result<()> {
    ensure!(std::env::args().any(|s| s == "--smoke"));
    let (w, h) = match mode {
        "small" => (816., 598.),
        "wide" => (1376., 875.),
        _ => (1060., 775.),
    };
    let scale = window.scale_factor();
    place(
        window,
        Placement {
            rect: [0, 0, (w * scale).round() as i32, (h * scale).round() as i32],
            maximized: false,
            isolated: true,
        },
    )?;
    window.bounds_changed(cx);
    Ok(())
}

pub(crate) fn run(
    options: Placement,
    inbox: async_channel::Receiver<Update>,
    commands: Commands,
    created: mpsc::SyncSender<Result<isize>>,
) {
    gpui_platform::application().with_assets(Assets).run(move |cx| {
        gpui_component::init(cx);
        gpui_component::set_locale("zh-CN");
        let result = cx.open_window(
            WindowOptions {
                show: false,
                focus: false,
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                    point(px(0.), px(0.)),
                    size(px(1060.), px(775.)),
                ))),
                window_min_size: Some(size(px(800.), px(590.))),
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    title: Some("LitePet".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| {
                    let weak = cx.weak_entity();
                    window.on_window_should_close(cx, move |window, cx| {
                        let _ = weak.update(cx, |house: &mut House, cx| house.close(window, cx));
                        false
                    });
                    cx.observe_window_bounds(window, |house: &mut House, _, _| {
                        house.commands.post(Reply::Bounds);
                    })
                    .detach();
                    cx.spawn_in(window, async move |weak, cx| {
                        while let Ok((kind, body)) = inbox.recv().await {
                            if weak
                                .update_in(cx, |house: &mut House, window, cx| {
                                    house.receive(&kind, body, window, cx);
                                    while let Ok((kind, body)) = inbox.try_recv() {
                                        house.receive(&kind, body, window, cx);
                                    }
                                })
                                .is_err()
                            {
                                break;
                            }
                        }
                        let _ = cx.update(|window, cx| {
                            let _ = weak.update(cx, |house, cx| house.release(window, cx));
                            window.remove_window();
                            cx.quit();
                        });
                    })
                    .detach();
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    House::new(commands.clone(), focus)
                });
                cx.new(|cx| Root::new(view, window, cx).bg(gpui::transparent_black()))
            },
        );
        let started = result.and_then(|handle| {
            cx.on_window_closed(move |cx, id| {
                if id == handle.window_id() {
                    cx.quit();
                }
            })
            .detach();
            handle.update(cx, |_, window, cx| {
                let handle = place(window, options)?;
                window.bounds_changed(cx);
                Ok(handle)
            })?
        });
        let ok = started.is_ok();
        if created.send(started).is_err() || !ok {
            cx.quit();
            return;
        }
        commands.post(Reply::Command(json!({"action":"ready"})));
    });
}
