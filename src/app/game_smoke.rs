//! Debug-only integration pass for the three bundled games. The windows,
//! scores and model cache belong exclusively to the isolated smoke run.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Check,
    Fold,
    Expand,
    Close,
}

const STEPS: &[(&str, &str, Phase)] = &[
    ("gomoku", "gomoku", Phase::Open),
    ("gomoku", "collapse", Phase::Fold),
    ("gomoku", "expand", Phase::Expand),
    ("gomoku", "close", Phase::Close),
    ("tictactoe", "tictactoe", Phase::Open),
    ("tictactoe", "ticclose", Phase::Close),
    ("a3", "cards", Phase::Open),
    ("a3", "machines", Phase::Check),
    ("a3", "deal", Phase::Check),
    ("a3", "cardexit", Phase::Close),
    ("a3", "cardresume", Phase::Open),
    ("a3", "cardplay", Phase::Check),
    ("a3", "cardfold", Phase::Fold),
    ("a3", "cardexpand", Phase::Expand),
    ("a3", "cardfinish", Phase::Check),
    ("a3", "carddone", Phase::Close),
];

pub(super) struct GameSmoke {
    index: usize,
    next: Instant,
    began: Option<Instant>,
    probed: bool,
    waiting: bool,
    sound: bool,
    audible: bool,
}

impl Default for GameSmoke {
    fn default() -> Self {
        Self {
            index: 0,
            next: Instant::now(),
            began: None,
            probed: false,
            waiting: false,
            audible: false,
            sound: false,
        }
    }
}

impl GameSmoke {
    fn advance(&mut self) {
        self.index += 1;
        self.next = Instant::now() + Duration::from_millis(330);
        self.began = None;
        self.probed = false;
        self.waiting = false;
    }

    pub(super) fn step(&mut self, app: &mut App) -> Result<bool> {
        if self.index == 0 && self.began.is_none() {
            ensure!(
                std::env::args_os().any(|v| v == "--smoke"),
                "Game smoke requires an isolated profile"
            );
            self.sound = std::env::args_os().any(|v| v == "--exercise-sound");
        }
        let Some(&(id, stage, phase)) = STEPS.get(self.index) else {
            ensure!(app.player.is_none() && !app.games.playing(), "Game did not close");
            let scores = serde_json::to_value(&app.pet.soul.games)?;
            let cards = &scores["scores"]["a3"];
            ensure!(cards["played"] == 1, "A3 match did not settle exactly once");
            ensure!(
                cards["saved"]["active"].is_null()
                    && cards["saved"]["history"].as_array().is_some_and(|h| h.len() == 1),
                "A3 did not persist the settled match"
            );
            return Ok(true);
        };
        let now = Instant::now();
        if let Some(player) = &app.player {
            player.panel.check_isolation()?;
            if self.sound
                && !self.audible
                && matches!(stage, "machines" | "deal" | "cardplay" | "cardfinish")
                && (stage != "cardfinish"
                    || now.saturating_duration_since(self.next) >= Duration::from_secs(3))
                && player.panel.playing_audio()?
            {
                self.audible = true;
            }
        }
        if now < self.next {
            return Ok(false);
        }
        let began = *self.began.get_or_insert(now);
        let limit = if stage == "cardfinish" { 190 } else { 55 };
        if !self.probed
            && now.duration_since(began) >= Duration::from_secs(limit - 10)
            && let Some(player) = &app.player
        {
            eprintln!("Waiting for game smoke step {stage}");
            player.panel.probe();
            self.probed = true;
        }
        ensure!(
            now.duration_since(began) < Duration::from_secs(limit),
            "Game smoke timed out at {stage}"
        );

        if phase == Phase::Close {
            if let Some(player) = &app.player {
                if !self.waiting {
                    if stage == "cardexit" {
                        let scores = serde_json::to_value(&app.pet.soul.games)?;
                        ensure!(
                            scores["scores"]["a3"]["saved"]["active"]["match"].is_object(),
                            "Missing saved hand before restart"
                        );
                    }
                    if self.sound && id == "a3" {
                        ensure!(self.audible, "No WebView2 playback before {stage}");
                    }
                    player
                        .panel
                        .evaluate("LP.send('game.close',{session:LP.state.games.session.key})");
                    self.waiting = true;
                }
            } else {
                ensure!(!app.games.playing(), "Orphaned game after {stage}");
                self.advance();
            }
            return Ok(false);
        }

        if phase == Phase::Open && app.player.is_none() && !self.waiting {
            app.open_game(&json!({"action":"game.open","id":id}))?;
            app.player
                .as_ref()
                .context("Could not create game")?
                .panel
                .check_isolation()?;
            return Ok(false);
        }
        let player = app.player.as_ref().context("Game closed during smoke test")?;
        if self.waiting || !player.panel.ready {
            return Ok(false);
        }
        if phase == Phase::Fold {
            player.panel.evaluate("LP.send('player.collapse')");
        } else if phase == Phase::Expand {
            // Exercise the same restoration path as the native library.
            app.focus_game();
        }
        let player = app.player.as_ref().context("Missing game after layout change")?;
        player.panel.check_isolation()?;
        let options =
            json!({"step":self.index,"id":id,"stage":stage,"sound":self.sound,"folded":phase==Phase::Fold});
        self.waiting = true;
        player.panel.evaluate(&format!("({PROBE})({options})"));
        Ok(false)
    }

    pub(super) fn ack(&mut self, msg: &Value, player: Option<&native::Player>) -> Result<()> {
        if msg["gameSmoke"] != true {
            return Ok(());
        }
        if let Some(error) = msg["error"].as_str().filter(|s| !s.is_empty()) {
            bail!("Game browser error: {error}")
        }
        let Some(&(id, stage, phase)) = STEPS.get(self.index) else {
            return Ok(());
        };
        if !self.waiting || phase == Phase::Close || msg["step"].as_u64() != Some(self.index as u64) {
            return Ok(());
        }
        let panel = &player.context("Game acknowledgement without a player")?.panel;
        panel.check_isolation()?;
        ensure!(
            msg["stage"] == stage
                && msg["id"] == id
                && msg["visible"] == true
                && msg["overflow"].as_u64().is_some_and(|n| n <= 2),
            "Invalid game state at {stage}"
        );
        if stage == "cardfinish" {
            ensure!(
                msg["modelRequests"].as_u64().is_some_and(|n| n > 0),
                "No native A3 inference responses"
            );
        }
        if self.sound {
            if stage == "cardexpand" {
                self.audible = false;
            }
            if matches!(stage, "cards" | "cardresume") {
                let click = serde_json::from_value::<[f64; 2]>(msg["click"].clone())?;
                // This dispatches only to the offscreen WebView. No global input.
                panel.click_in_game(click)?;
                self.audible = false;
            }
        }
        println!("Game smoke {stage} passed");
        self.advance();
        Ok(())
    }
}

// Wait for a real mounted frame. The A3 test responder is injected solely by
// games::package into the bundled page in a debug --smoke process.
const PROBE: &str = r#"({step,id,stage,sound,folded})=>{
    const started=performance.now();
    const table=['cards','machines','deal','cardresume','cardplay','cardfinish'].includes(stage);
    let result;
    function listener(event){
        if(event.isTrusted && event.origin==='null' &&
           event.source===document.querySelector('.gp-holder iframe')?.contentWindow &&
           event.data?.litepetCardsOk===stage) result=event.data;
    }
    if(table)window.addEventListener('message',listener);
    function done(error,click){
        clearInterval(timer);
        window.removeEventListener('message',listener);
        const page=document.getElementById('page');
        LP.send('qa',{gameSmoke:true,step,id,stage,error,click,visible:!error,
            modelRequests:result?.models?.length,overflow:Math.max(0,page.scrollWidth-page.clientWidth)});
    }
    const timer=setInterval(()=>{
        const root=document.querySelector('.gp-window');
        const frame=root?.querySelector('.gp-holder iframe');
        if(root?.querySelector('.gp-failed:not([hidden])'))return done('Game page failed at '+stage);
        if(!LP.state.player||LP.state.page!=='games'||!frame||root.dataset.ready!=='true')return;
        if(LP.state.games.session?.game.id!==id || document.querySelector('#caption,#sidebar') ||
            !frame.sandbox.contains('allow-scripts') || frame.sandbox.length!==1) return done('Invalid game container');
        if(root.classList.contains('gp-collapsed')!==folded)return;
        if(['cardfold','cardexpand'].includes(stage) && performance.now()-started<650)return;
        const bounds=frame.getBoundingClientRect();
        const visible=selector=>root.querySelector(selector)?.getBoundingClientRect().width>0;
        if(!visible('.gp-title') || !visible('.gp-speech') || !visible('.gp-head,.gp-sprite') ||
            Math.abs(bounds.width/bounds.height-frame.width/frame.height)>.005)return done('Invalid game geometry');
        if(folded!==(getComputedStyle(frame).visibility==='hidden'))return;
        if(!table)return done();
        if(!result){
            frame.contentWindow.postMessage({litepetSmoke:'cards',step:stage,sound},'*');
            return;
        }
        if(result.error||result.fallback||!result.native||Math.abs(bounds.width/bounds.height-16/9)>.005){
            return done(result.error||'A3 stage or bridge failed');
        }
        if(sound && ['deal','cardplay','cardfinish'].includes(stage)){
            const meter=result.output;
            if(!meter?.clicks||!meter.plays||!(meter.peak>.001)||meter.state!=='running'||
                (stage==='cardfinish'&&!meter.restored))return done('Missing A3 playback at '+stage);
        }
        const point=result.pointer;
        const click=point && point.length===2 && point.every(x=>x>0&&x<1)
            ?[bounds.x+bounds.width*point[0],bounds.y+bounds.height*point[1]]:null;
        done(undefined,click);
    },200);
}"#;
