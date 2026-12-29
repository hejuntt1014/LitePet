use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub id: String,
    pub effects: bool,
    pub transparency: u32,
}

impl Choice {
    pub fn from_data(input: &Value) -> Option<Self> {
        let id = input["assets"]["id"]
            .as_str()
            .or_else(|| input["theme"].as_str())?;
        Some(Self {
            id: id.to_owned(),
            effects: input["effects"].as_bool().unwrap_or(true),
            transparency: input["transparency"].as_u64().unwrap_or(34).min(55) as u32,
        })
    }
    pub fn payload(&self) -> Value {
        json!({"theme":self.id,"effects":self.effects,"transparency":self.transparency})
    }
}

#[derive(Default)]
pub(super) struct Selection {
    applied: Option<Choice>,
    sent: Option<Choice>,
    draft: Option<u32>,
}

impl Selection {
    pub fn current(&self) -> Choice {
        let mut value = self
            .sent
            .as_ref()
            .or(self.applied.as_ref())
            .cloned()
            .unwrap_or(Choice {
                id: "pink".into(),
                effects: true,
                transparency: 34,
            });
        if let Some(percent) = self.draft {
            value.transparency = percent;
        }
        value
    }

    pub fn observe(&mut self, source: &Value) {
        if let Some(latest) = Choice::from_data(source) {
            if self.sent.as_ref() == Some(&latest) {
                self.sent = None;
            }
            self.applied = Some(latest);
        }
    }

    pub fn opacity_ack(&mut self, percent: u64) {
        if let Some(current) = &mut self.applied {
            current.transparency = percent.min(55) as u32;
            if self.sent.as_ref() == Some(current) {
                self.sent = None;
            }
        }
    }

    pub fn draft(&mut self, value: f32) -> u32 {
        let n = value.round().clamp(0., 55.) as u32;
        self.draft = Some(n);
        n
    }

    pub fn save(&mut self, next: Choice) -> Option<Value> {
        self.draft = None;
        if self.sent.as_ref().or(self.applied.as_ref()) == Some(&next) {
            return None;
        }
        let msg = next.payload();
        self.sent = Some(next);
        Some(msg)
    }

    pub fn flush(&mut self) -> Option<Value> {
        self.draft?;
        self.save(self.current())
    }

    pub fn reject(&mut self) -> Option<u32> {
        self.sent.take()?;
        self.draft = None;
        Some(self.current().transparency)
    }
}

pub(super) struct Grid {
    pub columns: usize,
    pub width: f32,
    pub gap: f32,
    pub image_width: f32,
    pub image_height: f32,
}

impl Grid {
    pub fn new(width: f32) -> Self {
        let (columns, gap) = if width <= 455. {
            (2, 9.)
        } else if width <= 630. {
            (3, 9.)
        } else {
            (4, 12.)
        };
        let tile = ((width - (columns - 1) as f32 * gap) / columns as f32)
            .floor()
            .max(12.);
        let image = tile - 8.;
        Self {
            columns,
            width: tile,
            gap,
            image_width: image,
            image_height: (image / 1.92).round().min(153.),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_edits_preserve_both_the_scene_and_the_final_thumb_position() {
        let mut s = Selection::default();
        s.observe(&json!({"theme":"spring","effects":true,"transparency":27}));
        s.draft(32.);
        let mut next = s.current();
        next.id = "winter".into();
        let first = s.save(next).unwrap();
        assert_eq!(first, json!({"theme":"winter","effects":true,"transparency":32}));
        s.draft(54.8);
        s.observe(&first);
        assert_eq!(s.current().transparency, 55);
        let last = s.flush().unwrap();
        assert_eq!(last["theme"], "winter");
        assert_eq!(last["transparency"], 55);
        assert!(s.flush().is_none());
        s.opacity_ack(32);
        assert_eq!(s.current().transparency, 55);
        s.opacity_ack(55);
        assert!(s.sent.is_none());
    }

    #[test]
    fn switching_effects_while_a_preset_is_awaiting_ack_does_not_revert_it() {
        let mut s = Selection::default();
        s.observe(&json!({"theme":"default","effects":true,"transparency":34}));
        let mut next = s.current();
        next.id = "sea-train".into();
        let first = s.save(next).unwrap();
        let mut second = s.current();
        second.effects = false;
        s.save(second).unwrap();
        s.observe(&first);
        assert!(!s.current().effects);
        assert_eq!(s.current().id, "sea-train");
        assert_eq!(s.reject(), Some(34));
        assert!(s.current().effects);
    }

    #[test]
    fn gallery_fits_compact_and_large_windows() {
        for (width, cols) in [(414., 2), (590., 3), (630., 3), (631., 4), (810., 4), (1660., 4)] {
            let g = Grid::new(width);
            assert_eq!(g.columns, cols);
            assert!(g.width * cols as f32 + g.gap * (cols - 1) as f32 <= width);
            assert!(g.image_height <= 153. && g.image_width > 0.);
        }
    }
}
