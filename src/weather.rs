//! A live scene and the independent widget share one forecast. Only a
//! user-selected IP mode resolves the public network's approximate city.
mod api;
mod sky;
#[cfg(test)]
mod tests;

use anyhow::{Result, ensure};
use api::{Current, Endpoints, Slot};
use chrono::{Datelike, Local};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const REFRESH: Duration = Duration::from_secs(20 * 60);
const EXPIRE: Duration = Duration::from_secs(2 * 60 * 60);

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Place {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

impl Place {
    fn validate(&self) -> Result<()> {
        ensure!(valid_text(&self.name, 1, 120), "请输入地点名称（最多 120 个字）");
        ensure!((-90.0..=90.0).contains(&self.lat), "纬度应在 -90 到 90 之间");
        ensure!((-180.0..=180.0).contains(&self.lon), "经度应在 -180 到 180 之间");
        Ok(())
    }
}

fn valid_text(s: &str, min: usize, max: usize) -> bool {
    s.trim().chars().count() >= min && s.chars().count() <= max && !s.chars().any(char::is_control)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Options {
    pub mode: String,
    pub season: String,
    pub time: String,
    pub place: Option<Place>,
    pub badge: bool,
    // A place left over from an older live preset is not permission to
    // fetch observations while the user is running an offline scene.
    pub widget: bool,
    pub auto_locate: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            mode: "theme".into(),
            season: "auto".into(),
            time: "scene".into(),
            place: None,
            badge: true,
            widget: false,
            auto_locate: false,
        }
    }
}

impl Options {
    pub fn show_widget(&self) -> bool {
        self.badge && (self.widget || self.mode == "live")
    }
    pub fn uses_forecast(&self) -> bool {
        self.mode == "live" || self.show_widget()
    }
    pub fn locate_by_ip(&self) -> bool {
        self.uses_forecast() && self.auto_locate && self.place.is_none()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(
            matches!(
                self.mode.as_str(),
                "theme" | "auto" | "live" | "clear" | "cloud" | "rain" | "storm" | "snow" | "fog"
            ),
            "请选择有效的天气模式"
        );
        ensure!(
            matches!(
                self.season.as_str(),
                "auto" | "spring" | "summer" | "autumn" | "winter"
            ),
            "请选择有效的季节"
        );
        ensure!(
            matches!(
                self.time.as_str(),
                "scene" | "clock" | "dawn" | "day" | "sunset" | "night"
            ),
            "请选择有效的时段"
        );
        if let Some(p) = &self.place {
            p.validate()?;
        }
        Ok(())
    }
}

struct Reading {
    place: Place,
    current: Current,
    fetched: Instant,
    updated_at: i64,
}

#[derive(Default)]
pub struct Weather {
    endpoints: Endpoints,
    settings: Option<Options>,
    enabled: bool,
    clock: Option<(u32, i64)>,
    now: Option<Instant>,
    cache: Vec<Reading>,
    forecast: Slot<Current>,
    locator: Slot<Place>,
    located: Option<Place>,
    preview: bool,
    error: String,
    failures: u32,
    retry: Option<Instant>,
    lookup: Slot<Vec<Place>>,
    query: String,
    results: Vec<Place>,
    search_error: String,
    changed: bool,
}

impl Weather {
    fn live(&self) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|opts| opts.uses_forecast() && opts.validate().is_ok())
    }

    fn cached(&self, place: &Place) -> Option<&Reading> {
        self.cache.iter().find(|r| r.place == *place)
    }

    /// Coalesce simultaneous refreshes with an existing request. Only tick()
    /// starts a worker, after rechecking the currently selected location.
    pub fn refresh(&mut self) {
        if self.live()
            && self
                .settings
                .as_ref()
                .is_some_and(|s| s.place.is_some() || s.locate_by_ip())
        {
            self.preview = true;
            self.changed = true;
        }
    }

    pub fn relocate(&mut self) {
        if self.settings.as_ref().is_some_and(Options::locate_by_ip) && !self.locator.busy() {
            self.reset_forecast();
            self.refresh();
        }
    }

    // A user can pick a city before enabling weather and avoid IP lookup entirely.
    pub fn search(&mut self, query: &str) -> Result<()> {
        let query = query.trim().replace('，', ",");
        ensure!(valid_text(&query, 2, 80), "请输入 2 到 80 个字的城市名或邮政编码");
        if self.lookup.busy() && self.query == query {
            return Ok(());
        }
        let url = self.endpoints.search(&query)?;
        self.query = query;
        self.results.clear();
        self.search_error.clear();
        self.lookup.submit(url);
        self.changed = true;
        Ok(())
    }

    fn reset_forecast(&mut self) {
        self.locator.cancel();
        self.located = None;
        self.forecast.cancel();
        self.preview = false;
        self.failures = 0;
        self.retry = None;
        self.error.clear();
    }

    fn poll_search(&mut self) -> bool {
        let Some(reply) = self.lookup.poll(api::parse_places) else {
            return false;
        };
        match reply {
            Ok(items) if items.is_empty() => {
                self.search_error = "没有找到该地点，请尝试拼音、英文名或邮政编码".into()
            }
            Ok(items) => self.results = items,
            Err(error) => self.search_error = error.to_string(),
        }
        true
    }

    fn poll_location(&mut self, now: Instant) -> bool {
        if !self.preview && self.retry.is_some_and(|when| when > now) {
            return false;
        }
        let started = !self.locator.busy();
        if started {
            let Ok(url) = self.endpoints.locate() else {
                self.failed(now, anyhow::anyhow!("IP 定位不可用，请手动选择城市"));
                return true;
            };
            self.locator.submit(url);
        }
        let Some(reply) = self.locator.poll(api::parse_location) else {
            return started;
        };
        match reply {
            Ok(place) => {
                self.located = Some(place);
                self.error.clear();
                self.retry = None;
                self.failures = 0;
            }
            Err(_) => self.failed(now, anyhow::anyhow!("IP 定位失败，请手动选择城市")),
        }
        true
    }

    fn poll_forecast(&mut self, place: &Place, enabled: bool, now: Instant) -> bool {
        let due = enabled
            && match self.retry {
                Some(retry) => now >= retry,
                None => self
                    .cached(place)
                    .is_none_or(|r| now.saturating_duration_since(r.fetched) >= REFRESH),
            };
        let mut started = false;
        if !self.forecast.busy() && (self.preview || due) {
            match self.endpoints.forecast(place) {
                Ok(url) => self.forecast.submit(url),
                Err(e) => {
                    self.failed(now, e);
                    return true;
                }
            }
            started = true;
        }
        let Some(reply) = self.forecast.poll(api::parse_current) else {
            return started;
        };
        self.preview = false;
        match reply {
            Ok(current)
                if self
                    .cached(place)
                    .is_some_and(|r| r.current.observed_at > current.observed_at) =>
            {
                self.failed(now, anyhow::anyhow!("天气服务返回了较早的数据，请稍后重试"));
            }
            Ok(current) => {
                self.cache.retain(|r| r.place != *place);
                if self.cache.len() >= 4 {
                    self.cache.remove(0);
                }
                self.cache.push(Reading {
                    place: place.clone(),
                    current,
                    fetched: now,
                    updated_at: chrono::Utc::now().timestamp(),
                });
                self.failures = 0;
                self.retry = None;
                self.error.clear();
            }
            Err(error) => self.failed(now, error),
        }
        true
    }

    fn failed(&mut self, now: Instant, error: anyhow::Error) {
        self.preview = false;
        self.error = error.to_string();
        let delay = Duration::from_secs(180 * (1u64 << self.failures.min(3))).min(REFRESH);
        self.retry = Some(now + delay);
        self.failures = self.failures.saturating_add(1);
    }

    pub fn tick(&mut self, opts: &Options, enabled: bool, now: Instant) -> bool {
        let local = Local::now();
        let clock = (local.ordinal(), local.timestamp().div_euclid(3600));
        let mut changed =
            std::mem::take(&mut self.changed) || self.enabled != enabled || self.clock != Some(clock);
        self.clock = Some(clock);
        self.enabled = enabled;
        let previous = self.now.replace(now);
        self.cache.retain(|r| {
            let age = now.saturating_duration_since(r.fetched);
            if age >= EXPIRE
                || (age >= REFRESH
                    && previous.is_some_and(|t| t.saturating_duration_since(r.fetched) < REFRESH))
            {
                changed = true;
            }
            age < EXPIRE
        });
        if self.settings.as_ref() != Some(opts) {
            changed = true;
            let valid = opts.validate().is_ok();
            if !valid
                || self.settings.as_ref().is_none_or(|s| {
                    s.uses_forecast() != opts.uses_forecast()
                        || s.locate_by_ip() != opts.locate_by_ip()
                        || s.place != opts.place
                })
            {
                self.reset_forecast();
            }
            if !opts.uses_forecast() || !valid {
                self.lookup.cancel();
                self.results.clear();
                self.search_error.clear();
                self.query.clear();
            }
            self.settings = Some(opts.clone());
        }
        changed |= self.poll_search();
        if !self.live() {
            return changed;
        }
        if !enabled && !self.preview {
            if self.forecast.busy() || self.locator.busy() {
                self.forecast.cancel();
                self.locator.cancel();
                changed = true;
            }
            return changed;
        }
        if opts.locate_by_ip() && self.located.is_none() {
            changed |= self.poll_location(now);
        }
        if let Some(place) = opts.place.as_ref().or(self.located.as_ref()).cloned() {
            changed |= self.poll_forecast(&place, enabled, now);
        }
        changed
    }

    pub fn status(&self, opts: &Options) -> Value {
        let live = self.live() && opts.uses_forecast();
        let same = live
            && self
                .settings
                .as_ref()
                .is_some_and(|s| s.place == opts.place && s.locate_by_ip() == opts.locate_by_ip());
        let place = opts
            .place
            .as_ref()
            .or_else(|| self.located.as_ref().filter(|_| same && opts.locate_by_ip()));
        let reading = if live {
            place.and_then(|p| self.cached(p))
        } else {
            None
        };
        let current = reading.map(|r| &r.current);
        let (day, hour) = self.clock.unwrap_or_else(|| {
            let now = Local::now();
            (now.ordinal(), now.timestamp().div_euclid(3600))
        });
        let stale = reading.is_some_and(|r| {
            self.now
                .is_some_and(|t| t.saturating_duration_since(r.fetched) >= REFRESH)
                || (same && !self.error.is_empty())
        });
        json!({
            "atmosphere":sky::resolve(opts,current,day,hour),
            "current":current,
            "updatedAt":reading.map(|r|r.updated_at),
            "stale":stale,
            "place":place.map(|p| &p.name),
            "locating":same && self.locator.busy(),
            "busy":same && (self.preview || self.forecast.busy() || self.locator.busy()),
            "error":if same {self.error.as_str()}else{""},
            "results":self.results,
            "searching":self.lookup.busy(),
            "searchError":self.search_error,
            "query":self.query,
        })
    }
}
