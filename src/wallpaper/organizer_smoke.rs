//! Exercise the real organizer WebView and desktop IPC with an off-screen
//! private host and test-only directory, never the user's Explorer or files.
use super::super::fixture::fixture;
use super::*;
use anyhow::Context;
use std::{fs, path::PathBuf};
use uuid::Uuid;

fn evaluate(surface: &Surface, script: &str) -> Result<Value> {
    let state = Arc::new(OnceLock::new());
    let other = Arc::clone(&state);
    surface.inspect_board(script, move |s| {
        let _ = other.set(s);
    })?;
    wait_until(|| Ok(state.get().is_some()))?;
    Ok(serde_json::from_str(state.get().unwrap())?)
}

fn pump_until(surface: &mut Surface, script: &str) -> Result<()> {
    wait_until(|| {
        surface.pump(Instant::now())?;
        Ok(surface.painted() && evaluate(surface, script)? == true)
    })
}

fn mount(home: &Path, folder: &Path, host: Host, display: Display) -> Result<Surface> {
    let mut surface = Surface::open(home, host, display, true, Some(folder))?;
    surface.set_climate(&json!({
       "atmosphere":{"time":"sunset","season":"autumn","kind":"cloud","cloud":0.5,"wind":0.3},
       "weather":{"time":"sunset","season":"autumn","mode":"cloud"},
       "badge":{"place":"海湾","current":{"temperature":18.5,"min":16,"max":24,"label":"多云"}}
    }));
    surface.set_scene(
        "sea-train",
        Some(&themes::for_season("sea-train", "autumn")),
        Quality::Standard,
    );
    wait_until(|| {
        surface.pump(Instant::now())?;
        Ok(surface.painted())
    })?;
    ensure!(
        surface.window.placed()
            && surface.window.organizer
            && unsafe { IsWindowEnabled(surface.window.hwnd) } != 0,
        "organizer did not mount over fixture"
    );
    ensure!(
        evaluate(
            &surface,
            "!!document.querySelector('#desk .od-item') && !!document.querySelector('.lp-weather-badge')"
        )? == true,
        "missing organizer or weather"
    );
    Ok(surface)
}

const HELPERS: &str = r#"(()=>{
  const root=document.querySelector('#desk');
  window.blank=()=>root.dispatchEvent(new MouseEvent('contextmenu',{bubbles:true,button:2,clientX:innerWidth*.48,clientY:180}));
  window.choose=s=>[...root.querySelectorAll('.od-command')].find(b=>b.textContent.startsWith(s))?.click();
  window.nameEdit=s=>{const el=root.querySelector('.od-edit');if(!el)return false;
    el.value=s;el.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));return true};
  return root.querySelectorAll('.od-item').length;
})()"#;

fn mouse_drag(surface: &mut Surface, selector: &str, dx: f64, dy: f64) -> Result<()> {
    let start = evaluate(
        surface,
        &format!(
            r#"(()=>{{
        const selector={};
        const node = document.querySelector(selector);if(!node)return null;
        const b=node.getBoundingClientRect();
        return [b.left+b.width/2,selector.endsWith('.od-list')?b.bottom-9:b.top+b.height/2];
    }})()"#,
            json!(selector)
        ),
    )?;
    let [x, y]: [f64; 2] = serde_json::from_value(start).context("missing drag target")?;
    for (kind, x, y, buttons) in [
        ("mouseMoved", x, y, 0),
        ("mousePressed", x, y, 1),
        ("mouseMoved", x + dx / 2., y + dy / 2., 1),
        ("mouseMoved", x + dx, y + dy, 1),
        ("mouseReleased", x + dx, y + dy, 0),
    ] {
        surface.board_input(kind, x, y, buttons)?;
        let t = Instant::now();
        wait_until(|| {
            surface.pump(Instant::now())?;
            Ok(t.elapsed().as_millis() >= 85)
        })?;
    }
    Ok(())
}
const BOX_METRICS: &str = "(()=>{const b=document.querySelector('.od-box').getBoundingClientRect();return [b.x,b.y,b.width,b.height]})()";

fn metrics(surface: &Surface) -> Result<[i32; 4]> {
    let a: [f64; 4] = serde_json::from_value(evaluate(surface, BOX_METRICS)?)?;
    Ok(a.map(|v| v.round() as i32))
}
fn check_geometry(surface: &mut Surface) -> Result<()> {
    let [x, y, w, h] = metrics(surface)?;
    // In particular, the *second* drag used to be interrupted by MoveFocus.
    mouse_drag(surface, ".od-box .od-grip", 43., 37.)?;
    ensure!(
        metrics(surface)? == [x, y, w + 43, h + 37],
        "bottom-right drag failed"
    );
    mouse_drag(surface, ".od-box .od-grip", 22., 29.)?;
    ensure!(
        metrics(surface)? == [x, y, w + 65, h + 66],
        "repeated bottom-right drag failed"
    );
    mouse_drag(surface, ".od-box .od-title", 51., 48.)?;
    ensure!(
        metrics(surface)? == [x + 51, y + 48, w + 65, h + 66],
        "title drag failed"
    );
    mouse_drag(surface, ".od-box .od-list", 33., 29.)?;
    ensure!(
        metrics(surface)? == [x + 84, y + 77, w + 65, h + 66],
        "empty space drag failed"
    );
    let before = metrics(surface)?;
    for edge in ["n", "e", "s", "w", "nw", "se", "sw", "ne"] {
        let [x, y, w, h] = metrics(surface)?;
        let dx = if edge.contains('w') { 13 } else { 0 };
        let dy = if edge.contains('n') { 11 } else { 0 };
        let dw = if edge.contains('e') { 13 } else { -dx };
        let dh = if edge.contains('s') { 11 } else { -dy };
        mouse_drag(surface, &format!(".od-box [data-edge={edge}]"), 13., 11.)?;
        let after = metrics(surface)?;
        ensure!(
            after == [x + dx, y + dy, w + dw, h + dh],
            "edge {edge} failed, got {after:?}"
        );
    }
    let after = metrics(surface)?;
    ensure!(before[2..] == after[2..], "opposite edges drifted");
    pump_until(
        surface,
        r#"!!document.querySelector('.od-box .bx-glass[data-bx-lens]') && document.fonts.check('18px BoxTitle')"#,
    )?;
    let changed = evaluate(
        surface,
        r##"(()=>{
        const group=document.querySelector('.od-box');
        group.querySelector('[aria-label="格子设置"]').click();
        choose('大小与外观');
        const editor=document.querySelector('.bx-editor');
        if(!editor)return false;
        editor.querySelector('[data-tint="#dcd4ff"]').click();
        const field=editor.querySelector('[data-size=w]');
        field.value='383';field.dispatchEvent(new Event('change',{bubbles:true}));
        editor.querySelector('.bx-done').click();
        return true;
    })()"##,
    )?;
    ensure!(changed == true, "custom group editor missing");
    pump_until(surface, "document.querySelector('.od-box').offsetWidth===383")?;
    println!(
        "WebView2 verified repeated resize, title drag, empty space drag, eight directions, lens and custom dimensions."
    );
    Ok(())
}
pub fn organizer() -> Result<()> {
    let _timer = Timer(unsafe { SetTimer(null_mut(), 0, 35, None) });
    ensure!(_timer.0 != 0, "no timer");
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/qa")
        .join(format!("board-{}", Uuid::new_v4()));
    let folder = home.join("desktop");
    fs::create_dir_all(&folder)?;
    for name in [
        "出行计划.txt",
        "照片.png",
        "便签.txt",
        "工作记录.docx",
        "读书清单.xlsx",
        "笔记.pdf",
        "收藏.zip",
    ] {
        fs::write(folder.join(name), b"local test")?;
    }
    fs::create_dir(folder.join("旅行"))?;
    let (parent, host, display) = fixture(1960, 1160)?;
    let mut surface = mount(&home, &folder, host, display)?;
    let count = evaluate(&surface, HELPERS)?.as_i64().unwrap_or(0);
    ensure!(count == 8, "unexpected desktop item count: {count}");
    check_geometry(&mut surface)?;
    ensure!(
        evaluate(&surface, "blank();choose('新建格子');nameEdit('海上旅行')")? == true,
        "group creation"
    );
    pump_until(
        &mut surface,
        "document.querySelector('#desk').textContent.includes('海上旅行')",
    )?;
    evaluate(&surface, "blank();choose('新建');choose('文本文档');true")?;
    pump_until(&mut surface, "!!document.querySelector('#desk .od-edit')")?;
    ensure!(evaluate(&surface, "nameEdit('清晨.txt')")? == true, "name edit");
    pump_until(
        &mut surface,
        "[...document.querySelectorAll('.od-name')].some(n=>n.textContent==='清晨.txt')",
    )?;
    ensure!(folder.join("清晨.txt").is_file(), "native file rename");
    surface.set_pause(Pause::User)?;
    let a = info(&surface)?;
    fs::write(folder.join("午后.txt"), b"fixture")?;
    pump_until(
        &mut surface,
        "[...document.querySelectorAll('.od-name')].some(n=>n.textContent==='午后.txt')",
    )?;
    ensure!(
        a[2] == info(&surface)?[2],
        "file updates resumed a paused animation"
    );
    surface.set_pause(Pause::No)?;
    evaluate(
        &surface,
        "blank();choose('季节');[...document.querySelectorAll('.od-choice')].find(b=>b.textContent==='雪')?.click();true",
    )?;
    wait_until(|| {
        surface.pump(Instant::now())?;
        Ok(surface
            .take_requests()
            .iter()
            .any(|req| matches!(req,Request::Weather(msg) if msg["mode"]=="snow")))
    })?;
    let old = surface.window.hwnd;
    drop(surface);
    ensure!(unsafe { IsWindow(old) } == 0, "the test view survived teardown");
    let mut next = mount(&home, &folder, host, display)?;
    ensure!(
        evaluate(&next, HELPERS)?.as_i64() == Some(10),
        "wrong item count after restart"
    );
    ensure!(
        evaluate(
            &next,
            r#"[...document.querySelectorAll('.od-box')].some(n=>n.offsetWidth===383&&n.style.getPropertyValue('--bx-color')==='220 212 255')"#
        )? == true,
        "individual dimensions and tint were not persisted"
    );
    ensure!(
        evaluate(
            &next,
            "document.querySelector('#desk').textContent.includes('海上旅行')"
        )? == true,
        "missing saved layout"
    );
    evaluate(&next, "blank();choose('恢复系统图标');true")?;
    wait_until(|| {
        next.pump(Instant::now())?;
        Ok(next
            .take_requests()
            .iter()
            .any(|req| matches!(req, Request::Disable)))
    })?;
    drop(next);
    ensure!(
        unsafe { IsWindow(parent.0) } != 0,
        "the harness parent must remain intact"
    );
    println!(
        "Isolated desktop passed: grouping, file creation, rename, background refresh, paused input, weather, restart and detach."
    );
    Ok(())
}
