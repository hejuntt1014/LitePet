use super::{
    geometry::{Display, Survey},
    *,
};
use image::{Rgba, RgbaImage};
use litepet_core::art::{H, W};

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

fn display(x: f32, y: f32) -> Display {
    Display {
        work: rect(x, y, x + 1200., y + 800.),
        full: rect(x, y, x + 1200., y + 840.),
    }
}

fn win(id: isize, rect: Rect) -> Window {
    Window {
        id,
        pid: id as u32 + 100,
        rect,
        maximized: false,
    }
}

#[derive(Default)]
struct Fake {
    screens: Vec<Display>,
    windows: Vec<Window>,
    foreground: Option<Rect>,
    cursor: Option<Point>,
    slides: usize,
    carries: usize,
    refuses: bool,
    scans: usize,
}

impl Desktop for Fake {
    fn survey(&mut self, windows: bool) -> Survey {
        self.scans += 1;
        Survey {
            displays: self.screens.clone(),
            windows: if windows { self.windows.clone() } else { Vec::new() },
            foreground: self.foreground,
        }
    }

    fn cursor(&mut self) -> Option<Point> {
        self.cursor
    }

    fn frame(&mut self, win: Window) -> Option<Rect> {
        self.windows
            .iter()
            .find(|w| w.id == win.id && w.pid == win.pid)
            .map(|w| w.rect)
    }

    fn slide(&mut self, win: Window, _: Rect, dx: i32) -> bool {
        if self.refuses {
            return false;
        }
        let Some(w) = self.windows.iter_mut().find(|w| **w == win) else {
            return false;
        };
        w.rect.left += dx as f32;
        w.rect.right += dx as f32;
        self.slides += 1;
        true
    }

    fn carry(&mut self, from: Point, to: Point) -> bool {
        if self.refuses || self.cursor != Some(from) {
            return false;
        }
        self.carries += 1;
        self.cursor = Some(to);
        true
    }
}

struct Rig {
    world: Playground,
    now: Instant,
    desktop: Fake,
    art: Book,
    prefs: PlayPrefs,
    occupied: bool,
}

impl Rig {
    fn new() -> Self {
        let mut r = Self {
            world: Playground::default(),
            now: Instant::now(),
            desktop: Fake {
                screens: vec![display(0., 0.)],
                ..Default::default()
            },
            art: Book::default(),
            prefs: PlayPrefs {
                roam: false,
                chase: false,
                ..Default::default()
            },
            occupied: false,
        };
        r.tick(1);
        r
    }

    fn tick(&mut self, ms: u64) -> Placement {
        self.now += Duration::from_millis(ms);
        self.world.step(
            &mut self.desktop,
            self.now,
            &self.prefs,
            &self.art,
            (132, 143),
            self.occupied,
        )
    }

    fn frames(&mut self, n: usize) -> Placement {
        let mut out = Placement::default();
        for _ in 0..n {
            out = self.tick(16);
        }
        out
    }

    fn ask(&mut self, id: &str) {
        assert!(self.world.action(id, &self.prefs));
        self.tick(16);
    }

    fn window(&mut self, r: Rect) {
        self.desktop.windows = vec![win(7, r)];
        self.tick(310);
    }

    fn drag(&mut self, to: Point) {
        self.world
            .drag_begin(self.world.body.x as i32, self.world.body.y as i32);
        self.world.drag_move(to.0 as i32, to.1 as i32);
        self.tick(16);
        self.now = self.now.max(Instant::now()) + Duration::from_millis(180);
        self.world.drop_at(to, self.now);
    }
}

#[test]
fn a_stationary_release_does_not_reuse_the_previous_throw() {
    let mut r = Rig::new();
    let m = &mut r.world;
    let origin = m.pos();
    m.drag_begin(origin.0 as i32, origin.1 as i32);
    let t = Instant::now();
    m.drag_to((620., 350.), t + Duration::from_millis(20));
    m.drop_at((620., 350.), t + Duration::from_millis(230));
    assert_eq!((m.body.vx, m.body.vy), (0., 0.));
    r.frames(125);
    assert_eq!(r.world.pos(), (620., 800.));
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn a_throw_is_capped_bounces_and_reports_the_landing_once() {
    let mut r = Rig::new();
    let (x, y) = r.world.pos();
    r.world.drag_begin(x as i32, y as i32);
    let t = Instant::now();
    r.world.drag_to((800., 115.), t + Duration::from_millis(200));
    r.world.drop_at((200., 160.), t + Duration::from_millis(220));
    r.now = t + Duration::from_millis(220);
    assert!((r.world.body.vx.hypot(r.world.body.vy) - 4200.).abs() < 0.01);
    let (mut bounced, mut landed, mut dizzy) = (false, 0, false);
    for _ in 0..170 {
        let out = r.tick(16);
        bounced |= r.world.body.vy < 0.;
        if out.event == Some("thrown") {
            landed += 1;
        }
        dizzy |= out.pose == Some("dizzy");
        assert!((0.0..1200.).contains(&r.world.body.x));
    }
    assert!(bounced && dizzy);
    assert_eq!(landed, 1);
    assert_eq!(r.world.body.y, 800.);
}

#[test]
fn exposed_window_rides_live_then_disappears_underfoot() {
    let mut r = Rig::new();
    r.window(rect(600., 410., 1150., 760.));
    r.ask("windows");
    r.frames(90);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
    let (x, y) = r.world.pos();
    let w = &mut r.desktop.windows[0].rect;
    w.left -= 180.;
    w.right -= 180.;
    w.top += 75.;
    r.frames(3);
    assert_eq!(r.world.pos(), (x - 180., y + 75.));
    r.frames(21);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
    r.desktop.windows.clear();
    assert_eq!(r.tick(16).event, Some("dropped"));
    for _ in 0..100 {
        assert_ne!(
            r.tick(16).event,
            Some("dropped"),
            "a stale ledge cannot catch a falling pet"
        );
    }
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn disabled_window_preference_never_adds_an_unasked_landing() {
    let mut r = Rig::new();
    r.prefs.windows = false;
    r.window(rect(410., 425., 1120., 790.));
    r.drag((680., 310.));
    r.frames(90);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
    r.ask("windows");
    r.frames(75);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
}

#[test]
fn a_routine_already_on_a_window_can_continue_without_hopping_down() {
    let mut r = Rig::new();
    r.window(rect(410., 425., 1120., 790.));
    r.ask("windows");
    r.frames(75);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
    r.occupied = true;
    assert!(r.world.try_action("windows", &r.prefs));
    r.frames(130);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
}

#[test]
fn a_hop_down_passes_through_its_original_window() {
    let mut r = Rig::new();
    r.window(rect(580., 450., 1150., 790.));
    r.ask("windows");
    r.frames(75);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
    r.ask("windows");
    r.frames(120);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn a_window_covered_by_a_higher_window_ceases_to_support_the_pet() {
    let mut r = Rig::new();
    r.window(rect(600., 410., 1150., 760.));
    r.ask("windows");
    r.frames(90);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
    r.desktop.windows.insert(0, win(9, rect(500., 200., 1200., 760.)));
    r.frames(100);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn negative_stacked_and_removed_displays_keep_the_sprite_reachable() {
    let mut r = Rig::new();
    r.desktop
        .screens
        .extend([display(-1200., 0.), display(0., -840.)]);
    r.tick(310);
    r.drag((-800., 600.));
    r.frames(100);
    assert_eq!(r.world.pos(), (-800., 800.));
    assert_eq!(r.world.ground, Some(Ground::Floor(1)));
    r.drag((480., -220.));
    r.frames(100);
    assert_eq!(r.world.ground, Some(Ground::Floor(2)));
    assert_eq!(r.world.body.y, -40.);
    r.desktop.screens.truncate(1);
    r.frames(160);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
    assert_eq!(r.world.body.y, 800.);
}

#[test]
fn fullscreen_quiet_only_applies_on_the_current_display_and_dragging_is_visible() {
    let mut r = Rig::new();
    let other = display(-1200., 0.);
    r.desktop.screens.push(other);
    r.desktop.foreground = Some(other.full);
    assert!(!r.tick(320).hidden);
    r.desktop.foreground = Some(r.desktop.screens[0].full);
    assert!(r.tick(320).hidden);
    r.world.drag_begin(1020, 760);
    assert!(!r.tick(16).hidden);
    r.world.drag_end(1020, 760);
    r.desktop.foreground = None;
    assert!(!r.tick(320).hidden);
}

#[test]
fn manual_taskbar_peek_clips_then_fully_restores_the_sprite() {
    let mut r = Rig::new();
    let start = r.world.pos();
    r.ask("taskbar");
    let mid = r.frames(32);
    assert_eq!(mid.clip.unwrap().bottom, 800.);
    assert!(r.world.body.y > start.1 + r.world.size.body * 0.85);
    r.ask("stop");
    assert_eq!(r.world.pos(), start);
    assert!(r.tick(16).clip.is_none());
    r.ask("taskbar");
    assert!(r.frames(590).clip.is_none());
    assert_eq!(r.world.pos(), start);
}

#[test]
fn peek_follows_the_window_and_escapes_if_it_closes() {
    let mut r = Rig::new();
    r.window(rect(550., 410., 1130., 790.));
    r.ask("peek");
    let mut clipped = false;
    for _ in 0..170 {
        if r.tick(16).clip.is_some() {
            clipped = true;
            break;
        }
    }
    assert!(clipped);
    r.desktop.windows.clear();
    let result = r.tick(16);
    assert_eq!(result.event, Some("dropped"));
    assert!(result.clip.is_none());
    r.frames(160);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn climbs_to_screen_ceiling_then_releases() {
    let mut r = Rig::new();
    r.ask("hang");
    r.frames(370);
    assert!(matches!(r.world.mode, Mode::Hanging { .. }));
    assert_eq!(r.world.body.y, r.world.size.grip);
    r.frames(640);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn travel_remains_on_its_surface_while_a_routine_is_busy() {
    let mut r = Rig::new();
    r.occupied = true;
    r.world.travel("left_edge", 2.);
    assert!(!r.world.arrived());
    let walking = r.frames(10);
    assert_eq!(walking.pose, Some("left"));
    assert!(!walking.flip);
    r.frames(460);
    assert!(r.world.arrived());
    assert_eq!(r.world.body.x, r.world.size.half);
    assert!(r.world.left());
    assert!(r.world.try_action("taskbar", &r.prefs));
    assert!(r.frames(5).clip.is_some());
}

#[test]
fn no_unrequested_pointer_or_window_changes_even_for_explicit_previews() {
    let mut r = Rig::new();
    r.prefs = serde_json::from_str("{}").unwrap();
    r.window(rect(200., 215., 980., 790.));
    r.desktop.cursor = Some((720., 730.));
    for action in ["prank", "push", "pull"] {
        assert!(!r.world.action(action, &r.prefs));
        assert!(!r.world.try_action(action, &r.prefs));
    }
    r.frames(3600);
    assert_eq!((r.desktop.slides, r.desktop.carries), (0, 0));
    assert!(r.desktop.scans < 220);
}

#[test]
fn pushing_and_pulling_stop_at_the_display_edge_or_on_revocation() {
    let mut r = Rig::new();
    r.prefs.push = true;
    r.window(rect(900., 400., 1185., 790.));
    r.ask("push");
    r.frames(300);
    assert!(r.desktop.slides > 0);
    assert!(r.desktop.windows[0].rect.right <= 1200.);
    r.window(rect(800., 400., 1320., 790.));
    r.ask("pull");
    for _ in 0..260 {
        r.tick(16);
        if r.desktop.windows[0].rect.right < 1310. {
            break;
        }
    }
    let stop = r.desktop.windows[0].rect;
    assert!(stop.right < 1310.);
    r.prefs.push = false;
    r.frames(160);
    assert_eq!(r.desktop.windows[0].rect, stop);
}

#[test]
fn user_mouse_motion_interrupts_a_permitted_prank_immediately() {
    let mut r = Rig::new();
    r.prefs.prank = true;
    r.desktop.cursor = Some((880., 750.));
    r.frames(100);
    r.ask("prank");
    for _ in 0..250 {
        r.tick(16);
        if r.desktop.carries >= 3 {
            break;
        }
    }
    let carries = r.desktop.carries;
    assert!(carries >= 3);
    r.desktop.cursor = Some((500., 385.));
    r.frames(40);
    assert_eq!(r.desktop.carries, carries);
    assert_eq!(r.desktop.cursor, Some((500., 385.)));
}

#[test]
fn look_direction_uses_the_sixteen_v2_cells_without_mirroring() {
    let mut r = Rig::new();
    for i in 0..16 {
        let a = std::f32::consts::PI * i as f32 / 8.;
        assert_eq!(movement::look_frame((a.sin(), -a.cos())), i);
    }
    let mut artwork = RgbaImage::new(W * 16, H);
    for (x, y, p) in artwork.enumerate_pixels_mut() {
        if (42..=148).contains(&(x % W)) && (42..=198).contains(&y) {
            *p = Rgba([230, 92, 155, 255]);
        }
    }
    r.art.insert("look", "环顾", artwork).unwrap();
    r.world.art_changed();
    let (x, y) = r.world.pos();
    r.desktop.cursor = Some((x - 300., y - r.world.size.body * 0.72));
    let look = r.tick(16);
    assert_eq!((look.pose, look.hold, look.flip), (Some("look"), Some(12), false));
    r.prefs.look = false;
    assert_eq!(r.tick(16).pose, None);
}

#[test]
fn xiaoke_sits_on_her_authored_guide_and_restores_the_ledge() {
    let mut r = Rig::new();
    r.art = Book::load(include_bytes!("../../assets/xiaoke/spritesheet.webp")).unwrap();
    for (name, bytes) in [
        (
            "sit",
            include_bytes!(concat!(env!("OUT_DIR"), "/sit.webp")).as_slice(),
        ),
        (
            "climb",
            include_bytes!(concat!(env!("OUT_DIR"), "/climb.webp")).as_slice(),
        ),
        (
            "push",
            include_bytes!(concat!(env!("OUT_DIR"), "/push.webp")).as_slice(),
        ),
        (
            "pull",
            include_bytes!(concat!(env!("OUT_DIR"), "/pull.webp")).as_slice(),
        ),
        (
            "hang",
            include_bytes!(concat!(env!("OUT_DIR"), "/hang.webp")).as_slice(),
        ),
    ] {
        r.art
            .insert(name, name, litepet_core::art::decode(bytes).unwrap())
            .unwrap();
    }
    r.world.art_changed();
    r.window(rect(590., 450., 1180., 750.));
    r.ask("windows");
    let sitting = r.frames(130);
    assert_eq!(sitting.pose, Some("sit"));
    let guide = |id: &str| super::artwork::GUIDES.iter().find(|v| v.0 == id).unwrap();
    let seat = (1. - guide("sit").1.unwrap()) * 143.;
    assert!((sitting.y as f32 + seat - 450.).abs() < 1.);
    for (id, edge) in [
        ("push", r.world.size.push_x),
        ("pull", r.world.size.pull_x),
        ("climb", r.world.size.climb_x),
    ] {
        assert!((edge - (guide(id).2.unwrap() - 0.5) * 132.).abs() < 0.5, "{id}");
    }
    let spot = r.world.spot();
    assert!(spot[1] < sitting.y);
    r.world.reset(Some(spot));
    r.frames(5);
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
}

#[test]
fn a_window_moved_by_the_user_no_longer_qualifies_for_a_push() {
    let mut r = Rig::new();
    r.prefs.push = true;
    r.window(rect(490., 340., 940., 790.));
    r.ask("push");
    r.desktop.windows[0].rect.left += 7.;
    r.frames(400);
    assert_eq!(r.desktop.slides, 0);
}

#[test]
fn a_vertical_ramp_leaves_the_pet_on_solid_ground() {
    let mut r = Rig::new();
    r.prefs.push = true;
    r.window(rect(610., 280., 925., 470.));
    r.ask("push");
    r.frames(900);
    assert!(r.desktop.slides > 0);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
}

#[test]
fn cursor_rest_and_return_each_trigger_once() {
    let mut r = Rig::new();
    r.prefs.chase = true;
    r.desktop.cursor = Some((10., 10.));
    let count = (0..140)
        .filter(|_| r.tick(60).event == Some("cursor_rest"))
        .count();
    assert_eq!(count, 1);
    r.tick(90_000);
    r.desktop.cursor = Some((1040., 745.));
    assert_eq!(r.tick(16).pose, Some("wave"));
    r.desktop.cursor = Some((10., 10.));
    r.frames(110);
    r.desktop.cursor = Some((1040., 745.));
    assert_eq!(r.tick(16).pose, None);
}

#[test]
fn dragging_across_dpi_boundaries_preserves_the_grabbed_pixel() {
    let mut r = Rig::new();
    r.desktop.screens.push(display(-1200., 0.));
    r.tick(310);
    let (x, y) = r.world.pos();
    r.world.drag_begin(x as i32 - 20, y as i32 - 80);
    r.world.drag_move(-3, 450);
    assert_eq!(r.world.pos(), (17., 530.));
    r.world.drag_move(-400, 450);
    r.now += Duration::from_millis(16);
    let held = r
        .world
        .step(&mut r.desktop, r.now, &r.prefs, &r.art, (264, 286), true);
    assert_eq!(held.pose, Some("held"));
    assert_eq!(r.world.pos(), (-360., 610.));
    assert_eq!(held.x + 92, -400);
}

#[test]
fn canceling_a_peek_after_a_live_window_move_does_not_apply_the_delta_twice() {
    let mut r = Rig::new();
    r.window(rect(450., 415., 1150., 760.));
    r.ask("peek");
    for _ in 0..170 {
        if r.tick(16).clip.is_some() {
            break;
        }
    }
    let Mode::Hiding(hide) = r.world.mode else {
        panic!("expected a window peek")
    };
    let expected = hide.entry.0 - 150.;
    r.desktop.windows[0].rect.left -= 150.;
    r.desktop.windows[0].rect.right -= 150.;
    r.tick(16);
    r.ask("stop");
    assert_eq!(r.world.pos(), (expected, 415.));
    assert_eq!(r.world.ground, Some(Ground::Window(7)));
}

#[test]
fn travel_requested_during_a_hop_starts_on_landing_and_can_be_overridden() {
    let mut r = Rig::new();
    r.ask("hop");
    r.occupied = true;
    r.world.travel("left_edge", 2.);
    assert!(!r.world.arrived());
    assert_eq!(r.world.ground, None);
    r.frames(80);
    assert!(r.world.left() && !r.world.arrived());
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
    r.drag((406., 740.));
    r.frames(100);
    assert!(r.world.arrived());
    assert!((r.world.body.x - 406.).abs() < 1.);
}

#[test]
fn an_explicit_taskbar_game_from_a_window_first_hops_to_the_floor() {
    let mut r = Rig::new();
    r.window(rect(600., 410., 1150., 760.));
    r.ask("windows");
    r.frames(90);
    r.ask("taskbar");
    assert!(matches!(r.world.mode, Mode::Flying));
    let f = r.frames(125);
    assert_eq!(r.world.ground, Some(Ground::Floor(0)));
    assert_eq!(f.clip.unwrap().bottom, 800.);
}

#[test]
fn reordered_displays_do_not_move_the_pet_to_the_neighboring_floor() {
    let mut r = Rig::new();
    r.desktop
        .screens
        .extend([display(-1200., 0.), display(0., -840.), display(0., 840.)]);
    r.tick(330);
    r.drag((725., 1460.));
    r.frames(80);
    assert_eq!(r.world.ground, Some(Ground::Floor(3)));
    let before = r.world.pos();
    r.desktop.screens.swap(2, 3);
    r.tick(330);
    assert_eq!(r.world.pos(), before);
    assert_eq!(r.world.ground, Some(Ground::Floor(2)));
}
