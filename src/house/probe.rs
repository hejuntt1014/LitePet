//! Isolated native UI validation. Input is dispatched directly to this test
//! window, never through the operating system's keyboard or mouse queue.
use super::*;
use anyhow::{Result, ensure};
use gpui::{
    InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent,
};
use std::{cell::RefCell, collections::HashMap, time::Instant};

thread_local! {
    static TARGETS:RefCell<HashMap<SharedString,gpui::Point<gpui::Pixels>>>=RefCell::default();
}

pub(super) fn track(base: Div, id: SharedString) -> Div {
    static SMOKE: std::sync::LazyLock<bool> =
        std::sync::LazyLock::new(|| std::env::args_os().any(|v| v == "--smoke"));
    if !*SMOKE {
        return base;
    }
    base.on_children_prepainted(move |bounds, _, _| {
        if let Some(inner) = bounds.first() {
            TARGETS.with_borrow_mut(|map| map.insert(id.clone(), inner.center()));
        }
    })
}

fn click(id: &str, w: &mut Window, cx: &mut App) -> Result<()> {
    TARGETS.with_borrow_mut(HashMap::clear);
    w.refresh();
    w.draw(cx).clear(cx);
    let pos = TARGETS
        .with_borrow(|map| map.get(id).copied())
        .ok_or_else(|| anyhow::anyhow!("missing control {id}"))?;
    ensure!(
        w.bounds().size.width > pos.x && w.bounds().size.height > pos.y && pos.x > px(0.) && pos.y > px(0.),
        "clipped control {id}: {pos:?}"
    );
    w.dispatch_event(
        MouseMoveEvent {
            position: pos,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(
        MouseDownEvent {
            position: pos,
            button: MouseButton::Left,
            click_count: 1,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(
        MouseUpEvent {
            position: pos,
            button: MouseButton::Left,
            click_count: 1,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    Ok(())
}

fn key(id: &str, w: &mut Window, cx: &mut App) -> Result<()> {
    let keystroke = Keystroke::parse_with_os(id, cx.platform_info().os)
        .map_err(|_| anyhow::anyhow!("invalid test key"))?;
    w.dispatch_event(
        KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(KeyUpEvent { keystroke }.to_platform_input(), cx);
    Ok(())
}

impl House {
    fn mock_weather(&mut self) {
        let opts = &mut self.state["prefs"]["wallpaper"];
        opts["weather"]["widget"] = json!(true);
        opts["weather"]["badge"] = json!(true);
        opts["weather"]["place"] = json!({"name":"海风站"});
        self.state["weather"]["place"] = json!("海风站");
        self.state["weather"]["current"] = json!({"temperature":24.0,"min":13.0,"max":26.0,"kind":"clear","label":"晴","time":"2026-06-10T16:35"});
    }

    pub(super) fn probe(&mut self, request: Value, window: &mut Window, cx: &mut Context<Self>) {
        let step = request["index"].clone();
        let case = request["case"].as_str().unwrap_or_default().to_owned();
        let commands = self.commands.clone();
        let verify = request["check"].as_str().unwrap_or_default().to_owned();
        match verify.as_str() {
            "type" => self.set_value("chat.question", "你好，小可酱！", window, cx),
            "scroll" => self.scroll.set_offset(point(px(0.), px(-5000.))),
            "top" => self.scroll_top(cx),
            "rapid" => {
                self.go("settings", cx);
                self.go("home", cx);
            }
            "weather-example" => self.mock_weather(),
            "search-sample"=>self.sample_results(window,cx),
            "question" => self.confirm("是否保留这份草稿？", cx, |this, _, cx| {
                this.picked_name = "qa-confirm".into();
                cx.notify();
            }),
            _ => {}
        }
        cx.spawn_in(window, async move |weak, cx| {
            let input = cx
                .update(|window, cx| -> Result<()> {
                    if let Some(id) = verify.strip_prefix("click:") {
                        click(id, window, cx)?;
                    }
                    if let Some(k) = verify.strip_prefix("key:") {
                        key(k, window, cx)?;
                    }
                    if let Some(mode) = verify.strip_prefix("size:") {
                        super::host::test_size(mode, window, cx)?;
                    }
                    Ok(())
                })
                .and_then(|v| v);
            cx.background_executor().timer(Duration::from_millis(190)).await;
            if input.is_ok() && (case.starts_with("wall-") || case.starts_with("pet-")) {
                let start = Instant::now();
                while start.elapsed() < Duration::from_secs(18) {
                    let settled = weak
                        .update_in(cx, |this, _, _| {
                            let mode = this.state["wallpaper"]["mode"].as_str();
                            match case.as_str() {
                                "pet-on" => this.state["prefs"]["show"] == true,
                                "pet-off" => this.state["prefs"]["show"] == false,
                                "wall-on" => matches!(mode, Some("playing" | "paused" | "error")),
                                "wall-off" => mode == Some("off"),
                                "wall-pause" => this.state["wallpaper"]["manual"] == true,
                                "wall-resume" => this.state["wallpaper"]["manual"] == false,
                                _ => true,
                            }
                        })
                        .unwrap_or(true);
                    if settled {
                        break;
                    }
                    cx.background_executor().timer(Duration::from_millis(75)).await;
                }
            }
            let result = cx
                .update(|window, cx| -> Result<Value> {
                    input?;
                    let start = Instant::now();
                    window.refresh();
                    window.draw(cx).clear(cx);
                    let micros = start.elapsed().as_micros();
                    let width = f32::from(window.viewport_size().width);
                    let height = f32::from(window.viewport_size().height);
                    ensure!(
                        width > 600. && height > 350.,
                        "unexpected viewport {width} x {height}"
                    );
                    #[cfg(feature = "qa-capture")]
                    if std::env::args().any(|v| v == "--capture") {
                        capture(&case, window)?;
                    }
                    Ok(json!({"width":width,"height":height,"drawUs":micros}))
                })
                .and_then(|v| v);
            let mut message = json!({"action":"qa","step":step});
            let _ = weak.update_in(cx, |this, _, cx| {
                message["page"] = json!(this.page);
                message["theme"] = this.colors["id"].clone();
                let ok = match case.as_str() {
                    "chat-draft" => this.value("chat.question", cx) == "你好，小可酱！",
                    "compact" => this.compact,
                    "rail" => !this.compact,
                    "quick-open" | "question" | "question-tab" => this.overlays.active(),
                    "dismiss" | "preview-exit" => !this.overlays.active(),
                    "question-enter" => !this.overlays.active() && this.picked_name == "qa-confirm",
                    "preview" => this.overlays.full(),
                    "pet-on" => this.state["prefs"]["show"] == true,
                    "pet-off" => this.state["prefs"]["show"] == false,
                    "wall-on" => {
                        this.state["prefs"]["wallpaper"]["enabled"] == true
                            && matches!(
                                this.state["wallpaper"]["mode"].as_str(),
                                Some("playing" | "paused")
                            )
                    }
                    "wall-off" => this.state["prefs"]["wallpaper"]["enabled"] == false,
                    "wall-pause" => this.state["wallpaper"]["manual"] == true,
                    "wall-resume" => this.state["wallpaper"]["manual"] == false,
                    _ => true,
                };
                if !ok {
                    message["error"] = json!(format!("unexpected result in {case}"));
                }
            });
            match result {
                Ok(info) => message["info"] = info,
                Err(error) => message["error"] = json!(error.to_string()),
            }
            commands.post(Reply::Command(message));
        })
        .detach();
        cx.notify();
    }
}

#[cfg(feature = "qa-capture")]
fn capture(case: &str, w: &Window) -> Result<()> {
    ensure!(!case.is_empty() && case.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'));
    let frame = w.render_to_image()?;
    let (width, height) = frame.dimensions();
    ensure!(width > 400 && height > 300, "empty Direct3D buffer");
    let path = std::path::Path::new("target/qa/house");
    std::fs::create_dir_all(path)?;
    frame.save(path.join(format!("{case}.png")))?;
    let first = frame.get_pixel(0, 0);
    ensure!(
        frame
            .pixels()
            .step_by(81)
            .filter(|p| *p != first)
            .take(100)
            .count()
            == 100,
        "blank frame in {case}"
    );
    Ok(())
}
