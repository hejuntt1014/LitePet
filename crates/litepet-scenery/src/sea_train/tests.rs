use super::*;
use serde_json::{Value, json};

#[test]
fn automatic_line_keeps_running_without_chat_and_resumes_after_a_hold() {
    let climate = Climate::from_value(Line::Sea, &Value::Null);
    let mut sim = Sim::new((1600., 900.), Line::Sea, climate);
    let step = |s: &mut Sim, busy| {
        s.dt = 1. / 30.;
        s.t += s.dt;
        s.landed += s.dt;
        s.travel(busy);
    };
    let mut stages = vec![];
    for _ in 0..1200 {
        step(&mut sim, false);
        if let Some(j) = &sim.journey
            && stages.last() != Some(&j.stage)
        {
            stages.push(j.stage);
        }
        if sim.reached == 1 && sim.journey.is_none() {
            break;
        }
    }
    assert_eq!(
        stages,
        [
            Stage::Coming,
            Stage::Boarding,
            Stage::Riding,
            Stage::Alighting,
            Stage::Leaving
        ]
    );
    assert_eq!(sim.reached, 1);
    assert!(sim.riders.is_empty() && !sim.story.running);
    for _ in 0..760 {
        step(&mut sim, true);
    }
    assert!(sim.story.running && sim.signal > 0.95);
    assert!(
        sim.journey
            .as_ref()
            .is_some_and(|j| j.stage == Stage::Riding && j.speed < 1.)
    );
    for _ in 0..900 {
        step(&mut sim, false);
        if sim.reached == 2 && sim.journey.is_none() {
            break;
        }
    }
    assert_eq!(sim.reached, 2);
    assert!(sim.signal < 0.01 && sim.journey.is_none());
}

#[test]
fn station_memory_stays_bounded_without_reusing_destination_numbers() {
    let mut route = Story::new(true);
    for number in 0..10_000 {
        let last = route.turns.last().map(|turn| turn.seed);
        let from = route.depart();
        assert_eq!(route.base + from as u64, number);
        if let Some(seed) = last {
            assert_eq!(route.turns[from - 1].seed, seed);
        }
        assert!((1..=48).contains(&route.turns.len()));
    }
}

#[test]
fn distant_stations_can_expire_without_changing_the_sky() {
    let climate = Climate::from_value(Line::Stars, &Value::Null);
    let mut sim = Sim::new((1600., 900.), Line::Stars, climate);
    for _ in 0..48 {
        sim.story.depart();
    }
    sim.reached = 48;
    let (a, _, lit) = sim.figure();
    sim.reached = sim.story.depart();
    let (b, _, after) = sim.figure();
    assert_eq!(a.name, b.name);
    assert_eq!(lit, after);
}

#[test]
fn home_keeps_each_platform_and_its_passenger_in_frame() {
    let ratio = crate::panel_right(&json!({"panelRight":0.83}), false, 1046.).unwrap();
    for line in [Line::Sea, Line::Stars] {
        let climate = Climate::from_value(line, &Value::Null);
        let mut sim = Sim::new((1226., 900.), line, climate);
        for kind in 0..3 {
            sim.story.depart();
            sim.story.turns[kind].seed = (kind as u64) << 23;
            sim.reached = kind + 1;
            for (w, h, panel) in [
                (1226., 900., ratio),
                (680., 1100., 872. / 1020.),
                (1920., 900., 0.7),
            ] {
                sim.size = (w, h);
                sim.panel_right = Some(panel);
                let p = sim.place();
                let seat = sim.girl_at(&p).0;
                assert!(seat - koko::HALF_WIDTH * p.f > panel * w);
                assert!(seat + koko::HALF_WIDTH * p.f < w);
                let yard = sim.yard(sim.reached);
                let left = p.x - (yard.middle + yard.margin) * METRE * p.f;
                assert!(left > 0. && left + 15.2 * METRE * p.f <= w);
            }
        }
    }
}

#[test]
fn widening_the_home_window_during_braking_preserves_the_arrival_position() {
    let climate = Climate::from_value(Line::Stars, &Value::Null);
    let mut sim = Sim::new((1226., 900.), Line::Stars, climate);
    sim.panel_right = Some(0.83);
    let mut journey = Journey::new(sim.story.depart());
    journey.gap = sim.span();
    journey.gone = journey.gap;
    journey.stage = Stage::Alighting;
    sim.journey = Some(journey);
    sim.size = (2930., 900.);
    sim.panel_right = Some(0.72);
    let at_door = sim.girl_at(&sim.place());
    sim.journey = None;
    sim.reached = 1;
    let after = sim.girl_at(&sim.place());
    assert!((at_door.0 - after.0).abs() < 0.01);
    assert!((at_door.1 - after.1).abs() < 0.01);
}

#[test]
fn panel_placement_is_exclusive_to_wide_home_views() {
    let air = json!({"panelRight":0.83});
    assert_eq!(crate::panel_right(&Value::Null, false, 1046.), None);
    assert_eq!(crate::panel_right(&air, true, 1046.), None);
    assert_eq!(crate::panel_right(&json!({"panelRight":0.98}), false, 800.), None);
}

#[test]
fn still_preview_shares_the_weather_but_never_advances_time() {
    let scene = Climate::from_value(
        Line::Stars,
        &json!({"season":"autumn","kind":"snow","time":"night"}),
    );
    let mut sim = Sim::new((1600., 900.), Line::Stars, scene);
    sim.tick((1600., 900.), 5., scene, false, true, Some((88., 44.)));
    assert_eq!(sim.t, 0.);
    assert!(sim.pointer.is_none() && sim.journey.is_none());
    assert_eq!(sim.air.weather.snow, 0.8);
    assert_eq!(sim.air.season.autumn, 1.);
    let new = Climate::from_value(
        Line::Stars,
        &json!({"time":"day","season":"spring","kind":"rain"}),
    );
    sim.tick((1100., 900.), 1., new, false, true, None);
    assert_eq!(sim.air.hour, 12.);
    assert_eq!(sim.air.weather.rain, 0.7);
    assert_eq!(sim.air.season.spring, 1.);
    assert_eq!(sim.t, 0.);
}
