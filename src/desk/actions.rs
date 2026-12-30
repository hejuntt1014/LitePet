use super::{
    Desk, Event, create,
    files::{self, Entry, Root},
    layout,
    portable::Portable,
    shell::{self, Clipboard, MenuAction},
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    thread,
};
use windows_sys::Win32::Foundation::HWND;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Command {
    #[serde(rename = "do")]
    op: String,
    paths: Vec<String>,
    path: String,
    name: String,
    kind: String,
    to: String,
    effect: String,
    page: String,
}

fn opaque(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn landing(names: Vec<String>) -> Value {
    json!({"landing":names.into_iter().map(|s|files::display(Path::new(&s),false)).collect::<Vec<_>>()})
}

pub(super) struct Staged {
    pub sequence: u32,
    pub cut: bool,
    pub entries: Vec<Entry>,
}

impl Staged {
    pub fn owns_cut(&self, sequence: u32) -> bool {
        self.cut && sequence != 0 && self.sequence == sequence
    }

    // The life of an ID in the current snapshot is independent of the
    // clipboard: recheck the original identity even after a directory refresh.
    pub fn verify(&self, paths: &[PathBuf], cut: bool, sequence: u32) -> Result<()> {
        ensure!(
            self.sequence == sequence && sequence != 0,
            "剪贴板已变化，请重新复制或剪切"
        );
        let set: BTreeSet<_> = paths.iter().collect();
        ensure!(
            cut == self.cut
                && paths.len() == set.len()
                && self.entries.len() == set.len()
                && self.entries.iter().all(|e| set.contains(&e.path)),
            "剪贴板内容已变化，请重新复制"
        );
        for entry in &self.entries {
            entry.verify()?;
        }
        Ok(())
    }
}

impl Desk {
    fn mine(&self) -> Result<&Root> {
        self.current.mine.as_ref().context("正在读取桌面，请稍后再试")
    }
    fn item(&self, id: &str) -> Result<&Entry> {
        ensure!(opaque(id), "无效的桌面项目编号");
        self.indexed(id).context("项目已经变化，请刷新")
    }
    fn resolve(&self, ids: &[String]) -> Result<Vec<Entry>> {
        ensure!((1..=512).contains(&ids.len()), "请选择 1 至 512 个项目");
        let mut seen = BTreeSet::new();
        ids.iter()
            .map(|id| {
                ensure!(seen.insert(id), "重复的桌面项目");
                let entry = self.item(id)?;
                Ok(entry.clone())
            })
            .collect()
    }
    fn selection(&self, ids: &[String]) -> Result<Vec<Entry>> {
        let entries = self.resolve(ids)?;
        for e in &entries {
            e.verify()?;
        }
        Ok(entries)
    }
    pub(super) fn expire_staged(&mut self, sequence: u32) -> bool {
        self.staged
            .take_if(|old| sequence != 0 && sequence != old.sequence)
            .is_some_and(|old| old.cut)
    }

    fn cancel_cut(&mut self, owner: HWND) -> Result<Vec<Value>> {
        if let Some(staged) = &self.staged
            && staged.cut
        {
            let seq = shell::clipboard_sequence();
            ensure!(seq != 0, "剪贴板正忙，请稍后再试");
            if staged.owns_cut(seq) {
                ensure!(
                    shell::finish_cut(owner, seq) || shell::clipboard_sequence() != seq,
                    "暂时无法取消剪切，请稍后再试"
                );
            }
            self.staged = None;
        }
        Ok(vec![json!({"cut":[]})])
    }
    fn created(&mut self, entry: Entry, edit: bool) -> Vec<Value> {
        let id = entry.id.clone();
        let mut result = vec![json!({"landing":[entry.name]})];
        self.current.entries.push(entry);
        result.extend(self.changed());
        if edit {
            result.push(json!({"rename":id}));
        }
        self.request(false);
        result
    }
    fn rename(&mut self, id: &str, name: &str) -> Result<Vec<Value>> {
        let entry = self.item(id)?.rename(name)?;
        let old = self
            .current
            .entries
            .iter_mut()
            .find(|e| e.id == id)
            .context("项目已经变化")?;
        *old = entry;
        self.request(false);
        Ok(self.changed())
    }
    fn target(&self, to: &str) -> Result<Root> {
        if to.is_empty() {
            Ok(self.mine()?.clone())
        } else {
            self.item(to)?.destination()
        }
    }
    pub(super) fn verify_paste(&self, paths: &[PathBuf], cut: bool, seq: u32, owned: bool) -> Result<()> {
        if owned {
            self.staged
                .as_ref()
                .context("请重新复制或剪切文件")?
                .verify(paths, cut, seq)?;
        } else {
            ensure!(
                self.staged.as_ref().is_none_or(|last| last.sequence != seq),
                "剪贴板标记无效，请重新复制或剪切"
            );
        }
        Ok(())
    }
    fn paste(&mut self, owner: HWND, to: &str) -> Result<Vec<Value>> {
        let root = self.target(to)?;
        let _pin = root.pin()?;
        let mut messages = match shell::clipboard(owner)? {
            Clipboard::Image(data) => {
                let entry = create::image(&root, &data)?;
                if to.is_empty() {
                    self.created(entry, false)
                } else {
                    vec![]
                }
            }
            Clipboard::Files {
                paths,
                cut,
                sequence: seq,
                owned,
            } => {
                ensure!(!paths.is_empty() && paths.len() <= 512, "剪贴板项目数量无效");
                self.verify_paste(&paths, cut, seq, owned)?;
                for path in &paths {
                    if let Some(entry) = self
                        .current
                        .entries
                        .iter()
                        .find(|e| e.root.is_some() && e.path == *path)
                    {
                        entry.verify()?;
                    } else {
                        files::local_external(path)?;
                    }
                    ensure!(!cut || path.parent() != Some(&root.path), "项目已在目标文件夹中");
                }
                let names = shell::transfer(owner, &paths, &root.path, cut)?;
                ensure!(names.len() == paths.len(), "部分项目尚未粘贴，请检查目标文件夹");
                if owned
                    && cut
                    && self.staged.as_ref().is_some_and(|source| source.owns_cut(seq))
                    && shell::finish_cut(owner, seq)
                {
                    self.staged = None;
                }
                if to.is_empty() {
                    vec![landing(names)]
                } else {
                    vec![]
                }
            }
            Clipboard::Empty => return Ok(vec![json!({"toast":"剪贴板里没有可粘贴的文件或图片"})]),
        };
        messages.push(json!({"pasted":true,"cut":[]}));
        Ok(messages)
    }
    fn recycle(&self, owner: HWND, ids: &[String]) -> Result<()> {
        let selected = self.selection(ids)?;
        ensure!(selected.iter().all(|e| e.root.is_some()), "不能删除系统图标");
        let paths: Vec<_> = selected.into_iter().map(|e| e.path).collect();
        shell::recycle(owner, &paths)
    }

    fn land(&self, owner: HWND, mut paths: Vec<PathBuf>, to: &str, moving: bool) -> Result<Vec<Value>> {
        ensure!((1..=512).contains(&paths.len()), "请选择 1 至 512 个项目");
        let root = self.target(to)?;
        let _pin = root.pin()?;
        let target = &root.path;
        if to.is_empty() {
            paths
                .retain(|p| p.parent() != Some(target) && !self.current.entries.iter().any(|e| *p == e.path));
        }
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let mut distinct = BTreeSet::new();
        for path in &paths {
            ensure!(
                distinct.insert(path) && !target.starts_with(path) && path.parent() != Some(target.as_path()),
                "不能把文件夹放进自己，或重复放入原位置"
            );
        }
        let names = shell::transfer(owner, &paths, target, moving)?;
        Ok(if to.is_empty() {
            vec![landing(names)]
        } else {
            Vec::new()
        })
    }

    /// Paths here come from the native drop callback only. External sources
    /// retain ownership: even a generous drag effect is not consent to move.
    pub fn dropped(
        &mut self,
        owner: HWND,
        paths: Vec<PathBuf>,
        target: Option<&str>,
        _move_files: bool,
    ) -> Result<Vec<Value>> {
        ensure!(!self.isolated, "预览目录不接收外部文件");
        ensure!((1..=512).contains(&paths.len()), "拖入文件数量无效");
        for p in &paths {
            files::local_external(p)?;
        }
        let result = self.land(owner, paths, target.unwrap_or_default(), false);
        self.request(false);
        result
    }

    fn verb(&mut self, owner: HWND, verb: &str, ids: &[String]) -> Result<Vec<Value>> {
        ensure!(
            matches!(verb, "open" | "copy" | "cut" | "properties"),
            "不支持的文件操作"
        );
        if verb == "open" {
            let entries = self.resolve(ids)?;
            ensure!(entries.len() <= 12, "一次最多打开 12 个项目");
            let hwnd = owner as isize;
            let send = self.send.clone();
            thread::Builder::new().name("desk-open".into()).spawn(move || {
                for entry in entries {
                    if let Err(e) = entry
                        .verify()
                        .and_then(|_| shell::verb(hwnd as HWND, &[entry.path], "open"))
                    {
                        let _ = send.send(Event::Notice(e.to_string()));
                    }
                }
            })?;
            return Ok(Vec::new());
        }
        let entries = self.selection(ids)?;
        let system = entries.iter().any(|e| e.root.is_none());
        let paths: Vec<_> = entries.iter().map(|e| e.path.clone()).collect();
        ensure!(!system || verb == "properties", "系统图标不支持剪切或复制");
        if verb == "properties" {
            shell::verb(owner, &paths, verb)?;
            return Ok(Vec::new());
        }
        let cut = verb == "cut";
        let sequence = shell::copy_files(owner, &paths, cut)?;
        ensure!(sequence != 0, "无法确认剪贴板内容");
        self.staged = Some(Staged {
            sequence,
            cut,
            entries,
        });
        let marked = if cut { ids } else { &[] };
        Ok(vec![json!({"cut":marked})])
    }
    /// The view keeps the authoritative layout, so it replaces its own copy and
    /// saves it. Icons the file does not mention find a free place there.
    pub(super) fn adopt(&self, file: &Portable) -> Result<Value> {
        self.mine()?;
        let (layout, missing) = file.resolve(&self.current.entries)?;
        Ok(json!({"layout":layout,"imported":{"missing":missing}}))
    }
    pub(super) fn portable(&self) -> Result<Vec<u8>> {
        let layout = self.layout.current().context("还没有保存过桌面布局")?;
        Ok(serde_json::to_vec_pretty(&Portable::capture(
            layout,
            &self.current.entries,
        ))?)
    }
    // The file picker has its own message loop, so it runs beside the desktop.
    fn layout_file(&self, save: bool) -> Result<()> {
        let data = if save { Some(self.portable()?) } else { None };
        let send = self.send.clone();
        thread::Builder::new().name("desk-layout".into()).spawn(move || {
            let result = (|| {
                let Some(path) = shell::layout_path(save)? else {
                    return Ok(None);
                };
                Ok(Some(match data {
                    Some(data) => {
                        layout::atomic(&path, &data)?;
                        Event::Notice("桌面布局已导出".into())
                    }
                    None => Event::Adopt(Portable::read(&path)?),
                }))
            })();
            let event = result.unwrap_or_else(|e: anyhow::Error| Some(Event::Notice(e.to_string())));
            if let Some(event) = event {
                let _ = send.send(event);
            }
        })?;
        Ok(())
    }
    fn native(&mut self, owner: HWND, c: &Command) -> Result<Vec<Value>> {
        ensure!(!self.isolated, "预览目录不执行系统操作");
        match c.op.as_str() {
            "settings" => {
                ensure!(
                    matches!(c.page.as_str(), "display" | "personalization-background"),
                    "系统设置页面无效"
                );
                shell::settings(owner, &c.page)?;
                return Ok(Vec::new());
            }
            "importLayout" | "exportLayout" => {
                self.layout_file(c.op == "exportLayout")?;
                return Ok(Vec::new());
            }
            "open" | "copy" | "cut" | "properties" => return self.verb(owner, &c.op, &c.paths),
            "paste" => return self.paste(owner, &c.to),
            "cancelCut" => return self.cancel_cut(owner),
            "delete" => {
                self.recycle(owner, &c.paths)?;
                return Ok(Vec::new());
            }
            _ => {}
        }
        let entries = self.selection(&c.paths)?;
        let system = entries.iter().any(|e| e.root.is_none());
        let paths: Vec<_> = entries.into_iter().map(|e| e.path).collect();
        let mut result = Vec::new();
        match c.op.as_str() {
            "menu" => match shell::menu(owner, &paths, || self.selection(&c.paths).map(drop))? {
                MenuAction::Rename if !system && paths.len() == 1 => {
                    self.item(&c.paths[0])?.verify()?;
                    result.push(json!({"rename":c.paths[0]}))
                }
                MenuAction::Paste if !system && paths.len() == 1 => return self.paste(owner, &c.paths[0]),
                MenuAction::Delete => self.recycle(owner, &c.paths)?,
                MenuAction::Verb(verb) => return self.verb(owner, verb, &c.paths),
                _ => {}
            },
            "drag" => {
                ensure!(!system, "系统图标只能调整布局");
                shell::drag(owner, &paths)?;
                result.push(json!({"dragEnd":1}));
            }
            "into" => {
                ensure!(!system, "系统图标不能移入文件夹");
                if !c.to.is_empty() && self.item(&c.to)?.bin {
                    self.recycle(owner, &c.paths)?;
                } else {
                    ensure!(
                        matches!(c.effect.as_str(), "" | "copy" | "move"),
                        "无效的文件操作"
                    );
                    return self.land(owner, paths, &c.to, c.effect == "move");
                }
            }
            _ => bail!("未知桌面操作"),
        }
        Ok(result)
    }

    pub fn command(&mut self, owner: HWND, msg: &Value) -> Result<Vec<Value>> {
        let c: Command = serde_json::from_value(msg.clone()).context("桌面操作格式无效")?;
        ensure!(
            c.paths.len() <= 512
                && c.paths.iter().all(|p| opaque(p))
                && (c.to.is_empty() || opaque(&c.to))
                && (c.path.is_empty() || opaque(&c.path)),
            "只能使用当前桌面项目编号"
        );
        match c.op.as_str() {
            "start" => Ok(self.start()),
            "list" => {
                self.started = true;
                self.icons.clear();
                self.request(true);
                Ok(Vec::new())
            }
            "save" => {
                self.layout.save(&msg["layout"])?;
                Ok(Vec::new())
            }
            "new" => {
                let entry = create::new(self.mine()?, &c.kind)?;
                Ok(self.created(entry, true))
            }
            "rename" => self.rename(&c.path, &c.name),
            "drop" => bail!("外部拖放必须由系统提供文件"),
            _ => {
                let result = self.native(owner, &c);
                if !matches!(c.op.as_str(), "open" | "settings" | "properties" | "copy" | "cut") {
                    self.request(false);
                }
                if c.op == "drag"
                    && let Err(e) = &result
                {
                    return Ok(vec![json!({"dragEnd":1}), json!({"toast":e.to_string()})]);
                }
                result
            }
        }
    }
}
