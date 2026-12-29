//! Only host-created IDs and version numbers can ever enter a path. The database
//! names the active and previous immutable versions of each game.
use std::{
    borrow::Cow,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::LazyLock,
};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{Pet, clip, line};

const PAGE_MAX: usize = 512 * 1024;
const BRIDGE: &str = include_str!("../../assets/games/bridge.js");
const CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; media-src data:; connect-src 'none'; frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; worker-src 'none'";
pub(super) const MAKER: &str = include_str!("../../assets/games/game-maker.md");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Manifest {
    pub id: String,
    pub version: u32,
    pub name: String,
    pub icon: String,
    pub about: String,
    pub help: String,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub(super) struct Slot {
    pub game: Manifest,
    pub previous: Option<Manifest>,
}

pub(super) struct Delivery {
    pub game: Manifest,
    pub html: String,
}

macro_rules! builtin {
    ($id:literal) => {{
        let meta = include_str!(concat!("../../assets/games/", $id, "/game.json"));
        let page = include_str!(concat!("../../assets/games/", $id, "/index.html"));
        (
            serde_json::from_str::<Manifest>(meta).expect("bad built-in game"),
            page,
        )
    }};
}

pub(super) static BUILTINS: LazyLock<[(Manifest, &'static str); 3]> =
    LazyLock::new(|| [builtin!("gomoku"), builtin!("tictactoe"), builtin!("a3")]);

pub(super) fn custom_id() -> String {
    format!("g-{}", &Uuid::new_v4().simple().to_string()[..20])
}

fn file_path(dir: &Path, id: &str, version: u32) -> Result<PathBuf> {
    ensure!(
        id.strip_prefix("g-").is_some_and(|suffix| suffix.len() == 20
            && suffix
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
            && version > 0,
        "游戏编号无效"
    );
    let folder = dir.join("games");
    if !folder.try_exists()? {
        fs::create_dir(&folder).context("无法创建小游戏目录")?;
    }
    let meta = fs::symlink_metadata(&folder)?;
    ensure!(meta.is_dir() && !linked(&meta), "小游戏目录无效");
    Ok(folder.join(format!("{id}-{version}.html")))
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

impl Manifest {
    pub fn builtin(&self) -> bool {
        BUILTINS.iter().any(|(m, _)| self.id == m.id)
    }

    pub fn read(&self, dir: &Path) -> Result<Cow<'static, str>> {
        if let Some((_, html)) = BUILTINS.iter().find(|(m, _)| self.id == m.id) {
            return Ok(Cow::Borrowed(*html));
        }
        let path = file_path(dir, &self.id, self.version)?;
        let meta = fs::symlink_metadata(&path).context("找不到这个游戏的文件")?;
        ensure!(
            meta.is_file() && !linked(&meta) && meta.len() <= PAGE_MAX as u64,
            "游戏文件无效"
        );
        let page = fs::read_to_string(path).context("无法读取这个游戏")?;
        validate(&page)?;
        Ok(Cow::Owned(page))
    }

    pub fn remove(&self, dir: &Path) -> Result<()> {
        let path = file_path(dir, &self.id, self.version)?;
        if path.try_exists()? {
            ensure!(!linked(&fs::symlink_metadata(&path)?), "游戏文件无效");
            fs::remove_file(path).context("无法删除这个游戏")?;
        }
        Ok(())
    }

    pub fn document(&self, page: &str, pet: Pet, saved: &Value) -> String {
        let info = json!({
            "name":clip(pet.name,40), "owner":clip(pet.owner,40), "lang":"zh",
            "mood":pet.mood.round(), "energy":pet.energy.round(), "level":pet.level,
            "game":{"id":self.id,"version":self.version}, "saved":saved,
        })
        .to_string()
        .replace('<', "\\u003c")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
        // Apply CSP and define the bridge *before* any markup the model supplies.
        // Never splice into a head tag discovered by searching untrusted markup.
        // The trusted window supplies three CSS colours from the pet portrait.
        // The placeholder precedes all user strings, even the saved game.
        let theme = r##"{"accent":"#9b7fd6","soft":"#e9e3f6","ink":"#3b3051"}"##;
        let params = format!("{{theme:/*LP_THEME*/null ?? {theme}, ...{info}}}");
        let script = BRIDGE.replace("__LITEPET_INFO__", &params);
        // Both the manifest and the static document must be the bundled A3.
        // Custom games cannot request capabilities through their display name.
        let table = self.id == "a3"
            && BUILTINS
                .iter()
                .any(|(m, raw)| m == self && std::ptr::eq(*raw, page));
        let local = if table {
            concat!(
                "<script>",
                include_str!("../../assets/games/a3-bridge.js"),
                "</script>"
            )
        } else {
            ""
        };
        let csp = if table {
            format!("{CSP}; font-src data:")
        } else {
            CSP.to_string()
        };
        let document = format!(
            r#"<!doctype html><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="{csp}"><meta name="referrer" content="no-referrer"><script>{script}</script>{local}{page}"#
        );
        #[cfg(debug_assertions)]
        if table && std::env::args().any(|arg| arg == "--smoke") {
            let mut document = document;
            let at = document.rfind("</body>").unwrap_or(document.len());
            document.insert_str(
                at,
                concat!("<script>", include_str!("../app/a3_smoke.js"), "</script>"),
            );
            return document;
        }
        document
    }
}

impl Delivery {
    pub fn parse(raw: &str, id: &str, version: u32) -> Result<Self> {
        let raw = raw.trim_start_matches('\u{feff}').trim();
        ensure!(raw.len() <= PAGE_MAX + 4096, "游戏过大，请简化玩法再试");
        let (envelope, html) = unpack(raw)?;
        let manifest = envelope.get("manifest").unwrap_or(&envelope);
        validate(&html)?;
        let name = line(manifest, "name", 16);
        ensure!(!name.is_empty(), "游戏缺少名称，请重试");
        let icon = line(manifest, "icon", 8);
        let about = line(manifest, "about", 80);
        let help = line(manifest, "help", 400);
        let game = Manifest {
            id: id.to_owned(),
            version,
            name,
            icon: if icon.is_empty() { "🎮".into() } else { icon },
            help: if help.is_empty() { about.clone() } else { help },
            about,
            width: manifest["width"].as_u64().unwrap_or(560).clamp(320, 960) as u32,
            height: manifest["height"].as_u64().unwrap_or(400).clamp(220, 680) as u32,
        };
        Ok(Self { game, html })
    }

    pub fn publish(self, dir: &Path) -> Result<Manifest> {
        let target = file_path(dir, &self.game.id, self.game.version)?;
        // Never follow an existing path. A failed or stopped job must not
        // alter the playable version or any save belonging to it.
        let mut page = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&target)
            .context("无法保存游戏文件，请检查可用空间和文件权限")?;
        let result = page
            .write_all(self.html.as_bytes())
            .and_then(|()| page.sync_all());
        drop(page);
        if let Err(e) = result {
            let _ = fs::remove_file(&target);
            return Err(e).context("写入游戏文件失败");
        }
        Ok(self.game)
    }
}

// Besides the requested manifest + page, accept a JSON envelope, Markdown
// fences and a standalone titled HTML document. Never trust supplied paths.
fn unpack(raw: &str) -> Result<(Value, String)> {
    let lower = raw.to_ascii_lowercase();
    let page = lower.find("<!doctype html").or_else(|| lower.find("<html"));
    if let Some(start) = page
        && raw.find('{').is_none_or(|i| start < i)
    {
        let title = lower
            .find("<title>")
            .map(|i| i + 7)
            .and_then(|i| lower[i..].find("</title>").map(|end| &raw[i..i + end]))
            .context("游戏缺少名称，请重试")?;
        return Ok((json!({"name":title}), complete_page(&raw[start..])?));
    }
    let start = raw.find('{').context("没有收到游戏说明，请重试")?;
    let mut stream = serde_json::Deserializer::from_str(&raw[start..]).into_iter::<Value>();
    let envelope = stream
        .next()
        .context("没有收到游戏说明")?
        .context("游戏说明格式不完整，请重试")?;
    let rest = &raw[start + stream.byte_offset()..];
    let html = envelope["html"]
        .as_str()
        .or_else(|| rest.find('<').map(|i| &rest[i..]))
        .context("没有收到游戏内容，请重试")?;
    let html = complete_page(html)?;
    Ok((envelope, html))
}

fn complete_page(raw: &str) -> Result<String> {
    let end = raw
        .to_ascii_lowercase()
        .rfind("</html>")
        .context("游戏页面不完整，请简化玩法再试")?;
    Ok(raw[..end + 7].trim().to_owned())
}

pub(super) fn validate(html: &str) -> Result<()> {
    ensure!(html.len() <= PAGE_MAX, "游戏文件过大");
    let lower = html.to_ascii_lowercase();
    ensure!(
        lower.trim_start().starts_with('<')
            && lower.contains("<script")
            && lower.contains("</script>")
            && lower.trim_end().ends_with("</html>")
            && lower.contains("pet.end"),
        "游戏缺少完整页面或结算功能，请简化玩法再试"
    );
    // Early diagnostics for common unusable outputs. Isolation does not rely
    // on this check: the sandbox, CSP and host-owned channel are mandatory.
    let compact: String = lower.chars().filter(|c| !c.is_whitespace()).collect();
    ensure!(
        ![
            "<iframe",
            "<frame",
            "<embed",
            "<object",
            "<base",
            "<form",
            "<link",
            "<metahttp-equiv",
            "<scriptsrc=",
            "window.open(",
            "chrome.webview",
            "window.ipc",
            "parent.postmessage",
            "navigator.sendbeacon(",
            "fetch(",
            "xmlhttprequest",
            "newwebsocket(",
            "rtcpeerconnection",
            "newworker(",
            "eval(",
            "newfunction(",
            "localstorage",
            "sessionstorage",
            "location.href",
            "location.replace(",
            "file://"
        ]
        .iter()
        .any(|term| compact.contains(term)),
        "游戏包含不支持的外部访问或脚本，请改为离线玩法"
    );
    Ok(())
}
