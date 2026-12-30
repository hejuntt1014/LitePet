use super::draw::{Painter, rgba};
use super::*;
use input::Input;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_BACK, VK_ESCAPE, VK_RETURN};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Control {
    Done,
    Cancel,
    Reset,
    Fit,
    Material(Material),
    Tint(&'static str),
    Slider(usize),
    Number(usize),
    Title,
    Count,
    Move,
}
const SLIDERS: [(&str, f32, f32); 6] = [
    ("透明度", 0., 100.),
    ("折射强度", 0., 100.),
    ("模糊", 0., 24.),
    ("圆角", 0., 40.),
    ("图标大小", 28., 72.),
    ("文字大小", 10., 18.),
];
pub(super) struct Editor {
    initial: Group,
    at: Point,
    active: Option<(Control, Point)>,
    number: Option<usize>,
    text: String,
    replace: bool,
}
impl Grid {
    pub(super) fn inspect(&mut self) {
        let Some(g) = self.group(self.target) else { return };
        let [x, y, w, _] = self.bounds(g);
        let right = x + w + 12.;
        let left = if right + 320. <= self.work[0] + self.work[2] {
            right
        } else {
            x - 332.
        };
        let b = constrain([left, y, 320., 414.], self.work);
        self.editor = Some(Editor {
            initial: g.clone(),
            at: [b[0], b[1]],
            active: None,
            number: None,
            text: String::new(),
            replace: false,
        });
    }
    pub(super) fn panel(&self, p: &mut Painter) {
        let Some(e) = &self.editor else { return };
        let Some(g) = self.group(e.initial.id) else { return };
        let s = g.style.as_ref().unwrap_or(&self.settings.style);
        let [x, y] = e.at;
        p.panel([x, y, 320., 414.], 16., p.surface, 13., 58.);
        p.hits.push((Hit::Back, [x, y, 320., 414.]));
        p.hits.push((Hit::Editor(Control::Move), [x, y, 204., 46.]));
        p.label(&g.name, x + 92., y + 13., 15., 157., p.ink, true);
        p.button(
            Hit::Editor(Control::Cancel),
            [x + 210., y + 9., 36., 30.],
            "×",
            false,
        );
        p.button(
            Hit::Editor(Control::Done),
            [x + 248., y + 9., 58., 30.],
            "完成",
            true,
        );
        for (i, (name, v)) in ["宽", "高", "X", "Y"]
            .into_iter()
            .zip([g.w, g.h, g.x, g.y])
            .enumerate()
        {
            let dx = x + 14. + (i % 2) as f32 * 147.;
            let dy = y + 49. + (i / 2) as f32 * 35.;
            p.label(name, dx + 10., dy + 6., 12., 24., p.ink, false);
            let editing = e.number == Some(i);
            let label = if editing {
                format!("{}│", e.text)
            } else {
                format!("{:.0}", v)
            };
            let b = [dx + 26., dy, 108., 29.];
            p.fill(b, p.surface, 6.);
            p.button(Hit::Editor(Control::Number(i)), b, &label, editing);
        }
        p.button(
            Hit::Editor(Control::Fit),
            [x + 12., y + 119., 95., 27.],
            "适应内容",
            false,
        );
        p.button(
            Hit::Editor(Control::Reset),
            [x + 195., y + 119., 110., 27.],
            "跟随默认",
            g.style.is_none(),
        );
        for (i, (mat, name)) in [
            (Material::Liquid, "水滴玻璃"),
            (Material::Frost, "磨砂"),
            (Material::Solid, "纯色"),
        ]
        .into_iter()
        .enumerate()
        {
            p.button(
                Hit::Editor(Control::Material(mat)),
                [x + 13. + 99. * i as f32, y + 150., 96., 29.],
                name,
                s.material == mat,
            );
        }
        for (i, hex) in [
            "auto", "#ffffff", "#bde8ff", "#c5f3db", "#ffe6b9", "#ffd6e1", "#dcd4ff", "#253551",
        ]
        .into_iter()
        .enumerate()
        {
            let b = [x + 20. + 36.8 * i as f32, y + 188., 20., 20.];
            if s.tint == hex {
                p.fill([b[0] - 3., b[1] - 3., 26., 26.], p.ink, 13.)
            }
            p.fill(b, if i == 0 { p.surface } else { rgba(hex, 1.) }, 10.);
            if i == 0 {
                p.label("◐", b[0] + 10., b[1], 14., 19., p.ink, false)
            }
            p.hits.push((Hit::Editor(Control::Tint(hex)), b));
        }
        let vals = [
            s.transparency as f32,
            s.bend as f32,
            s.blur as f32,
            s.radius as f32,
            s.icon as f32,
            s.text as f32,
        ];
        for (i, (title, min, max)) in SLIDERS.iter().copied().enumerate() {
            let top = y + 218. + i as f32 * 26.;
            let disabled =
                (s.material == Material::Solid && i < 3) || (i == 1 && s.material != Material::Liquid);
            p.label(title, x + 44., top + 3., 12., 60., p.ink, false);
            let k = (vals[i] - min) / (max - min);
            let left = x + 87.;
            p.fill([left, top + 11., 168., 4.], p.active, 2.);
            if !disabled {
                p.fill([left, top + 11., 168. * k, 4.], p.ink, 2.);
                p.fill([left + 168. * k - 6., top + 7., 12., 12.], p.ink, 6.);
                p.label(&vals[i].to_string(), x + 284., top + 3., 12., 40., p.ink, false);
                p.hits
                    .push((Hit::Editor(Control::Slider(i)), [left - 5., top, 178., 25.]));
            }
        }
        p.button(
            Hit::Editor(Control::Title),
            [x + 12., y + 379., 140., 27.],
            "手写标题",
            s.playful,
        );
        p.button(
            Hit::Editor(Control::Count),
            [x + 166., y + 379., 140., 27.],
            "显示数量",
            s.count,
        );
    }
    pub(super) fn handle_editor(&mut self, event: Input) {
        let Some(mut e) = self.editor.take() else { return };
        let mut commit = false;
        let mut cancel = false;
        let mut action = None;
        let mut pointer = self.pos;
        let mut finish_number = false;
        match event {
            Input::Down(pt, false, _, _) => {
                pointer = pt;
                finish_number = true;
                match self.item_at(pt) {
                    Some(Hit::Editor(c)) => {
                        action = Some(c);
                        e.active = Some((c, [pt[0] - e.at[0], pt[1] - e.at[1]]));
                    }
                    Some(Hit::Back) => (),
                    _ => commit = true,
                }
            }
            Input::Move(pt) => {
                pointer = pt;
                match e.active {
                    Some((Control::Move, delta)) => {
                        let b = constrain([pt[0] - delta[0], pt[1] - delta[1], 320., 414.], self.work);
                        e.at = [b[0], b[1]]
                    }
                    Some((Control::Slider(i), _)) => action = Some(Control::Slider(i)),
                    _ => (),
                }
            }
            Input::Up(_) => e.active = None,
            Input::Key(VK_ESCAPE, ..) | Input::Cancel => cancel = true,
            Input::Key(VK_RETURN, ..) => finish_number = true,
            Input::Key(VK_BACK, ..) => {
                if e.replace {
                    e.text.clear()
                } else {
                    e.text.pop();
                }
                e.replace = false
            }
            Input::Text(ch) if (48..=57).contains(&ch) => {
                if e.replace {
                    e.text.clear();
                    e.replace = false
                }
                if e.text.len() < 5 {
                    e.text.push(ch as u8 as char)
                }
            }
            _ => (),
        }
        self.pos = pointer;
        let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == e.initial.id) else {
            return;
        };
        if finish_number
            && let Some(i) = e.number.take()
            && let Ok(n) = e.text.parse::<f64>()
            && !g.lock
        {
            match i {
                0 => g.w = n.clamp(170., 8192.),
                1 => g.h = n.clamp(90., 8192.),
                2 => g.x = n.min(32768.),
                _ => g.y = n.min(32768.),
            }
        }
        if let Some(c) = action {
            match c {
                Control::Done => commit = true,
                Control::Cancel => cancel = true,
                Control::Reset => g.style = None,
                Control::Number(i) if !g.lock => {
                    e.number = Some(i);
                    e.replace = true;
                    e.text = format!("{:.0}", [g.w, g.h, g.x, g.y][i]);
                }
                Control::Fit if !g.lock => {
                    let (cols, h) = draw::grid(
                        g.w as f32,
                        g.big,
                        g.style.as_ref().unwrap_or(&self.settings.style),
                    );
                    g.h = (62. + h * g.items.len().div_ceil(cols) as f32).clamp(90., self.work[3].max(90.))
                        as f64;
                    g.fold = false;
                }
                Control::Move | Control::Number(_) | Control::Fit => (),
                _ => {
                    let s = g.style.get_or_insert_with(|| self.settings.style.clone());
                    match c {
                        Control::Material(m) => {
                            if m == Material::Frost && s.blur == 0. {
                                s.blur = 14.
                            } else if m == Material::Liquid && s.material == Material::Frost && s.blur == 14.
                            {
                                s.blur = 0.
                            }
                            s.material = m;
                        }
                        Control::Title => s.playful = !s.playful,
                        Control::Count => s.count = !s.count,
                        Control::Tint(hex) => s.tint = hex.into(),
                        Control::Slider(i) => {
                            let (_, min, max) = SLIDERS[i];
                            let v = min + (max - min) * ((pointer[0] - e.at[0] - 87.) / 168.).clamp(0., 1.);
                            let n = v.round() as u8;
                            match i {
                                0 => s.transparency = n,
                                1 => s.bend = n,
                                2 => s.blur = (v as f64 * 10.).round() / 10.,
                                3 => s.radius = n,
                                4 => s.icon = n,
                                _ => s.text = n,
                            }
                        }
                        _ => (),
                    }
                }
            }
        }
        if cancel {
            let items = std::mem::take(&mut g.items);
            *g = e.initial;
            g.items = items;
        } else if commit {
            self.save = true
        } else {
            self.editor = Some(e)
        }
    }
}
