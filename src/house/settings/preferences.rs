use super::form::Key::{Play, Pref, Sense};
use super::*;

const GAMES: [(&str, &str, &str); 9] = [
    ("roam", "自由散步", ""),
    ("windows", "站上窗口", "跟随窗口移动，窗口关闭后落下。"),
    ("climb", "爬墙与悬挂", ""),
    ("peek", "从窗口边探头", ""),
    ("taskbar", "从任务栏探头", ""),
    ("look", "注视鼠标", "需要带有环顾动作的宠物。"),
    ("chase", "跑到鼠标旁边", ""),
    ("push", "推拉小窗口", "允许宠物短距离移动桌面窗口。"),
    ("prank", "搬走鼠标", "允许宠物短暂移动静止的鼠标指针。"),
];
const DEMOS: [(&str, &str); 10] = [
    ("hop", "跳一下"),
    ("sit", "坐窗边"),
    ("climb", "爬墙"),
    ("hang", "悬挂"),
    ("peek", "偷看"),
    ("taskbar", "探头"),
    ("chase", "找鼠标"),
    ("push", "推窗"),
    ("pull", "拉窗"),
    ("stop", "停下"),
];
const SENSES: [(&str, &str, &str); 5] = [
    (
        "typing",
        "陪你打字",
        "根据输入节奏和鼠标停留时间判断，不读取按键内容。",
    ),
    ("music", "听歌跳舞", "感知播放状态和歌名。"),
    ("system", "电脑状态", "感知电量、充电状态和处理器负载。"),
    ("notices", "互动动态", "在简报中加入喂食、音乐和专注等事件。"),
    (
        "window",
        "当前应用和窗口标题",
        "识别前台应用，启用自动汇报后会将这些信息发送给模型。",
    ),
];

fn group_heading(name: &'static str) -> Div {
    label(name).font_weight(FontWeight::SEMIBOLD)
}

fn preference_rows(p: Palette, rows: impl IntoIterator<Item = Div>) -> Div {
    let mut group = col();
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            group = group.child(sep(p));
        }
        group = group.child(row);
    }
    group
}

fn preference_card(p: Palette, heading: &'static str, rows: impl IntoIterator<Item = Div>) -> Div {
    card(p)
        .gap(px(0.))
        .child(group_heading(heading))
        .child(preference_rows(p, rows))
}

impl House {
    fn settings_switch(
        &self,
        key: Key,
        name: &'static str,
        text: &'static str,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let checked = self.settings.draft.get(&self.state, key) == true && enabled;
        let control = toggle(p, key.field(), checked)
            .aria_label(name)
            .when(!enabled, |button| button.opacity(0.45))
            .when(enabled, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| {
                    let next = this.settings.draft.get(&this.state, key) != true;
                    this.settings_change(key, next.into(), cx);
                }))
            });
        settings_row(p, name, text, control)
    }

    fn settings_number(
        &mut self,
        index: usize,
        help: &'static str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.theme;
        let (key, name, min, max) = NUMBERS[index];
        let current = self.settings.draft.get(&self.state, key);
        let valid = current
            .as_u64()
            .is_some_and(|v| (min as u64..=max as u64).contains(&v));
        let value = match current {
            Value::String(text) => text.clone(),
            Value::Number(n) => n.to_string(),
            _ => String::new(),
        };
        let field = self.field(&key.field(), &value, &format!("{min}–{max}"), window, cx);
        let right = col()
            .w(px(96.))
            .flex_none()
            .gap_1()
            .child(field)
            .when(!valid, |v| {
                v.child(hint(p, format!("范围 {min}–{max}")).text_color(p.red))
            });
        settings_row(p, name, help, right)
    }

    fn settings_numeric_select(
        &mut self,
        key: Key,
        options: Vec<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let value = self
            .settings
            .draft
            .get(&self.state, key)
            .as_u64()
            .unwrap_or_default()
            .to_string();
        self.select(
            &key.field(),
            &value,
            options,
            window,
            cx,
            move |this, text, _, cx| {
                if let Ok(n) = text.parse::<u32>() {
                    this.settings_change(key, n.into(), cx);
                }
            },
        )
    }

    fn settings_autostart(&mut self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let startup = &self.settings.draft.startup;
        if let Some(error) = &startup.error {
            let retry = btn(p, "settings.startup.retry", "重试").on_click(cx.listener(|this, _, _, cx| {
                this.settings.draft.startup = Default::default();
                this.settings_startup();
                cx.notify();
            }));
            return settings_row(p, "开机启动", error.clone(), retry);
        }
        let available = startup.original.is_some();
        let toggle = toggle(p, "settings.desktop.autostart", startup.enabled)
            .aria_label("开机启动")
            .when(!available, |s| s.opacity(0.45))
            .when(available, |s| {
                s.on_click(cx.listener(|this, _, _, cx| {
                    let form = &mut this.settings.draft.startup;
                    form.enabled = !form.enabled;
                    this.settings.touch(Section::Desktop);
                    cx.notify();
                }))
            });
        let text = if !available {
            "正在读取启动设置…"
        } else if startup.moved {
            "启动快捷方式指向其他位置，保存后将使用当前程序。"
        } else {
            "登录 Windows 后在托盘运行。"
        };
        settings_row(p, "开机启动", text, toggle)
    }

    pub(super) fn settings_desktop(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let value = self
            .settings
            .draft
            .get(&self.state, Pref("size"))
            .as_u64()
            .unwrap_or(132)
            .clamp(64, 480);
        let slider = self.slider(
            "settings.desktop.size",
            value as f32,
            64.,
            480.,
            2.,
            window,
            cx,
            |this, n, _, cx| {
                let size = ((n / 2.).round() * 2.).clamp(64., 480.) as u32;
                this.settings_change(Pref("size"), size.into(), cx);
            },
        );
        let progress = self.state["hdProgress"].as_f64().unwrap_or(0.).clamp(0., 1.);
        let status = if let Some(error) = self.state["hdError"].as_str() {
            error.to_owned()
        } else if self.state["prefs"]["hd"] != true {
            String::new()
        } else if progress >= 1. {
            "高清动作已就绪".into()
        } else {
            format!("高清处理 {:.0}%", 100. * progress)
        };
        let display = card(p)
            .gap(px(12.))
            .child(group_heading("桌面显示"))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(label("宠物大小"))
                    .child(settings_tag(p, format!("{value} px"))),
            )
            .child(slider)
            .child(preference_rows(
                p,
                [
                    self.settings_switch(
                        Pref("hd"),
                        "高清显示",
                        "在本机放大角色和动作，处理自定义宠物时会增加计算量。",
                        true,
                        cx,
                    ),
                    self.settings_switch(
                        Play("quiet"),
                        "全屏时隐身",
                        "看电影或玩游戏时暂时隐藏桌宠。",
                        true,
                        cx,
                    ),
                    self.settings_switch(
                        Pref("habits"),
                        "自动执行习惯",
                        "根据时间、状态和你的互动触发已学动作。",
                        true,
                        cx,
                    ),
                ],
            ))
            .child(
                row()
                    .flex_wrap()
                    .child(
                        btn(p, "settings.desktop.reset", "回到主屏幕")
                            .on_click(cx.listener(|this, _, _, _| this.send("reset", json!({})))),
                    )
                    .child(
                        btn(p, "settings.desktop.themes", "外观与主题")
                            .on_click(cx.listener(|this, _, _, cx| this.go("themes", cx))),
                    )
                    .when(!status.is_empty(), |buttons| {
                        buttons.child(
                            hint(p, status).when(self.state["hdError"].is_string(), |v| v.text_color(p.red)),
                        )
                    }),
            );
        let games = GAMES.map(|(key, name, text)| self.settings_switch(Play(key), name, text, true, cx));
        let mut demos = row().w_full().flex_wrap().gap(px(8.)).pt(px(12.));
        for (id, name) in DEMOS {
            demos = demos.child(
                btn(p, format!("settings.demo.{id}"), name)
                    .min_h(px(26.))
                    .px(px(7.))
                    .py(px(4.))
                    .on_click(cx.listener(move |this, _, _, _| {
                        this.send("desktop", json!({"id":id}));
                    })),
            );
        }
        col()
            .gap(px(12.))
            .child(card(p).child(self.settings_autostart(cx)))
            .child(display)
            .child(preference_card(p, "桌面互动", games).child(demos))
    }

    pub(super) fn settings_privacy(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let periods = [0, 60, 120, 300, 900, 1800, 3600]
            .into_iter()
            .map(|n| {
                (
                    n.to_string(),
                    if n == 0 {
                        "关闭".into()
                    } else {
                        format!("{} 分钟", n / 60)
                    },
                )
            })
            .collect();
        let report = self.settings_numeric_select(Sense("report_secs"), periods, window, cx);
        let hours = || (0..24).map(|h| (h.to_string(), format!("{h:02}:00"))).collect();
        let start = self.settings_numeric_select(Pref("quiet_start"), hours(), window, cx);
        let end = self.settings_numeric_select(Pref("quiet_end"), hours(), window, cx);
        let quiet_hours = col()
            .flex_none()
            .w(px(80.))
            .items_center()
            .gap(px(6.))
            .child(start)
            .child(label("至"))
            .child(end);
        let company = preference_card(p, "主动陪伴", [
            self.settings_switch(
                Pref("memories"),
                "长期记忆与日记",
                "允许模型记下对话中的偏好并写日记。当前模型会收到近期记忆。",
                true,
                cx,
            ),
            self.settings_switch(
                Sense("reflection"),
                "自主安排生活",
                "允许大脑在本机状态变化时安排动作习惯、选择成长方向和写日记。使用主动对话额度，不发送对话历史或屏幕内容。",
                true,
                cx,
            ),
            settings_row(
                p,
                "自动汇报",
                "有新动态时才将简报发给对话模型。紧急动态可能提前发送。",
                col().w(px(171.)).flex_none().child(report),
            ),
            self.settings_number(0, "包括自动汇报和自主提议。填 0 可关闭主动对话。", window, cx),
            settings_row(
                p,
                "免打扰时段",
                "相同的开始和结束时间表示全天可提醒。",
                quiet_hours,
            ),
            self.settings_switch(
                Pref("auto_draw"),
                "自主进化和领养",
                "允许宠物调用生图模型学习动作、养育小伙伴和补画造型。会消耗服务商额度。",
                true,
                cx,
            ),
            self.settings_number(
                1,
                "一次领养、成长或学本领可能绘制多张图。填 0 表示不限。",
                window,
                cx,
            ),
        ]);

        let senses = SENSES.map(|(key, name, text)| self.settings_switch(Sense(key), name, text, true, cx));
        let can_capture = self.settings.draft.can_capture(&self.state);
        let screenshot = self.settings_switch(
            Sense("screenshot"),
            "在简报中附上截图",
            "将前台窗口内容发送给对话模型，可能包含敏感信息。需要开启当前应用和自动汇报。",
            can_capture,
            cx,
        );
        let current = self
            .settings
            .draft
            .get(&self.state, Sense("glance_pace"))
            .as_str()
            .unwrap_or("normal")
            .to_owned();
        let choices = [("rare", "偶尔"), ("normal", "适中"), ("often", "经常")]
            .into_iter()
            .map(|(v, l)| (v.to_owned(), l.to_owned()))
            .collect();
        let pace = self.select(
            "settings.brain.glance_pace",
            &current,
            choices,
            window,
            cx,
            |this, value, _, cx| {
                this.settings_change(Sense("glance_pace"), value.into(), cx);
            },
        );
        let frequency = settings_row(p, "截图频率", "", col().w(px(171.)).flex_none().child(pace));
        let senses = preference_card(p, "本机感知", senses.into_iter().chain([screenshot, frequency]));
        let timer = preference_card(
            p,
            "计时",
            [
                self.settings_number(2, "1–240 分钟", window, cx),
                self.settings_number(3, "1–60 分钟", window, cx),
            ],
        );
        col().gap(px(12.)).child(company).child(senses).child(timer)
    }

    pub(super) fn settings_about(&self, cx: &mut Context<Self>) -> Div {
        let p = self.theme;
        let version = self.state["version"]
            .as_str()
            .unwrap_or(env!("CARGO_PKG_VERSION"));
        card(p)
            .gap(px(12.))
            .child(group_heading("LitePet"))
            .child(label(format!("Windows · v{version}")))
            .child(label(
                "来回摸头、单击轻戳、拖动抛出、双击提问。右键打开菜单，关闭窗口后可在系统托盘找到宠物。",
            ))
            .child(hint(
                p,
                r"本机存档位于 %LOCALAPPDATA%\LitePet。每只宠物单独保存记忆、成长数据和小伙伴。",
            ))
            .child(
                row()
                    .w_full()
                    .flex_wrap()
                    .child(
                        btn(p, "settings.about.licenses", "开源许可与致谢")
                            .on_click(cx.listener(|this, _, _, _| this.send("licenses", json!({})))),
                    )
                    .child(
                        danger(p, "settings.about.quit", "退出 LitePet")
                            .on_click(cx.listener(|this, _, _, _| this.send("quit", json!({})))),
                    ),
            )
    }
}
