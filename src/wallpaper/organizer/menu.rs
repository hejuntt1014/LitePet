use super::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
type Rows = Vec<(&'static str, &'static str)>;
impl Menu {
    pub(super) fn divider(&self, i: usize) -> bool {
        self.rows
            .get(i)
            .is_some_and(|(key, _)| matches!(*key, "create" | "weather" | "dissolve" | "sky"))
    }
    pub(super) fn row_y(&self, i: usize) -> f32 {
        7. + 34. * i as f32 + 13. * (0..=i).filter(|&n| self.divider(n)).count() as f32
    }
}
impl Grid {
    pub(super) fn menu_bounds(&self, m: &Menu) -> Rect {
        constrain([m.at[0], m.at[1], 246., m.row_y(m.rows.len()) + 7.], self.work)
    }
    pub(super) fn context(&mut self, id: u64, point: Point) {
        self.target = id;
        self.anchor = point;
        let rows = if let Some(g) = self.group(id) {
            vec![
                ("look", "大小与外观"),
                ("rename", "重命名格子"),
                (
                    "icons",
                    if g.big {
                        "切换为列表"
                    } else {
                        "切换为大图标"
                    },
                ),
                ("fold", if g.fold { "展开格子" } else { "收起格子" }),
                ("lock", if g.lock { "解锁位置" } else { "锁定位置" }),
                ("sort", "排序方式"),
                ("new", "新建"),
                ("paste", "粘贴"),
                ("dissolve", "解散格子"),
            ]
        } else {
            vec![
                ("new", "新建"),
                ("paste", "粘贴"),
                ("list", "刷新"),
                ("search", "搜索桌面"),
                ("create", "新建格子"),
                ("sort", "整理散放图标"),
                ("layout", "桌面布局"),
                ("weather", "季节、天气与时段"),
                ("panel", "壁纸设置"),
                ("settings", "显示设置"),
                ("disable", "恢复系统图标"),
            ]
        };
        self.menus = vec![Menu {
            at: point,
            rows,
            selected: None,
        }];
    }
    fn children(&self, key: &str) -> Rows {
        match key {
            "new" => vec![
                ("folder", "文件夹"),
                ("txt", "文本文档"),
                ("docx", "Word 文档"),
                ("xlsx", "Excel 工作表"),
            ],
            "sort" => vec![
                ("align", "整齐排列"),
                ("name", "按名称排序"),
                ("type", "按类型排序"),
                ("at", "按修改时间排序"),
                ("size", "按大小排序"),
            ],
            "layout" => vec![
                ("import", "导入布局…"),
                ("exportLayout", "导出布局…"),
                ("panel", "收纳设置"),
            ],
            "weather" => vec![
                ("season", "季节"),
                ("mode", "天气"),
                ("time", "时段"),
                ("sky", "天气设置"),
            ],
            "season" => vec![
                ("auto", "自动"),
                ("spring", "春"),
                ("summer", "夏"),
                ("autumn", "秋"),
                ("winter", "冬"),
            ],
            "mode" => vec![
                ("theme", "跟随壁纸"),
                ("auto", "自动"),
                ("live", "实况"),
                ("clear", "晴"),
                ("cloud", "多云"),
                ("rain", "雨"),
                ("storm", "雷雨"),
                ("snow", "雪"),
                ("fog", "雾"),
            ],
            "time" => vec![
                ("scene", "跟随主题"),
                ("clock", "本地时间"),
                ("dawn", "清晨"),
                ("day", "白天"),
                ("sunset", "黄昏"),
                ("night", "夜晚"),
            ],
            _ => vec![],
        }
    }
    pub(super) fn branch(&self, key: &str) -> bool {
        !self.children(key).is_empty()
    }
    pub(super) fn expand(&mut self, m: usize, i: usize) {
        self.delay = None;
        let Some(parent) = self.menus.get(m) else { return };
        let Some(&(id, _)) = parent.rows.get(i) else {
            return;
        };
        let [x, y, w, _] = self.menu_bounds(parent);
        let left = m > 0 && x < self.menu_bounds(&self.menus[m - 1])[0];
        self.menus.truncate(m + 1);
        self.menus[m].selected = Some(i);
        let rows = self.children(id);
        if rows.is_empty() {
            return;
        }
        let at = [
            if (left || x + 2. * w > self.work[0] + self.work[2]) && x - w >= self.work[0] {
                x - w
            } else {
                x + w
            },
            y + self.menus[m].row_y(i) - 7.,
        ];
        self.menus.push(Menu {
            at,
            rows,
            selected: None,
        });
    }
    pub(super) fn hover_menu(&mut self, now: Instant) {
        self.delay = None;
        let Some(Hit::Command(m, i)) = self.item_at(self.pos) else {
            return;
        };
        if self.menus.get(m).is_some_and(|menu| menu.selected != Some(i)) {
            self.delay = Some((
                now + Duration::from_millis(if self.menus.len() > m + 1 { 230 } else { 145 }),
                m,
                i,
            ))
        }
    }
    pub(super) fn menu_key(&mut self, k: u16) {
        let n = self.menus.len() - 1;
        let menu = &mut self.menus[n];
        let len = menu.rows.len();
        let i = menu.selected.unwrap_or(0);
        self.delay = None;
        match k {
            VK_LEFT => {
                self.menus.pop();
            }
            VK_RIGHT => self.expand(n, i),
            VK_DOWN | VK_UP => {
                menu.selected = Some(if k == VK_UP {
                    (i + len - 1) % len
                } else if menu.selected.is_some() {
                    (i + 1) % len
                } else {
                    0
                })
            }
            VK_RETURN => self.activate(n, i),
            _ => {}
        }
    }
    pub(super) fn confirm_delete(&mut self) {
        if self.confirm("要将选中项目移到回收站吗？") {
            self.files_action("delete")
        }
    }
    fn confirm(&self, tip: &str) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        unsafe {
            MessageBoxW(
                self.hwnd,
                crate::native::wide(tip).as_ptr(),
                windows_sys::core::w!("LitePet"),
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_SETFOREGROUND | MB_TOPMOST,
            ) == IDYES
        }
    }
    fn arrange(&mut self, key: &str) {
        let group = self.target;
        let mut ids = if let Some(g) = self.group(group) {
            g.items.clone()
        } else {
            self.layout.loose.keys().cloned().collect()
        };
        ids.sort_by(|a, b| {
            let a1 = self.files.get(a);
            let b1 = self.files.get(b);
            let prop = |v: Option<&Value>| v.and_then(|v| v[key].as_u64()).unwrap_or_default();
            match key {
                "size" | "at" => prop(b1).cmp(&prop(a1)),
                "type" => a1.map(category).cmp(&b1.map(category)),
                "align" => self.layout.loose.get(a).cmp(&self.layout.loose.get(b)),
                _ => std::cmp::Ordering::Equal,
            }
            .then_with(|| self.title(a).to_lowercase().cmp(&self.title(b).to_lowercase()))
        });
        if let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == group) {
            g.items = ids
        } else {
            self.layout.loose.clear();
            self.layout.free.clear();
            for id in ids {
                let cell = self.free_cell();
                self.layout.loose.insert(id, cell);
            }
        }
        self.save = true;
    }
    pub(super) fn activate(&mut self, m: usize, i: usize) {
        let Some(&(id, _)) = self.menus.get(m).and_then(|v| v.rows.get(i)) else {
            return;
        };
        if self.branch(id) {
            self.expand(m, i);
            return;
        }
        let parent = if m > 0 {
            let prev = &self.menus[m - 1];
            prev.selected.map(|j| prev.rows[j].0)
        } else {
            None
        };
        self.menus.clear();
        self.delay = None;
        let target = self.target;
        match id {
            "look" => self.inspect(),
            "panel" | "sky" => self.actions.push(Request::Panel(id == "sky")),
            "disable" => self.actions.push(Request::Disable),
            "settings" => self.request(json!({"do":"settings","page":"display"})),
            "import" => {
                if self.confirm("用导入的布局替换当前桌面分组和位置吗？") {
                    self.request(json!({"do":"importLayout"}))
                }
            }
            "list" | "exportLayout" => self.request(json!({"do":id})),
            "folder" | "txt" | "docx" | "xlsx" | "paste" => {
                self.landing = Some((target, self.anchor, Instant::now() + Duration::from_secs(10)));
                self.request(if id == "paste" {
                    json!({"do":"paste"})
                } else {
                    json!({"do":"new","kind":id})
                })
            }
            "create" => {
                if self.layout.boxes.len() < 256 {
                    let id = self.create("新格子", self.anchor, true);
                    self.begin_edit(Edit::Title(id), "新格子".into());
                }
            }
            "search" => self.search(),
            "name" | "type" | "size" | "at" | "align" => self.arrange(id),
            "rename" => {
                if let Some(g) = self.group(target) {
                    self.begin_edit(Edit::Title(target), g.name.clone())
                }
            }
            "dissolve" => {
                if self.confirm("解散格子并将图标放回桌面吗？") {
                    if let Some(i) = self.layout.boxes.iter().position(|g| g.id == target) {
                        let g = self.layout.boxes.remove(i);
                        for k in g.items {
                            self.place(k, 0, None, None)
                        }
                        self.save = true;
                    }
                }
            }
            _ if matches!(parent, Some("season" | "mode" | "time")) => {
                self.actions.push(Request::Weather(json!({(parent.unwrap()):id})))
            }
            _ => {
                let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == target) else {
                    return;
                };
                match id {
                    "fold" => g.fold = !g.fold,
                    "lock" => g.lock = !g.lock,
                    "icons" => g.big = !g.big,
                    _ => return,
                }
                self.save = true;
            }
        }
    }
}
