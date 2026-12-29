//! Fixed HTTPS endpoints. IP lookup is separate from place search and forecast.
//! https://open-meteo.com/en/docs and https://ipwhois.io/documentation
use super::{Place, sky};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Url, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};

#[derive(Default)]
pub(super) struct Endpoints {
    #[cfg(test)]
    pub local: Option<String>,
}

impl Endpoints {
    fn endpoint(&self, host: &str, route: &str) -> Result<Url> {
        #[cfg(test)]
        if let Some(base) = &self.local {
            return Ok(Url::parse(&format!("{base}/{route}"))?);
        }
        Ok(Url::parse(&format!("https://{host}.open-meteo.com/v1/{route}"))?)
    }

    pub(super) fn locate(&self) -> Result<Url> {
        #[cfg(test)]
        if let Some(base) = &self.local {
            return Ok(Url::parse(&format!("{base}/locate"))?);
        }
        // Let the server infer the public address. Neither request nor retain the IP field.
        Ok(Url::parse(
            "https://ipwho.is/?fields=success,city,region,country,latitude,longitude&lang=zh-CN",
        )?)
    }

    pub(super) fn search(&self, query: &str) -> Result<Url> {
        let mut url = self.endpoint("geocoding-api", "search")?;
        // Some deployed endpoints treat an inline country code as part
        // of the name. Use the dedicated filter when the user supplies one.
        let mut args = url.query_pairs_mut();
        let name = match query.rsplit_once(',').map(|(a, b)| (a.trim(), b.trim())) {
            Some((name, country))
                if !name.is_empty()
                    && country.len() == 2
                    && country.bytes().all(|ch| ch.is_ascii_alphabetic()) =>
            {
                args.append_pair("countryCode", &country.to_ascii_uppercase());
                name
            }
            _ => query,
        };
        args.append_pair("name", name)
            .append_pair("language", "zh")
            .append_pair("count", "10")
            .append_pair("format", "json");
        drop(args);
        Ok(url)
    }

    pub(super) fn forecast(&self, place: &Place) -> Result<Url> {
        let mut url = self.endpoint("api", "forecast")?;
        url.query_pairs_mut()
            .append_pair("latitude", &format!("{:.5}", place.lat))
            .append_pair("longitude", &format!("{:.5}", place.lon))
            .append_pair(
                "current",
                "temperature_2m,weather_code,cloud_cover,wind_speed_10m",
            )
            .append_pair("daily", "temperature_2m_min,temperature_2m_max")
            .append_pair("timezone", "auto")
            .append_pair("forecast_days", "1")
            .append_pair("temperature_unit", "celsius")
            .append_pair("wind_speed_unit", "kmh");
        Ok(url)
    }
}

struct Active<T> {
    allowed: Arc<AtomicBool>,
    rx: Receiver<Result<T>>,
}

/// Each operation has one active worker and at most one replacement. A revoked
/// request cannot populate a new city's cache, even after switching back.
pub(super) struct Slot<T> {
    queued: Option<Url>,
    active: Option<Active<T>>,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self {
            queued: None,
            active: None,
        }
    }
}

impl<T> Slot<T> {
    pub(super) fn busy(&self) -> bool {
        self.queued.is_some()
            || self
                .active
                .as_ref()
                .is_some_and(|job| job.allowed.load(Ordering::Acquire))
    }

    pub(super) fn cancel(&mut self) {
        self.queued = None;
        if let Some(job) = &self.active {
            job.allowed.store(false, Ordering::Release);
        }
    }

    pub(super) fn submit(&mut self, url: Url) {
        self.cancel();
        self.queued = Some(url);
    }
}

impl<T> Drop for Slot<T> {
    fn drop(&mut self) {
        self.cancel();
    }
}

impl<T: Send + 'static> Slot<T> {
    pub(super) fn poll(&mut self, decode: fn(&[u8]) -> Result<T>) -> Option<Result<T>> {
        if let Some(job) = &self.active {
            let reply = match job.rx.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!("天气服务查询中断，请重试")),
                Ok(result) => result,
            };
            let valid = job.allowed.load(Ordering::Acquire);
            self.active = None;
            if valid {
                return Some(reply);
            }
        }
        let url = self.queued.take()?;
        let (tx, rx) = mpsc::channel();
        let allowed = Arc::new(AtomicBool::new(true));
        let permit = Arc::clone(&allowed);
        let worker = thread::Builder::new()
            .name("litepet-weather".into())
            .spawn(move || {
                let reply = download(url, &permit).and_then(|bytes| decode(&bytes));
                let _ = tx.send(reply);
            });
        if worker.is_err() {
            return Some(Err(anyhow::anyhow!("无法启动天气查询，请稍后重试")));
        }
        self.active = Some(Active { allowed, rx });
        None
    }
}

fn download(url: Url, permit: &AtomicBool) -> Result<Vec<u8>> {
    let mut builder = Client::builder()
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(10));
    if cfg!(test) {
        builder = builder.no_proxy();
    }
    let client = builder
        .build()
        .map_err(|_| anyhow::anyhow!("无法建立天气服务连接"))?;
    ensure!(permit.load(Ordering::Acquire), "查询已取消");
    // Never forward an HTTP error body or URL containing the user's search or coordinates.
    let response = client.get(url).send().map_err(|e| {
        if e.is_timeout() {
            anyhow::anyhow!("天气服务响应超时，请稍后重试")
        } else {
            anyhow::anyhow!("无法连接天气服务，请检查网络")
        }
    })?;
    match response.status().as_u16() {
        200 => {}
        400 => bail!("天气服务无法识别该地点，请检查城市名或坐标"),
        429 => bail!("天气查询过于频繁，请稍后重试"),
        status => bail!("天气服务暂不可用（HTTP {status}）"),
    }
    const MAX: u64 = 128 * 1024;
    let mut bytes = Vec::new();
    response
        .take(MAX + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| anyhow::anyhow!("天气数据读取失败，请重试"))?;
    ensure!(bytes.len() <= MAX as usize, "天气服务返回的数据过大");
    Ok(bytes)
}

#[derive(Deserialize)]
struct Locations {
    #[serde(default)]
    results: Vec<Location>,
    #[serde(default)]
    error: bool,
}

#[derive(Deserialize)]
struct Location {
    #[serde(alias = "city")]
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(alias = "region")]
    admin1: Option<String>,
    country: Option<String>,
}

impl Location {
    fn place(&self) -> Option<Place> {
        if self.name.trim().is_empty() {
            return None;
        }
        let mut parts = vec![self.name.trim()];
        for name in [self.admin1.as_deref(), self.country.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
        {
            if !name.is_empty() && !parts.contains(&name) {
                parts.push(name);
            }
        }
        let place = Place {
            name: parts.join(" · "),
            lat: self.latitude,
            lon: self.longitude,
        };
        place.validate().ok()?;
        Some(place)
    }
}

#[derive(Deserialize)]
struct IpLocation {
    success: bool,
    #[serde(flatten)]
    city: Location,
}

pub(super) fn parse_location(bytes: &[u8]) -> Result<Place> {
    let data = serde_json::from_slice::<IpLocation>(bytes).ok();
    data.filter(|d| d.success)
        .and_then(|d| d.city.place())
        .context("IP 定位失败，请手动选择城市")
}

pub(super) fn parse_places(bytes: &[u8]) -> Result<Vec<Place>> {
    let data: Locations =
        serde_json::from_slice(bytes).map_err(|_| anyhow::anyhow!("无法读取城市列表，请稍后重试"))?;
    ensure!(!data.error, "城市查询失败，请检查搜索内容");
    let mut places = Vec::new();
    for place in data.results.iter().filter_map(Location::place) {
        if !places.contains(&place) {
            places.push(place);
            if places.len() == 10 {
                break;
            }
        }
    }
    Ok(places)
}

#[derive(Deserialize)]
struct Forecast {
    current: Observation,
    daily: Daily,
    #[serde(default)]
    utc_offset_seconds: i32,
}

#[derive(Deserialize)]
struct Observation {
    temperature_2m: f64,
    weather_code: f64,
    wind_speed_10m: f64,
    cloud_cover: f64,
    time: String,
}

#[derive(Deserialize)]
struct Daily {
    temperature_2m_min: Vec<f64>,
    temperature_2m_max: Vec<f64>,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(super) struct Current {
    pub temperature: f64,
    pub min: f64,
    pub max: f64,
    pub label: &'static str,
    pub kind: &'static str,
    pub code: u8,
    pub wind_speed: f64,
    pub cloud_cover: f64,
    pub time: String,
    #[serde(skip)]
    pub observed_at: i64,
}

pub(super) fn parse_current(bytes: &[u8]) -> Result<Current> {
    const INVALID: &str = "天气数据不完整，请稍后重试";
    let raw: Forecast = serde_json::from_slice(bytes).map_err(|_| anyhow::anyhow!(INVALID))?;
    let current = raw.current;
    let min = *raw.daily.temperature_2m_min.first().context(INVALID)?;
    let max = *raw.daily.temperature_2m_max.first().context(INVALID)?;
    let temperature = current.temperature_2m;
    ensure!(
        current.weather_code.fract() == 0. && (0.0..=99.0).contains(&current.weather_code),
        INVALID
    );
    let code = current.weather_code as u8;
    let (label, kind, _) = sky::condition(code).context("无法识别天气类型，请稍后重试")?;
    let wind_speed = current.wind_speed_10m;
    let cloud_cover = current.cloud_cover;
    ensure!(
        min <= max
            && [min, max, temperature]
                .into_iter()
                .all(|t| (-150.0..=100.0).contains(&t))
            && (0.0..=600.0).contains(&wind_speed)
            && (0.0..=100.0).contains(&cloud_cover)
            && (-43200..=50400).contains(&raw.utc_offset_seconds),
        INVALID
    );
    let local = chrono::NaiveDateTime::parse_from_str(&current.time, "%Y-%m-%dT%H:%M")
        .map_err(|_| anyhow::anyhow!(INVALID))?;
    let observed_at = local.and_utc().timestamp() - i64::from(raw.utc_offset_seconds);
    Ok(Current {
        temperature,
        min,
        max,
        label,
        kind,
        code,
        wind_speed,
        cloud_cover,
        time: current.time,
        observed_at,
    })
}
