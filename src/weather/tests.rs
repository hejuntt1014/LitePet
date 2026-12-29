use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    thread,
};

fn live(name: &str, lat: f64, lon: f64) -> Options {
    Options {
        mode: "live".into(),
        place: Some(Place {
            name: name.into(),
            lat,
            lon,
        }),
        ..Default::default()
    }
}

fn berlin() -> Options {
    live("柏林", 52.52437, 13.41053)
}
fn paris() -> Options {
    live("巴黎", 48.8566, 2.3522)
}

fn reading(code: u8, temp: f64) -> String {
    json!({
        "current":{"time":"2026-12-28T14:15","temperature_2m":temp,"weather_code":code,"cloud_cover":83,"wind_speed_10m":59.2},
        "daily":{"temperature_2m_min":[-4.2],"temperature_2m_max":[16.5]}
    }).to_string()
}

fn local() -> (Weather, TcpListener) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut w = Weather::default();
    w.endpoints.local = Some(format!("http://{}", listener.local_addr().unwrap()));
    (w, listener)
}

fn request(
    l: &TcpListener,
    w: &mut Weather,
    opts: &Options,
    enabled: bool,
    now: Instant,
) -> (TcpStream, String) {
    let start = Instant::now();
    let mut conn = loop {
        w.tick(opts, enabled, now);
        match l.accept() {
            Ok((conn, _)) => break conn,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => panic!("{e}"),
        }
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "no request: {}",
            w.status(opts)
        );
        thread::sleep(Duration::from_millis(3));
    };
    conn.set_nonblocking(false).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let mut reader = BufReader::new(&mut conn);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut header = String::new();
    loop {
        header.clear();
        if reader.read_line(&mut header).unwrap() == 0 || header == "\r\n" {
            break;
        }
    }
    (conn, line)
}

fn reply(mut conn: TcpStream, status: u16, body: &str) {
    write!(conn,"HTTP/1.1 {status} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
}

fn finish(w: &mut Weather, opts: &Options, enabled: bool, now: Instant) -> Value {
    let start = Instant::now();
    loop {
        let changed = w.tick(opts, enabled, now);
        let status = w.status(opts);
        if status["busy"] == false && status["searching"] == false {
            assert!(changed);
            return status;
        }
        assert!(start.elapsed() < Duration::from_secs(5));
        thread::sleep(Duration::from_millis(3));
    }
}

#[test]
fn defaults_and_local_presets_do_not_connect_even_when_refresh_is_clicked() {
    let (mut w, l) = local();
    let mut opts: Options = serde_json::from_str("{}").unwrap();
    assert_eq!(opts, Options::default());
    assert_eq!(opts.mode, "theme");
    assert!(opts.place.is_none());
    let now = Instant::now();
    w.tick(&opts, true, now);
    assert_eq!(w.status(&opts)["atmosphere"]["kind"], "theme");
    assert_eq!(w.status(&opts)["atmosphere"]["season"], "auto");
    opts.place = berlin().place;
    for mode in ["auto", "clear", "cloud", "rain", "storm", "snow", "fog", "theme"] {
        opts.mode = mode.into();
        assert!(w.tick(&opts, true, now));
        w.refresh();
        assert!(!w.locator.busy());
        assert!(!w.tick(&opts, true, now));
        assert!(!w.forecast.busy() && !w.lookup.busy());
        if mode != "auto" {
            assert_eq!(w.status(&opts)["atmosphere"]["kind"], mode);
        }
    }
    opts.mode = "live".into();
    opts.place = None;
    assert!(opts.validate().is_ok());
    w.tick(&opts, true, now);
    w.refresh();
    assert!(!w.tick(&opts, true, now));
    assert!(!w.forecast.busy());
    assert!(l.accept().is_err());
}

#[test]
fn widget_fetches_local_conditions_independently_of_the_art_and_can_be_disabled() {
    let (mut weather, listener) = local();
    let t = Instant::now();
    let mut options = berlin();
    options.mode = "snow".into();
    // Older offline profiles may have a remembered location and badge=true.
    // They must not start background traffic on upgrade.
    weather.tick(&options, true, t);
    assert!(!options.show_widget());
    assert!(!weather.forecast.busy());
    options.widget = true;
    let (stream, _) = request(&listener, &mut weather, &options, true, t);
    reply(stream, 200, &reading(0, 14.2));
    let forecast = finish(&mut weather, &options, true, t);
    assert_eq!(forecast["current"]["kind"], "clear");
    assert_eq!(forecast["atmosphere"]["kind"], "snow");
    assert_eq!(forecast["current"]["temperature"], 14.2);
    options.mode = "rain".into();
    assert!(weather.tick(&options, true, t));
    assert_eq!(weather.status(&options)["atmosphere"]["kind"], "rain");
    assert!(!weather.forecast.busy());
    options.badge = false;
    weather.tick(&options, true, t + REFRESH);
    assert!(!options.show_widget() && !weather.forecast.busy());
    assert!(weather.status(&options)["current"].is_null());
    assert!(listener.accept().is_err());
}

fn by_ip() -> Options {
    Options {
        widget: true,
        auto_locate: true,
        mode: "snow".into(),
        ..Default::default()
    }
}

const IP_CITY: &str = r#"{"success":true,"city":"海风站","region":"海岸","country":"中国","latitude":22.56,"longitude":113.78,"ip":"192.0.2.123"}"#;

#[test]
#[ignore = "online check of approximate IP location and current weather"]
fn resolve_and_fetch_public_weather() -> Result<()> {
    let mut w = Weather::default();
    let opts = by_ip();
    let start = Instant::now();
    w.tick(&opts, false, start);
    w.refresh();
    loop {
        w.tick(&opts, false, Instant::now());
        let state = w.status(&opts);
        // Do not print the location, coordinates, response or provider URL.
        ensure!(state["error"] == "", "{}", state["error"]);
        if state["busy"] == false {
            ensure!(state["place"].as_str().is_some_and(|s| !s.is_empty()));
            ensure!(state["current"]["temperature"].is_number());
            ensure!(state["current"]["kind"].is_string());
            ensure!(state["atmosphere"]["kind"] == "snow");
            ensure!(opts.place.is_none());
            return Ok(());
        }
        ensure!(
            start.elapsed() < Duration::from_secs(25),
            "weather check timed out"
        );
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn ip_lookup_is_scoped_to_active_weather_and_not_repeated_each_refresh() {
    let (mut w, listener) = local();
    let now = Instant::now();
    let mut opts = by_ip();
    opts.widget = false;
    w.tick(&opts, true, now);
    w.refresh();
    w.relocate();
    w.tick(&opts, true, now);
    assert!(!w.locator.busy() && listener.accept().is_err());
    opts.widget = true;
    w.tick(&opts, false, now);
    assert!(!w.locator.busy() && listener.accept().is_err());
    w.refresh();
    let (geo, first) = request(&listener, &mut w, &opts, false, now);
    assert!(first.starts_with("GET /locate "));
    assert_eq!(w.status(&opts)["locating"], true);
    reply(geo, 200, IP_CITY);
    let (forecast, second) = request(&listener, &mut w, &opts, false, now);
    assert!(second.starts_with("GET /forecast?latitude=22.56000&longitude=113.78000&"));
    reply(forecast, 200, &reading(0, 12.));
    let view = finish(&mut w, &opts, false, now);
    assert_eq!(view["place"], "海风站 · 海岸 · 中国");
    assert_eq!(view["current"]["temperature"], 12.);
    assert_eq!(view["atmosphere"]["kind"], "snow");
    assert!(!view.to_string().contains("192.0.2.123"));
    assert!(opts.place.is_none());
    let (again, line) = request(&listener, &mut w, &opts, true, now + REFRESH);
    assert!(line.starts_with("GET /forecast?"));
    reply(again, 200, &reading(3, 13.));
    finish(&mut w, &opts, true, now + REFRESH);
    w.relocate();
    let (geo, line) = request(&listener, &mut w, &opts, true, now + REFRESH);
    assert!(line.starts_with("GET /locate "));
    let disabled = Options::default();
    w.tick(&disabled, true, now + REFRESH);
    reply(geo, 200, IP_CITY);
    w.tick(&disabled, true, now + REFRESH);
    assert!(!w.locator.busy() && w.located.is_none() && listener.accept().is_err());
}

#[test]
fn manual_city_wins_even_if_an_ip_lookup_finishes_late() {
    let (mut w, listener) = local();
    let t = Instant::now();
    let mut opts = by_ip();
    let (ip, _) = request(&listener, &mut w, &opts, true, t);
    opts.place = paris().place;
    assert!(!opts.locate_by_ip());
    let (forecast, line) = request(&listener, &mut w, &opts, true, t);
    assert!(line.contains("latitude=48.85660"));
    reply(ip, 200, IP_CITY);
    reply(forecast, 200, &reading(3, 9.));
    let view = finish(&mut w, &opts, true, t);
    assert_eq!(view["place"], "巴黎");
    assert_eq!(view["current"]["temperature"], 9.);
    assert!(!w.locator.busy() && w.located.is_none());
    w.relocate();
    w.tick(&opts, true, t);
    assert!(listener.accept().is_err());
}

#[test]
fn manual_search_before_enabling_the_widget_never_requests_ip() {
    let (mut w, listener) = local();
    let t = Instant::now();
    let mut opts = Options::default();
    w.tick(&opts, true, t);
    w.search("柏林").unwrap();
    let (search, line) = request(&listener, &mut w, &opts, true, t);
    assert!(line.starts_with("GET /search?"));
    reply(
        search,
        200,
        r#"{"results":[{"name":"柏林","latitude":52.52,"longitude":13.41}]}"#,
    );
    let view = finish(&mut w, &opts, true, t);
    assert_eq!(view["results"][0]["name"], "柏林");
    opts.place = berlin().place;
    w.tick(&opts, true, t);
    assert!(!w.locator.busy() && !w.forecast.busy() && listener.accept().is_err());
    opts.widget = true;
    let (forecast, line) = request(&listener, &mut w, &opts, true, t);
    assert!(line.contains("latitude=52.52437"));
    reply(forecast, 200, &reading(3, 8.));
    assert_eq!(finish(&mut w, &opts, true, t)["place"], "柏林");
}

#[test]
fn failed_ip_lookup_is_bounded_and_still_allows_a_manual_city() {
    for bad in [
        r#"{"success":false,"message":"sensitive"}"#,
        r#"{"success":true,"city":"A","latitude":0,"longitude":-190}"#,
        r#"{"success":true,"city":"","latitude":0,"longitude":90}"#,
    ] {
        assert!(api::parse_location(bad.as_bytes()).is_err());
    }
    let (mut w, listener) = local();
    let t = Instant::now();
    let mut opts = by_ip();
    let (geo, _) = request(&listener, &mut w, &opts, true, t);
    reply(geo, 429, "do not show this response");
    let view = finish(&mut w, &opts, true, t);
    assert!(view["error"].as_str().unwrap().contains("手动选择城市"));
    assert!(view["place"].is_null() && view["current"].is_null());
    w.tick(&opts, true, t + Duration::from_secs(160));
    assert!(!w.locator.busy() && listener.accept().is_err());
    opts.place = berlin().place;
    opts.auto_locate = false;
    let (forecast, line) = request(&listener, &mut w, &opts, true, t + Duration::from_secs(161));
    assert!(line.starts_with("GET /forecast?"));
    reply(forecast, 200, &reading(0, 16.));
    assert_eq!(
        finish(&mut w, &opts, true, t + Duration::from_secs(161))["error"],
        ""
    );
}

#[test]
fn city_input_and_coordinates_are_checked_before_requests() {
    let (mut w, _) = local();
    let t = Instant::now();
    for opts in [
        live("北", 91., 0.),
        live("南", 0., -181.),
        live("东", f64::NAN, 0.),
        live("", 0., 0.),
        live("西", 0., f64::INFINITY),
    ] {
        assert!(opts.validate().is_err());
        w.tick(&opts, true, t);
        assert!(!w.forecast.busy());
    }
    for bad in [
        json!({"mode":"network"}),
        json!({"season":"aaa"}),
        json!({"time":"noon"}),
    ] {
        assert!(
            serde_json::from_value::<Options>(bad)
                .unwrap()
                .validate()
                .is_err()
        );
    }
    w.tick(&berlin(), false, t);
    for term in ["", " ", "A", "a\nb", &"a".repeat(81)] {
        assert!(w.search(term).is_err());
    }
    assert!(!w.lookup.busy());
}

#[test]
fn explicit_search_while_wall_is_off_is_encoded_and_only_latest_results_are_visible() {
    let (mut w, l) = local();
    let t = Instant::now();
    let opts = Options {
        mode: "live".into(),
        ..Default::default()
    };
    w.tick(&opts, false, t);
    w.search("柏林").unwrap();
    let (older, first) = request(&l, &mut w, &opts, false, t);
    assert!(first.contains("name=%E6%9F%8F%E6%9E%97"));
    w.search("Paris, France").unwrap();
    reply(
        older,
        200,
        r#"{"results":[{"name":"Berlin","latitude":52.52,"longitude":13.41}]}"#,
    );
    let (newer, second) = request(&l, &mut w, &opts, false, t);
    assert!(second.contains("Paris%2C+France") && second.contains("language=zh"));
    assert_eq!(w.status(&opts)["results"], json!([]));
    reply(
        newer,
        200,
        r#"{"results":[{"name":"巴黎","latitude":48.8566,"longitude":2.3522,"admin1":"巴黎","country":"法国"},{"name":"巴黎","latitude":48.8566,"longitude":2.3522,"admin1":"巴黎","country":"法国"},{"name":"invalid","latitude":999,"longitude":2.3522}]}"#,
    );
    let status = finish(&mut w, &opts, false, t);
    assert_eq!(
        status["results"],
        json!([{"name":"巴黎 · 法国","lat":48.8566,"lon":2.3522}])
    );
    assert!(status["current"].is_null());
    w.search("unknown").unwrap();
    let (missing, _) = request(&l, &mut w, &opts, false, t);
    reply(missing, 200, "{}");
    let status = finish(&mut w, &opts, false, t);
    assert_eq!(status["results"], json!([]));
    assert!(status["searchError"].as_str().unwrap().contains("没有找到"));
}

#[test]
fn preview_fetches_once_and_reopening_uses_the_cache() {
    let (mut w, l) = local();
    let t = Instant::now();
    let opts = berlin();
    w.tick(&opts, false, t);
    assert!(!w.forecast.busy());
    w.refresh();
    w.refresh();
    let (conn, line) = request(&l, &mut w, &opts, false, t);
    assert!(
        line.contains("latitude=52.52437")
            && line.contains("longitude=13.41053")
            && line.contains("timezone=auto")
    );
    assert!(!line.contains("name="));
    reply(conn, 200, &reading(95, 12.3));
    let status = finish(&mut w, &opts, false, t);
    assert_eq!(status["current"]["label"], "雷雨");
    assert_eq!(status["current"]["temperature"], 12.3);
    assert_eq!(status["current"]["min"], -4.2);
    assert_eq!(status["atmosphere"]["kind"], "storm");
    assert_eq!(status["atmosphere"]["wind"], 1.);
    assert!(status["updatedAt"].is_i64());
    assert!(w.tick(&opts, true, t + Duration::from_secs(10)));
    assert!(!w.tick(&opts, true, t + REFRESH - Duration::from_secs(1)));
    w.tick(&opts, false, t + REFRESH);
    assert!(!w.forecast.busy());
    assert_eq!(w.status(&opts)["stale"], true);
    w.tick(&opts, false, t + EXPIRE);
    assert!(w.status(&opts)["current"].is_null());
    assert!(l.accept().is_err());
}

#[test]
fn changing_cities_cancels_old_results_and_does_not_mix_forecasts() {
    let (mut w, l) = local();
    let t = Instant::now();
    let first = berlin();
    let second = paris();
    let (a, _) = request(&l, &mut w, &first, true, t);
    w.tick(&second, true, t);
    reply(a, 200, &reading(65, 11.));
    let (b, _) = request(&l, &mut w, &second, true, t);
    assert!(w.status(&second)["current"].is_null());
    reply(b, 200, &reading(71, -2.));
    assert_eq!(finish(&mut w, &second, true, t)["current"]["temperature"], -2.);
    assert!(w.status(&first)["current"].is_null());
    let (c, _) = request(&l, &mut w, &first, true, t);
    reply(c, 200, &reading(0, 3.));
    assert_eq!(finish(&mut w, &first, true, t)["current"]["temperature"], 3.);
    w.tick(&second, true, t);
    assert_eq!(w.status(&second)["current"]["temperature"], -2.);
    assert!(!w.forecast.busy());
}

#[test]
fn failure_keeps_current_city_then_backs_off_and_recovers() {
    let (mut w, l) = local();
    let mut t = Instant::now();
    let opts = berlin();
    let (initial, _) = request(&l, &mut w, &opts, true, t);
    reply(initial, 200, &reading(45, 4.));
    finish(&mut w, &opts, true, t);
    t += REFRESH;
    for (status, delay) in [(429, 180u64), (503, 360), (503, 720), (503, 1200)] {
        let (conn, _) = request(&l, &mut w, &opts, true, t);
        reply(conn, status, "provider error should not be displayed");
        let data = finish(&mut w, &opts, true, t);
        assert_eq!(data["stale"], true);
        assert_eq!(data["atmosphere"]["kind"], "fog");
        assert!(!data["error"].as_str().unwrap().contains("provider"));
        assert!(data["error"].as_str().unwrap().len() > 3);
        t += Duration::from_secs(delay);
        w.tick(&opts, true, t - Duration::from_secs(1));
        assert!(!w.forecast.busy());
    }
    let (conn, _) = request(&l, &mut w, &opts, true, t);
    reply(conn, 200, &reading(0, 14.));
    let status = finish(&mut w, &opts, true, t);
    assert_eq!(status["error"], "");
    assert_eq!(status["current"]["temperature"], 14.);
    assert_eq!(status["stale"], false);
    assert!(w.retry.is_none());
}

#[test]
fn calendar_matches_train_assets_and_manual_selections_override_it() {
    let mut opts = Options {
        mode: "auto".into(),
        ..Default::default()
    };
    for (day, season) in [
        (1, "winter"),
        (61, "winter"),
        (62, "spring"),
        (151, "spring"),
        (152, "summer"),
        (257, "summer"),
        (258, "autumn"),
        (337, "autumn"),
        (338, "winter"),
        (366, "winter"),
    ] {
        assert_eq!(sky::resolve(&opts, None, day, 120).season, season);
    }
    opts.season = "summer".into();
    opts.time = "clock".into();
    for hour in 0..120 {
        let a = sky::resolve(&opts, None, 366, hour);
        assert_eq!(a.season, "summer");
        assert_eq!(a.time, "clock");
        assert_eq!(a.kind, sky::resolve(&opts, None, 366, hour).kind);
        assert!(matches!(a.kind, "clear" | "cloud" | "rain"));
    }
}

#[test]
fn weather_codes_and_bad_payloads() {
    let opts = berlin();
    for code in [
        0, 1, 2, 3, 45, 48, 51, 53, 55, 56, 57, 61, 63, 65, 66, 67, 71, 73, 75, 77, 80, 81, 82, 85, 86, 95,
        96, 97, 99,
    ] {
        let data = api::parse_current(reading(code, 3.).as_bytes()).unwrap();
        let a = sky::resolve(&opts, Some(&data), 15, 765);
        assert!(
            [a.wind, a.cloud, a.rain, a.snow, a.fog, a.storm]
                .iter()
                .all(|v| (0.0..=1.0).contains(v))
        );
        assert_eq!(a.snow > 0., matches!(code, 71 | 73 | 75 | 77 | 85 | 86));
        assert_eq!(a.fog > 0., matches!(code, 45 | 48));
        assert_eq!(a.storm > 0., code >= 95);
    }
    assert!(api::parse_current(b"{}").is_err());
    assert!(api::parse_current(reading(69, 1.).as_bytes()).is_err());
    assert!(api::parse_current(reading(1, 1.).replace("[-4.2]", "[]").as_bytes()).is_err());
    assert!(api::parse_current(reading(1, 1.).replace("14:15", "28:15").as_bytes()).is_err());
}

#[test]
fn exiting_live_revokes_both_workers_even_if_the_same_place_is_reselected() {
    let (mut w, l) = local();
    let t = Instant::now();
    let opts = berlin();
    w.tick(&opts, false, t);
    w.search("Paris").unwrap();
    let (search, _) = request(&l, &mut w, &opts, false, t);
    w.refresh();
    let (forecast, _) = request(&l, &mut w, &opts, false, t);
    let theme = Options::default();
    w.tick(&theme, true, t);
    assert!(!w.forecast.busy() && !w.lookup.busy());
    reply(
        search,
        200,
        r#"{"results":[{"name":"Paris","latitude":48.85,"longitude":2.35}]}"#,
    );
    reply(forecast, 200, &reading(61, 6.));
    w.tick(&opts, false, t);
    w.refresh();
    let (new, _) = request(&l, &mut w, &opts, false, t);
    assert!(w.status(&opts)["current"].is_null());
    reply(new, 200, &reading(0, 10.));
    let status = finish(&mut w, &opts, false, t);
    assert_eq!(status["current"]["temperature"], 10.);
    assert_eq!(status["results"], json!([]));
    assert_eq!(status["searchError"], "");
}

#[test]
fn an_older_observation_cannot_replace_a_fresher_one_after_manual_refresh() {
    let (mut w, l) = local();
    let t = Instant::now();
    let opts = paris();
    let (a, _) = request(&l, &mut w, &opts, true, t);
    reply(a, 200, &reading(3, 11.));
    finish(&mut w, &opts, true, t);
    w.refresh();
    let (b, _) = request(&l, &mut w, &opts, true, t);
    reply(b, 200, &reading(0, 15.).replace("14:15", "13:15"));
    let result = finish(&mut w, &opts, true, t);
    assert_eq!(result["current"]["temperature"], 11.);
    assert_eq!(result["stale"], true);
    let t = t + Duration::from_secs(180);
    let (c, _) = request(&l, &mut w, &opts, true, t);
    reply(c, 200, &reading(0, 15.).replace("14:15", "14:30"));
    let result = finish(&mut w, &opts, true, t);
    assert_eq!(result["current"]["temperature"], 15.);
    assert_eq!(result["stale"], false);
}

#[test]
fn explicit_two_letter_country_hint_becomes_a_separate_filter() {
    let (mut w, l) = local();
    let t = Instant::now();
    let opts = Options {
        mode: "live".into(),
        ..Default::default()
    };
    w.tick(&opts, false, t);
    w.search("Berlin， de").unwrap();
    let (search, line) = request(&l, &mut w, &opts, false, t);
    assert!(line.contains("countryCode=DE") && line.contains("name=Berlin&"));
    reply(
        search,
        200,
        r#"{"results":[{"name":"Berlin","latitude":52.52437,"longitude":13.41053,"country":"德国"}]}"#,
    );
    assert_eq!(
        finish(&mut w, &opts, false, t)["results"][0]["name"],
        "Berlin · 德国"
    );
}
