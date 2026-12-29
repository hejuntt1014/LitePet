//! Only the host knows download locations. The panel retains the current
//! search and a bounded set of requested thumbnails between status updates.
use super::*;
use std::collections::{BTreeSet, VecDeque};

const PAGE: usize = 16;
const SEARCH: &str = "gallery.search";

struct Pet {
    id: String,
    name: String,
    author: String,
    curated: bool,
    terms: String,
}

#[derive(Default)]
pub(super) struct Catalog {
    entries: Vec<Pet>,
    hits: Vec<usize>,
    term: String,
    curated_only: bool,
    page: usize,
    requested: bool,
    waiting: BTreeSet<String>,
    previews: VecDeque<(String, String)>,
}

impl Catalog {
    pub(super) fn ready(&self) -> bool {
        !self.entries.is_empty()
    }

    pub(super) fn request(&mut self) -> bool {
        if self.requested || self.ready() {
            return false;
        }
        self.requested = true;
        true
    }

    pub(super) fn failed(&mut self) {
        self.requested = false;
        self.waiting.clear();
    }

    pub(super) fn load(&mut self, value: &Value) {
        self.failed();
        self.entries = value
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| {
                let id = v["slug"].as_str()?.trim();
                if id.is_empty() {
                    return None;
                }
                let name = v["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(id);
                let author = v["author"].as_str().unwrap_or_default();
                Some(Pet {
                    id: id.into(),
                    name: name.into(),
                    author: author.into(),
                    curated: v["curated"] == true,
                    terms: format!("{name} {id} {author}").to_lowercase(),
                })
            })
            .collect();
        self.previews.clear();
        self.filter();
    }

    fn filter(&mut self) {
        let words: Vec<_> = self.term.split_whitespace().collect();
        self.hits = self
            .entries
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                (!self.curated_only || p.curated) && words.iter().all(|word| p.terms.contains(word))
            })
            .map(|(i, _)| i)
            .collect();
        self.page = 0;
    }

    fn pages(&self) -> usize {
        self.hits.len().div_ceil(PAGE).max(1)
    }

    fn visible(&self) -> impl Iterator<Item = &Pet> {
        self.hits
            .iter()
            .skip(self.page * PAGE)
            .take(PAGE)
            .map(|&i| &self.entries[i])
    }

    fn thumbnail(&self, id: &str) -> Option<&str> {
        self.previews
            .iter()
            .find(|(key, _)| key == id)
            .map(|(_, src)| src.as_str())
    }

    pub(super) fn received(&mut self, v: &Value) {
        let Some(id) = v["id"].as_str() else { return };
        if !self.waiting.remove(id) {
            return;
        }
        let Some(src) = v["src"]
            .as_str()
            .filter(|s| s.starts_with("data:image/png;base64,") && s.len() <= 256 * 1024)
        else {
            return;
        };
        self.previews.push_back((id.into(), src.into()));
        if self.previews.len() > PAGE * 2 {
            self.previews.pop_front();
        }
    }

    fn query(&mut self, text: &str) -> bool {
        let term = text.trim().to_lowercase();
        if self.term == term {
            return false;
        }
        self.term = term;
        self.filter();
        true
    }

    fn advance(&mut self, step: isize) {
        self.page = self.page.saturating_add_signed(step).min(self.pages() - 1);
    }
}

impl House {
    pub(super) fn browse_petdex(&mut self, cx: &mut Context<Self>) {
        self.gallery.abandon_switch();
        self.gallery.online = true;
        self.scroll_top(cx);
        if self.state["catalogBusy"] != true && self.gallery.catalog.request() {
            self.send("gallery.catalog", json!({}));
        }
        cx.notify();
    }

    fn gallery_pager(&self, location: &'static str, cx: &Context<Self>) -> Div {
        let p = self.theme;
        let catalog = &self.gallery.catalog;
        let page = catalog.page;
        let pages = catalog.pages();
        let button = |id: &str, name: &'static str, step: isize, enabled: bool| {
            let item = btn(p, format!("gallery-pager-{location}-{id}"), name);
            if enabled {
                item.on_click(cx.listener(move |this, _, _, cx| {
                    this.gallery.abandon_switch();
                    this.gallery.catalog.advance(step);
                    this.scroll_top(cx);
                    cx.notify();
                }))
            } else {
                item.tab_stop(false).opacity(0.45)
            }
        };
        row()
            .justify_between()
            .child(hint(p, format!("共 {} 只宠物", catalog.hits.len())))
            .child(
                row()
                    .child(button("prev", "上一页", -1, page > 0))
                    .child(label(format!("{} / {pages}", page + 1)))
                    .child(button("next", "下一页", 1, page + 1 < pages)),
            )
    }

    fn remote_pet(&self, pet: &Pet, cx: &Context<Self>) -> Div {
        let p = self.theme;
        let id = pet.id.clone();
        let src = self.gallery.catalog.thumbnail(&id);
        let waiting = self.gallery.catalog.waiting.contains(&id);
        let previewed = src.is_some();
        let tile = div()
            .w(px(54.))
            .h(px(58.))
            .flex_none()
            .rounded_lg()
            .bg(p.selection)
            .flex()
            .items_center()
            .justify_center();
        let tile = if let Some(uri) = src {
            tile.child(self.picture(uri, 50., 54.))
        } else {
            tile.child(icon(if waiting { "refresh" } else { "paw" }, 21., p.accent))
        };
        let action_id = format!("gallery-remote-{id}");
        let action = if waiting || self.gallery_busy() {
            hint(p, if waiting { "加载中…" } else { "请稍候" }).into_any_element()
        } else if previewed {
            primary(p, action_id, "领养")
                .aria_label(format!("领养{}", pet.name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.gallery_busy() || this.gallery.catalog.thumbnail(&id).is_none() {
                        return;
                    }
                    this.gallery_submit("gallery.adopt", json!({"id":id}), cx);
                }))
                .into_any_element()
        } else {
            btn(p, action_id, "预览")
                .aria_label(format!("预览{}", pet.name))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let catalog = &mut this.gallery.catalog;
                    if catalog.waiting.len() >= 3 {
                        this.toast("请稍候，正在加载预览", cx);
                    } else if catalog.waiting.insert(id.clone()) {
                        this.send("gallery.preview", json!({"id":id}));
                    }
                    cx.notify();
                }))
                .into_any_element()
        };
        let author = if pet.author.is_empty() {
            pet.id.clone()
        } else {
            pet.author.clone()
        };
        row()
            .min_w_0()
            .py_2()
            .child(tile)
            .child(
                col()
                    .min_w_0()
                    .flex_1()
                    .gap_1()
                    .child(
                        row()
                            .min_w_0()
                            .child(
                                label(pet.name.clone())
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .truncate()
                                    .min_w_0(),
                            )
                            .when(pet.curated, |line| {
                                line.child(hint(p, "精选").text_color(p.accent).flex_none())
                            }),
                    )
                    .child(hint(p, author).truncate()),
            )
            .child(action)
    }

    pub(super) fn render_petdex(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let heading = row()
            .justify_between()
            .child(row().child(icon("paw", 19., p.accent)).child(title("Petdex")))
            .child(
                quiet(p, "gallery-back", "返回我的宠物").on_click(cx.listener(|this, _, _, cx| {
                    this.gallery.abandon_switch();
                    this.gallery.online = false;
                    this.scroll_top(cx);
                    cx.notify();
                })),
            );
        let mut page = col().gap_3().child(heading).child(hint(
            p,
            "按名字或作者搜索社区宠物。点击「预览」下载图集，再选择是否领养。",
        ));
        if !self.gallery.catalog.ready() {
            let loading = self.gallery.catalog.requested || self.state["catalogBusy"] == true;
            return page.child(
                card(p)
                    .items_center()
                    .py_6()
                    .gap_3()
                    .child(icon(if loading { "refresh" } else { "paw" }, 26., p.muted))
                    .child(label(if loading {
                        "正在加载宠物目录…"
                    } else {
                        "暂时无法读取宠物目录"
                    }))
                    .when(!loading, |view| {
                        view.child(
                            btn(p, "gallery-retry", "重试")
                                .on_click(cx.listener(|this, _, _, cx| this.browse_petdex(cx))),
                        )
                    }),
            );
        }
        let filter = self.gallery.catalog.curated_only;
        let search = self.field(SEARCH, "", "搜索宠物、编号或作者", window, cx);
        page = page.child(
            row().child(div().flex_1().min_w_0().child(search)).child(
                tab(p, "gallery-curated", "只看精选", filter)
                    .when(filter, |b| b.bg(p.selection).text_color(p.link))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery.abandon_switch();
                        let catalog = &mut this.gallery.catalog;
                        catalog.curated_only = !catalog.curated_only;
                        catalog.filter();
                        cx.notify();
                    })),
            ),
        );
        if self.gallery.catalog.hits.is_empty() {
            return page.child(
                card(p)
                    .items_center()
                    .py_6()
                    .child(hint(p, "没有找到匹配的宠物"))
                    .child(quiet(p, "gallery-reset-search", "清除筛选").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.gallery.abandon_switch();
                            this.gallery.catalog.curated_only = false;
                            this.gallery.catalog.term.clear();
                            this.gallery.catalog.filter();
                            this.set_value(SEARCH, "", window, cx);
                            cx.notify();
                        },
                    ))),
            );
        }
        let mut list = div().grid().grid_cols(2).gap_x_4().w_full();
        for pet in self.gallery.catalog.visible() {
            list = list.child(self.remote_pet(pet, cx));
        }
        page.child(
            card(p)
                .child(self.gallery_pager("top", cx))
                .child(sep(p))
                .child(list)
                .when(self.gallery.catalog.pages() > 1, |view| {
                    view.child(sep(p)).child(self.gallery_pager("bottom", cx))
                }),
        )
    }

    pub(super) fn gallery_search(&mut self, key: &str, cx: &mut Context<Self>) {
        if key == SEARCH && self.page == "gallery" {
            let query = self.value(SEARCH, cx);
            if self.gallery.catalog.query(&query) {
                self.gallery.abandon_switch();
                cx.notify();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_search_and_pagination_do_not_request_thumbnails() {
        let mut c = Catalog::default();
        assert!(c.request());
        assert!(!c.request());
        let pets: Vec<_> = (0..17)
            .map(|i| {
                json!({"slug":format!("cloud-{i}"),
            "name":format!("小云朵 {i}"),"author":"Sky","curated":i==2})
            })
            .collect();
        c.load(&Value::Array(pets));
        assert_eq!(c.pages(), 2);
        assert_eq!(c.visible().count(), PAGE);
        c.advance(3);
        assert_eq!(c.visible().next().unwrap().id, "cloud-16");
        c.query(" SKY  云朵 ");
        assert_eq!(c.page, 0);
        assert_eq!(c.hits.len(), 17);
        c.curated_only = true;
        c.filter();
        assert_eq!(c.visible().next().unwrap().id, "cloud-2");
        c.query("下雨");
        assert!(c.hits.is_empty());
        assert!(c.waiting.is_empty() && c.previews.is_empty());
    }

    #[test]
    fn stale_or_remote_previews_cannot_enable_adoption() {
        let mut c = Catalog::default();
        c.waiting.insert("a".into());
        c.received(&json!({"id":"b","src":"data:image/png;base64,AA=="}));
        assert!(c.thumbnail("b").is_none());
        c.received(&json!({"id":"a","src":"https://invalid.example/picture.png"}));
        assert!(c.thumbnail("a").is_none());
        c.waiting.insert("a".into());
        c.received(&json!({"id":"a","src":"data:image/png;base64,AA=="}));
        assert!(c.thumbnail("a").is_some());
        c.waiting.insert("b".into());
        c.failed();
        c.received(&json!({"id":"b","src":"data:image/png;base64,AA=="}));
        assert!(c.thumbnail("b").is_none());
    }
}
