use super::*;
use input::Input;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
impl Grid {
    pub(super) fn begin_edit(&mut self, kind: Edit, value: String) {
        self.replace_text = !matches!(kind, Edit::Query);
        self.edit = Some(kind);
        self.text = value;
        self.dirty = true;
    }
    fn finish_edit(&mut self) {
        let name = self.text.trim().to_owned();
        match self.edit.take() {
            Some(Edit::Title(id)) if !name.is_empty() => {
                if let Some(b) = self.layout.boxes.iter_mut().find(|g| g.id == id) {
                    b.name = name.chars().take(80).collect();
                    self.save = true;
                }
            }
            Some(Edit::Name(id)) if !name.is_empty() && name != self.title(&id) => {
                self.request(json!({"do":"rename","path":id,"name":name}))
            }
            _ => {}
        }
    }
    pub(super) fn files_action(&mut self, verb: &str) {
        if verb == "open" {
            self.search = false;
            self.edit = None
        }
        self.request(json!({"do":verb,"paths":self.selected}));
    }
    pub(super) fn search(&mut self) {
        self.search = true;
        self.filter = 0;
        self.selected.clear();
        self.scroll.remove(&0);
        self.begin_edit(Edit::Query, String::new());
    }
    fn close_search(&mut self) {
        self.search = false;
        self.edit = None;
        self.text.clear();
        self.selected.clear();
        self.press = None;
        self.scroll.remove(&0);
        self.filter = 0;
    }
    fn toggle_search(&mut self) {
        if self.search {
            self.close_search();
        } else {
            self.search();
        }
    }
    fn key(&mut self, key: u16, ctrl: bool, alt: bool) {
        if key == VK_ESCAPE {
            if self.menus.pop().is_some() {
                self.delay = None;
                return;
            }
            if self.drag.is_some() {
                self.cancel();
                return;
            }
            if self.search {
                self.close_search();
                return;
            }
            if self.edit.take().is_some() {
                return;
            }
            self.selected.clear();
            if !self.cut.is_empty() {
                self.request(json!({"do":"cancelCut"}))
            }
            return;
        }
        if !self.menus.is_empty() {
            self.menu_key(key);
            return;
        }
        if ctrl && !alt && key == VK_F && self.drag.is_none() && matches!(self.edit, None | Some(Edit::Query))
        {
            self.toggle_search();
            return;
        }
        if self.edit.is_some() {
            match key {
                VK_RETURN if self.search && matches!(self.edit, Some(Edit::Query)) => {
                    if self.selected.is_empty()
                        && let Some(id) = self.results().first()
                    {
                        self.selected.insert(id.clone());
                    }
                    if !self.selected.is_empty() {
                        self.files_action("open")
                    }
                }
                VK_RETURN => self.finish_edit(),
                VK_BACK => {
                    if self.replace_text {
                        self.text.clear()
                    } else {
                        self.text.pop();
                    }
                    self.replace_text = false;
                    self.scroll.remove(&0);
                }
                VK_UP | VK_DOWN if self.search => {
                    let ids = self.results();
                    let index = ids.iter().position(|v| self.selected.contains(v)).map_or(0, |i| {
                        if key == VK_UP {
                            i.saturating_sub(1)
                        } else {
                            (i + 1).min(ids.len() - 1)
                        }
                    });
                    if let Some(id) = ids.get(index) {
                        self.selected = BTreeSet::from([id.clone()]);
                        self.scroll.insert(0, index.saturating_sub(4));
                    }
                }
                VK_A if ctrl => self.replace_text = true,
                _ => {}
            }
            return;
        }
        match key {
            VK_F5 => self.request(json!({"do":"list"})),
            VK_F2 if self.selected.len() == 1 => {
                let id = self.selected.first().unwrap().clone();
                self.begin_edit(Edit::Name(id.clone()), self.title(&id).to_owned())
            }
            VK_F3 => self.search(),
            VK_A if ctrl => self.selected = self.files.keys().cloned().collect(),
            VK_C if ctrl => self.files_action("copy"),
            VK_X if ctrl => self.files_action("cut"),
            VK_V if ctrl => self.request(json!({"do":"paste"})),
            VK_RETURN if !self.selected.is_empty() => {
                self.files_action(if alt { "properties" } else { "open" })
            }
            VK_DELETE if !self.selected.is_empty() => self.confirm_delete(),
            VK_APPS => {
                if self.selected.is_empty() {
                    self.context(0, self.pos)
                } else {
                    self.files_action("menu")
                }
            }
            _ => {}
        }
    }
    fn down(&mut self, p: Point, right: bool, ctrl: bool, shift: bool, now: Instant) {
        self.pos = p;
        let hit = self.item_at(p);
        if let Some(Hit::Command(m, i)) = hit {
            self.activate(m, i);
            return;
        }
        if hit == Some(Hit::Close) {
            self.close_search();
            return;
        }
        if !self.menus.is_empty() && !right {
            self.delay = None;
            self.menus.clear();
            return;
        }
        self.delay = None;
        self.menus.clear();
        if !matches!(self.edit, Some(Edit::Query)) {
            self.finish_edit()
        }
        if !right && hit == Some(Hit::Search) {
            self.toggle_search();
            return;
        }
        if self.search && !inside(p, self.search_bounds()) {
            self.close_search();
            return;
        }
        if right {
            if let Some(Hit::File(id)) = hit {
                if !self.selected.contains(&id) {
                    self.selected = BTreeSet::from([id])
                }
                self.files_action("menu")
            } else if !self.search {
                self.context(self.box_at(p), p)
            }
            return;
        }
        match hit {
            Some(Hit::File(id)) => {
                if !ctrl
                    && !shift
                    && self
                        .press
                        .as_ref()
                        .is_some_and(|(f, t)| *f == id && now.duration_since(*t) < Duration::from_millis(470))
                {
                    self.press = None;
                    self.selected = BTreeSet::from([id]);
                    self.files_action("open");
                    return;
                }
                self.press = Some((id.clone(), now));
                if ctrl && self.selected.remove(&id) {
                    return;
                }
                if shift && let Some(anchor) = self.selected.first() {
                    let ids: Vec<_> = self
                        .hits
                        .iter()
                        .filter_map(|(h, _)| if let Hit::File(v) = h { Some(v) } else { None })
                        .collect();
                    if let (Some(a), Some(b)) = (
                        ids.iter().position(|&v| v == anchor),
                        ids.iter().position(|&v| v == &id),
                    ) {
                        self.selected
                            .extend(ids[a.min(b)..=a.max(b)].iter().map(|v| (*v).clone()));
                    }
                }
                if !ctrl && !shift && !self.selected.contains(&id) {
                    self.selected.clear()
                }
                self.selected.insert(id.clone());
                self.drag = Some(Drag::Files(p, id));
            }
            Some(Hit::Tab(id)) => {
                self.filter = id;
                self.scroll.remove(&0);
                self.selected.clear();
            }
            Some(Hit::More(id)) => self.context(id, p),
            Some(Hit::Flip(id)) => {
                if let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == id) {
                    g.fold = !g.fold;
                    self.save = true
                }
            }
            Some(Hit::Group(id)) if !ctrl && !shift => {
                if let Some(g) = self.group(id)
                    && !g.lock
                {
                    let b = self.bounds(g);
                    let [x, y, w, h] = b;
                    let edge = [
                        p[0] < x + 9.,
                        !g.fold && p[1] < y + 9.,
                        p[0] > x + w - 11.,
                        !g.fold && p[1] > y + h - 11.,
                    ];
                    if let Some(i) = self.layout.boxes.iter().position(|g| g.id == id) {
                        let group = self.layout.boxes.remove(i);
                        self.layout.boxes.push(group);
                    }
                    self.drag = Some(Drag::Box(id, p, b, edge));
                }
                self.selected.clear();
            }
            Some(Hit::Back) => (),
            _ => {
                if !ctrl {
                    self.selected.clear()
                }
                self.drag = Some(Drag::Band(p, self.selected.clone()));
            }
        }
    }
    fn update_cursor(&self) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let id = self.box_at(self.pos);
        let Some(g) = self.group(id) else { return };
        if g.lock || self.search || !self.menus.is_empty() {
            return;
        }
        let [x, y, w, h] = self.bounds(g);
        let [a, b] = self.pos;
        let west = a - x < 9.;
        let east = x + w - a < 11.;
        let north = !g.fold && b - y < 9.;
        let south = !g.fold && y + h - b < 11.;
        let cursor = if (west && north) || (east && south) {
            IDC_SIZENWSE
        } else if (east && north) || (west && south) {
            IDC_SIZENESW
        } else if east || west {
            IDC_SIZEWE
        } else if north || south {
            IDC_SIZENS
        } else {
            IDC_ARROW
        };
        unsafe {
            SetCursor(LoadCursorW(std::ptr::null_mut(), cursor));
        }
    }
    fn moving(&mut self, p: Point, now: Instant) {
        self.pos = p;
        self.update_cursor();
        if !self.menus.is_empty() {
            self.hover_menu(now);
            return;
        }
        match self.drag.as_ref() {
            Some(Drag::Box(id, start, orig, edge)) => {
                let [mut x, mut y, mut w, mut h] = *orig;
                let dx = p[0] - start[0];
                let dy = p[1] - start[1];
                if edge.iter().any(|v| *v) {
                    if edge[0] {
                        let d = dx.min(w - 170.).max(self.work[0] - x);
                        x += d;
                        w -= d
                    }
                    if edge[1] {
                        let d = dy.min(h - 90.).max(self.work[1] - y);
                        y += d;
                        h -= d
                    }
                    if edge[2] {
                        w = (w + dx).clamp(170., (self.work[0] + self.work[2] - x).max(170.))
                    }
                    if edge[3] {
                        h = (h + dy).clamp(90., (self.work[1] + self.work[3] - y).max(90.))
                    }
                } else {
                    x += dx;
                    y += dy;
                    let held = |key: u16| unsafe { GetKeyState(key.into()) < 0 };
                    if !held(VK_MENU) && (self.settings.snap || held(VK_SHIFT)) {
                        for r in std::iter::once(self.work).chain(
                            self.layout
                                .boxes
                                .iter()
                                .filter(|g| g.id != *id)
                                .map(|g| self.bounds(g)),
                        ) {
                            for v in [r[0], r[0] + r[2] + 8., r[0] - w - 8., r[0] + r[2] - w] {
                                if (x - v).abs() < 9. {
                                    x = v;
                                    break;
                                }
                            }
                            for v in [r[1], r[1] + r[3] + 8., r[1] - h - 8., r[1] + r[3] - h] {
                                if (y - v).abs() < 9. {
                                    y = v;
                                    break;
                                }
                            }
                        }
                    }
                }
                let [x, y, w, h] = constrain([x, y, w, h], self.work);
                let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == *id) else {
                    return;
                };
                g.x = (x - self.work[0]).into();
                g.y = (y - self.work[1]).into();
                g.w = w.into();
                if !g.fold {
                    g.h = h.into()
                }
            }
            Some(Drag::Band(start, base)) => {
                let r = rect(*start, p);
                self.selected = base.clone();
                for (hit, b) in &self.hits {
                    if let Hit::File(id) = hit
                        && overlaps(*b, r)
                    {
                        self.selected.insert(id.clone());
                    }
                }
            }
            Some(Drag::Files(start, _)) if (p[0] - start[0]).hypot(p[1] - start[1]) > 5. => {
                self.press = None;
                let point = super::super::desktop::pointer();
                if let Some(pt) = point
                    && unsafe { windows_sys::Win32::UI::WindowsAndMessaging::WindowFromPoint(pt) }
                        != self.hwnd
                {
                    self.drag = None;
                    unsafe {
                        ReleaseCapture();
                    }
                    self.files_action("drag");
                }
            }
            _ => {}
        }
    }
    fn up(&mut self, p: Point) {
        self.pos = p;
        match self.drag.take() {
            Some(Drag::Box(..)) => self.save = true,
            Some(Drag::Files(start, _)) if (p[0] - start[0]).hypot(p[1] - start[1]) > 5. => {
                self.press = None;
                let target = self.box_at(p);
                let before = match self.item_at(p) {
                    Some(Hit::File(other)) if !self.selected.contains(&other) => Some(other),
                    _ => None,
                };
                if let Some(to) = &before
                    && self
                        .files
                        .get(to)
                        .is_some_and(|v| v["dir"] == true || v["bin"] == true)
                {
                    let copy = unsafe { GetKeyState(VK_CONTROL as i32) < 0 };
                    if self.files[to]["bin"] == true {
                        self.confirm_delete();
                        return;
                    }
                    self.request(json!({"do":"into","paths":self.selected,"to":to,"effect":if copy{"copy"}else{"move"}}));
                    return;
                }
                if self.search && matches!(self.item_at(p), Some(Hit::Back | Hit::File(_))) {
                    return;
                }
                let dx = p[0] - start[0];
                let dy = p[1] - start[1];
                for (i, item) in self.selected.clone().into_iter().enumerate() {
                    let at = if self.origin(&item) == 0 && !self.search {
                        self.hits
                            .iter()
                            .find(|(h, _)| *h == Hit::File(item.clone()))
                            .map(|(_, r)| [r[0] + dx, r[1] + dy])
                    } else {
                        None
                    };
                    let pos = at.unwrap_or([p[0] - 40. + i as f32 * 84., p[1] - 38.]);
                    if self.files.contains_key(&item) {
                        self.place(item, target, Some(pos), before.as_deref())
                    }
                }
            }
            _ => (),
        }
    }
    fn cancel(&mut self) {
        if let Some(Drag::Box(id, _, [x, y, w, h], _)) = self.drag.take()
            && let Some(g) = self.layout.boxes.iter_mut().find(|g| g.id == id)
        {
            g.x = (x - self.work[0]).into();
            g.y = (y - self.work[1]).into();
            g.w = w.into();
            if !g.fold {
                g.h = h.into()
            }
        }
    }
    pub(super) fn handle(&mut self, event: Input, now: Instant) {
        if self.editor.is_some() {
            self.handle_editor(event);
            return;
        }
        match event {
            Input::Down(p, right, ctrl, shift) => self.down(p, right, ctrl, shift, now),
            Input::Move(p) => self.moving(p, now),
            Input::Up(p) => self.up(p),
            Input::Key(key, ctrl, alt) => self.key(key, ctrl, alt),
            Input::Wheel(p, delta) => {
                let target = if self.search { 0 } else { self.box_at(p) };
                let max = if self.search {
                    self.results().len().saturating_sub(1)
                } else if let Some(g) = self.group(target) {
                    let style = g.style.as_ref().unwrap_or(&self.settings.style);
                    let [_, _, w, h] = self.bounds(g);
                    let (cols, step) = draw::grid(w, g.big, style);
                    let n = g.items.iter().filter(|k| self.files.contains_key(*k)).count();
                    n.div_ceil(cols)
                        .saturating_sub(((h - 58.) / step).floor().max(1.) as usize)
                } else {
                    0
                };
                let current = self.scroll.entry(target).or_default();
                *current = current.saturating_add_signed(-delta.signum() as isize).min(max);
            }
            Input::Text(code) => {
                if let Some(ch) = char::from_u32(code as u32)
                    && !ch.is_control()
                    && self.menus.is_empty()
                {
                    if self.edit.is_none() {
                        self.search()
                    }
                    if self.replace_text {
                        self.text.clear();
                        self.replace_text = false
                    }
                    if self.text.chars().count() < 120 {
                        self.text.push(ch)
                    }
                    self.selected.clear();
                    self.scroll.remove(&0);
                }
            }
            Input::Drop(p, paths) => {
                let target = match self.item_at(p) {
                    Some(Hit::File(id)) if self.files.get(&id).is_some_and(|v| v["dir"] == true) => Some(id),
                    _ => None,
                };
                self.landing = Some((self.box_at(p), p, now + Duration::from_secs(8)));
                match self
                    .desk
                    .dropped(self.hwnd, paths, target.as_deref(), false)
                    .and_then(|m| self.receive(m, now))
                {
                    Ok(()) => (),
                    Err(e) => self.toast(e.to_string()),
                }
            }
            Input::Cancel => {
                self.cancel();
                self.menus.clear();
                self.delay = None;
                self.search = false;
                self.edit = None;
            }
        }
    }
}
