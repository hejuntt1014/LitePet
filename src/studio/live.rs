//! Optional paid integration test for maintainers. No user profile or
//! conversations are loaded. Previous successful drawings are reused.
use super::*;
use crate::provider::{Auth, Endpoint, Purpose};
use litepet_core::{art, brain};
use std::fs;

#[test]
#[ignore = "uses paid API calls; see docs/testing.md"]
fn live_provider() -> Result<()> {
    let jobs = std::env::var("LITEPET_LIVE_TEST").context("specify exact test jobs")?;
    let qwen = std::env::var("LITEPET_LIVE_PROVIDER").as_deref() == Ok("qwen");
    let output = std::path::PathBuf::from(if qwen {
        "target/qwen-qa"
    } else {
        "target/provider-qa"
    });
    fs::create_dir_all(&output)?;
    let (chat, image) = if qwen {
        use crate::provider::Kind;
        (
            Endpoint {
                provider: Kind::Qwen,
                auth: Auth::Environment,
                base: "https://dashscope.aliyuncs.com/compatible-mode/v1".into(),
                model: "qwen-plus".into(),
                native_alpha: true,
            },
            Endpoint {
                provider: Kind::Qwen,
                auth: Auth::Environment,
                base: "https://dashscope.aliyuncs.com/api/v1".into(),
                model: "qwen-image-2.1-turbo".into(),
                native_alpha: true,
            },
        )
    } else {
        (
            Endpoint {
                auth: Auth::Environment,
                ..Endpoint::default()
            },
            Endpoint {
                auth: Auth::Environment,
                ..Endpoint::default_image()
            },
        )
    };
    let mut draft = Draft::blank();
    draft.prompt="原创圆滚滚的奶油色小仓鼠，头顶一个小叶芽，琥珀色耳朵，短小四肢，双手自然下垂，深棕色明亮圆眼，没有其他物品。".into();
    draft.style = "pixel".into();
    let main = output.join("portrait.png");
    for job in jobs.split(',') {
        if job == "alpha" {
            let raw = fs::read(output.join("portrait.source"))?;
            let input = render::reference_png(&art::decode(&raw)?)?;
            let service = image.connect(Purpose::Image, &chat, "")?;
            let bytes = service.draw(&prompts::alpha_prompt(1), Some(&input), false)?;
            fs::write(output.join("alpha.source"), &bytes)?;
            let asset =
                render::prepare(Slot::portrait(0), bytes).map_err(|e| anyhow::anyhow!("{}", e.error))?;
            fs::write(&main, &asset.png)?;
            println!("reference edit with native alpha accepted");
            continue;
        }
        if job == "package" {
            pack(&output)?;
            continue;
        }
        if job == "household" {
            household_wish(&chat)?;
            continue;
        }
        if job == "game" {
            new_game(&chat)?;
            continue;
        }
        if job == "agent" {
            exercise(&chat)?;
            continue;
        }
        if job == "chat" {
            let answer=chat.connect(Purpose::Chat,&chat,"")?.chat(vec![
                json!({"role":"system","content":brain::INSTRUCTION}),
                json!({"role":"user","content":"你的名字叫团子，可用动作是 wave 和 stretch。以后我连续工作 50 分钟时，伸懒腰提醒我喝水，建立一条习惯。"})
            ])?;
            let reply = brain::parse_reply(&answer.text, 123, &["wave".into(), "stretch".into()], false)?;
            ensure!(
                reply
                    .habits
                    .iter()
                    .any(|r| r.play == "stretch" && r.on == "busy" && r.min == 50),
                "没有得到约定的离线习惯"
            );
            println!(
                "Chat: {} tokens, {} rules, {}",
                answer.tokens,
                reply.habits.len(),
                reply.text
            );
            continue;
        }
        let slot = if job == PORTRAIT {
            Slot::portrait(0)
        } else {
            Slot::row(0, job, true)?
        };
        let raw = output.join(format!("{job}.source"));
        let png = output.join(format!("{job}.png"));
        let data = if raw.is_file() {
            fs::read(&raw)?
        } else {
            let reference = if job == PORTRAIT {
                None
            } else {
                Some(fs::read(&main).context("先验证立绘")?)
            };
            let prompt = prompts::request(&draft, slot, reference.is_some(), "");
            let service = image.connect(Purpose::Image, &chat, "")?;
            let data = service.draw(&prompt, reference.as_deref(), slot.frames > 1)?;
            fs::write(&raw, &data)?;
            data
        };
        let im = art::decode(&data)?;
        println!(
            "{job}: {:?}, transparent pixels {}",
            im.dimensions(),
            im.pixels().filter(|p| p[3] == 0).count()
        );
        let asset = render::prepare(slot, data).map_err(|e| anyhow::anyhow!("{}", e.error))?;
        fs::write(png, &asset.png)?;
        println!("Accepted {} frame(s)", slot.frames);
    }
    Ok(())
}
fn pack(output: &std::path::Path) -> Result<()> {
    use std::time::{Duration, Instant};
    let home = tempfile::tempdir()?;
    let mut s = Studio::open(home.path().into())?;
    for (action, count) in [("studio.generate", 1), ("studio.hatch", 9)] {
        let request = json!({"action":action,"count":1,"calls":count,"prompt":"头上有小叶芽的仓鼠","style":"pixel","persona":{"name":"芽芽","personality":"cheerful","call_user":"主人","catchphrase":"吱吱～"}});
        let batch = s.plan(&request, action)?;
        let mut rows = batch.slots.clone().into_iter();
        let dir = output.to_path_buf();
        s.start(batch, move |_, reference, wide| {
            let slot = rows.next().context("missing row")?;
            ensure!(wide == reference.is_some(), "identity reference");
            Ok(fs::read(dir.join(format!("{}.source", slot.key)))?)
        })?;
        let deadline = Instant::now() + Duration::from_secs(90);
        while s.busy() {
            ensure!(Instant::now() < deadline, "local validation timeout");
            s.poll();
            std::thread::sleep(Duration::from_millis(15));
        }
        ensure!(s.take_attempts() == count, "{}", s.notice);
    }
    let req = json!({"action":"studio.adopt","id":s.draft.id,"revision":s.revision,"confirm":true});
    let adoption = s.action(&req, None)?.context("no completed pet")?;
    let package = crate::packages::export(&adoption.persona, &adoption.book, None)?;
    let reopened = crate::packages::import(&package, "test", false)?;
    assert_eq!(reopened.persona.name, "芽芽");
    let before = adoption.book.atlas()?;
    let after = reopened.book.atlas()?;
    ensure!(
        after.dimensions() == before.dimensions(),
        "sheet dimensions changed"
    );
    for (index, (old, new)) in before.pixels().zip(after.pixels()).enumerate() {
        if old[3] == 0 {
            ensure!(new.0 == [0; 4], "hidden RGB left at pixel {index}");
        } else {
            ensure!(old == new, "visible pixel changed at {index}");
        }
    }
    fs::write(output.join("Yaya.litepet"), package)?;
    fs::write(
        output.join("Yaya.webp"),
        crate::packages::sheet(&adoption.book, true)?,
    )?;
    Ok(())
}
fn exercise(chat: &Endpoint) -> Result<()> {
    use crate::{
        agent::{self, Source},
        store::Vault,
    };
    let temp = tempfile::tempdir()?;
    let (_v, p) = Vault::open(temp.path().to_owned())?;
    let llm = chat.connect(Purpose::Chat, chat, "")?;
    let question =
        "我最喜欢茉莉茶，请记住。以后主人连续工作 50 分钟就伸个懒腰，提醒我喝水。只创建这一条习惯。";
    let turn = agent::assemble(&p, Source::Owner, agent::chat_message(question)?, true, false)?;
    let a = llm.chat(turn.messages)?;
    let d = agent::decision(&p, &a.text, Source::Owner)?;
    println!(
        "{} tokens, {} habits, {} memories",
        a.tokens,
        d.reply.habits.len(),
        d.reply.remember.len()
    );
    ensure!(
        d.reply
            .habits
            .iter()
            .any(|r| r.on == "busy" && r.play == "stretch" && r.min == 50),
        "wrong or missing action"
    );
    ensure!(d.reply.remember.iter().any(|s| s.contains("茉莉")), "no memory");
    for m in d.reply.remember {
        p.log("memory", &m)?;
    }
    drop(p);
    let (_, p) = Vault::open(temp.path().to_owned())?;
    let again = agent::assemble(
        &p,
        Source::Owner,
        agent::chat_message("我最喜欢喝什么？")?,
        true,
        false,
    )?;
    let a = llm.chat(again.messages)?;
    let d = agent::decision(&p, &a.text, Source::Owner)?;
    ensure!(d.reply.text.contains("茉莉"), "recall failed");
    println!("Memory after restart: {}", d.reply.text);
    Ok(())
}
fn household_wish(chat: &Endpoint) -> Result<()> {
    let home = tempfile::tempdir()?;
    let (_, mut p) = crate::store::Vault::open(home.path().into())?;
    p.soul.household.tick(1, true, true, false, true, "cheerful");
    let id = p.soul.household.snapshot(&p.dir)["members"][0]["id"].clone();
    p.soul
        .household
        .command_at(&p.dir, &json!({"action":"house.ask","id":id}))?;
    let job = p
        .soul
        .household
        .next_job_limited(&p.dir, true, true)
        .context("missing wish")?;
    ensure!(job.asset.is_none(), "expected wish only");
    let a = chat
        .connect(Purpose::Chat, chat, "")?
        .chat(crate::agent::wish(&p, &job.prompt)?)?;
    p.soul.household.complete_text(&job, &a.text)?;
    let wish = &p.soul.household.snapshot(&p.dir)["members"][0]["wish"];
    ensure!(
        wish["looks"].as_array().is_some_and(|a| a.len() == 2),
        "missing candidate descriptions"
    );
    println!(
        "Household: {} tokens, selected species {}, two looks",
        a.tokens, wish["species"]
    );
    Ok(())
}
fn new_game(chat: &Endpoint) -> Result<()> {
    use crate::games;
    let tmp = tempfile::tempdir()?;
    let mut games = games::Games::default();
    let mut run = games::Runtime::default();
    let pet = games::Pet {
        name: "芽芽",
        owner: "朋友",
        mood: 70.,
        energy: 78.,
        level: 1,
        personality: "cheerful",
    };
    let before = games.ids();
    run.handle(&mut games,tmp.path(),pet,&json!({"action":"game.build","idea":"原创小挑战：主人在五颗瓜子里点选一颗，芽芽同步选择，看看能否默契地选中同一颗。单局结束可重来。纯 HTML 离线。"}),||chat.connect(Purpose::Chat,chat,""))?;
    let mut note = String::new();
    let mut tokens = 0;
    while run.busy() {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let effects = run.poll(&mut games, tmp.path());
        if let Some(msg) = effects.toast {
            note = msg;
        }
        tokens += effects.tokens;
    }
    let id = games
        .ids()
        .into_iter()
        .find(|id| !before.contains(id))
        .with_context(|| format!("game not installed: {note}"))?;
    run.handle(
        &mut games,
        tmp.path(),
        pet,
        &json!({"action":"game.open","id":id}),
        || bail!("unexpected extra request"),
    )?;
    ensure!(run.playing(), "game did not open");
    let info = run.snapshot(&games);
    let html = info["session"]["html"].as_str().context("game page missing")?;
    ensure!(
        html.contains("pet.end") && html.contains("Content-Security-Policy"),
        "missing game integration"
    );
    println!(
        "Game: {tokens} tokens, {} bytes, {}",
        html.len(),
        info["session"]["game"]["name"]
    );
    Ok(())
}
