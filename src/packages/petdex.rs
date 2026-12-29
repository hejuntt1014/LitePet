//! Read-only Petdex client. Only the host can hold a download URL. A UI
//! selection is resolved against the returned entries by slug.
use super::{Imported, clean, sheets};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use litepet_core::art;
use reqwest::{Url, blocking::Client, redirect::Policy};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    io::Read,
    sync::{Arc, Mutex},
    time::Duration,
};

const MANIFEST: &str = "https://petdex.dev/api/manifest";
const CATALOG_MAX: usize = 8 * 1024 * 1024;

#[derive(Clone, Serialize)]
pub struct Entry {
    pub slug: String,
    pub name: String,
    pub author: String,
    pub curated: bool,
    #[serde(skip)]
    url: Url,
    #[serde(skip)]
    source: Arc<Source>,
}

struct Source {
    client: Client,
    // Reuse only the most recent preview for adoption. A large catalog can
    // otherwise cause unbounded memory growth or two downloads per pet.
    preview: Mutex<Option<(Url, Vec<u8>)>>,
}

fn trusted(url: &Url) -> bool {
    url.scheme() == "https"
        && matches!(url.host_str(), Some("assets.petdex.dev" | "petdex.dev"))
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}

fn asset(url: &Url) -> bool {
    trusted(url)
        && (url.path().ends_with(".webp") || url.path().ends_with(".png"))
        && ["/pets/", "/curated/", "/community/"]
            .iter()
            .any(|prefix| url.path().starts_with(prefix))
}

fn client() -> Result<Client> {
    let redirects = Policy::custom(|attempt| {
        let url = attempt.url();
        if attempt.previous().len() <= 3
            && trusted(url)
            && ((url.path().starts_with("/manifests/") && url.path().ends_with(".json")) || asset(url))
        {
            attempt.follow()
        } else {
            attempt.stop()
        }
    });
    Client::builder()
        .https_only(true)
        .redirect(redirects)
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(25))
        .user_agent(concat!("LitePet/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("无法创建 Petdex 连接")
}

fn receive(response: impl Read, limit: usize) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    response
        .take(limit as u64 + 1)
        .read_to_end(&mut body)
        .context("读取 Petdex 数据失败")?;
    ensure!(body.len() <= limit, "Petdex 返回的数据过大");
    Ok(body)
}

fn get(client: &Client, url: &Url, limit: usize) -> Result<Vec<u8>> {
    ensure!(trusted(url), "Petdex 地址无效");
    let response = client
        .get(url.clone())
        .send()
        .context("无法连接 Petdex，请检查网络")?;
    ensure!(
        response.status().is_success(),
        "Petdex 暂不可用（{}）",
        response.status().as_u16()
    );
    ensure!(
        response.content_length().is_none_or(|n| n <= limit as u64),
        "Petdex 返回的数据过大"
    );
    receive(response, limit)
}

#[derive(Deserialize)]
struct Directory {
    pets: Vec<Record>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    slug: Option<String>,
    display_name: Option<String>,
    submitted_by: Option<String>,
    spritesheet_url: Option<String>,
}

fn parse(body: &[u8], client: Client) -> Result<Vec<Entry>> {
    let directory: Directory = serde_json::from_slice(body).context("Petdex 目录格式不正确")?;
    let source = Arc::new(Source {
        client,
        preview: Mutex::new(None),
    });
    let mut seen = BTreeSet::new();
    let mut entries: Vec<_> = directory
        .pets
        .into_iter()
        .filter_map(|row| {
            let slug = row.slug?;
            let url = Url::parse(&row.spritesheet_url?).ok()?;
            if slug.is_empty()
                || slug.len() > 128
                || !slug
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
                || url.as_str().len() > 1024
                || !asset(&url)
                || !seen.insert(slug.to_ascii_lowercase())
            {
                return None;
            }
            let name = clean(row.display_name.as_deref().unwrap_or_default(), 48);
            Some(Entry {
                name: if name.is_empty() { clean(&slug, 48) } else { name },
                author: clean(row.submitted_by.as_deref().unwrap_or_default(), 64),
                curated: url.path().contains("/curated/"),
                slug,
                url,
                source: Arc::clone(&source),
            })
        })
        .collect();
    ensure!(!entries.is_empty(), "Petdex 暂无可用的宠物");
    entries.sort_by_key(|e| !e.curated);
    Ok(entries)
}

/// Call on a worker only after an explicit user request. This downloads
/// names and metadata, never prefetching thousands of sheets.
pub fn catalog() -> Result<Vec<Entry>> {
    let client = client()?;
    let bytes = get(&client, &Url::parse(MANIFEST)?, CATALOG_MAX)?;
    parse(&bytes, client)
}

impl Entry {
    fn load(&self, preview: bool) -> Result<Imported> {
        let cached = {
            let mut last = self.source.preview.lock().unwrap_or_else(|e| e.into_inner());
            last.take_if(|(url, _)| url == &self.url)
        };
        let data = match cached {
            Some((_, data)) => data,
            None => get(&self.source.client, &self.url, art::MAX_FILE)?,
        };
        let pet = Imported::from_book(sheets::load(&data, true)?, &self.name);
        if preview {
            *self.source.preview.lock().unwrap_or_else(|e| e.into_inner()) = Some((self.url.clone(), data));
        }
        Ok(pet)
    }

    pub fn adopt(&self) -> Result<Imported> {
        self.load(false)
    }

    pub fn thumbnail(&self) -> Result<String> {
        let first = self.load(true)?.book.first();
        let png = art::png(&art::resize(&first, 96, 104))?;
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(png)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pinned_catalog_ignores_malformed_rows_and_never_exposes_urls() -> Result<()> {
        let good = "https://assets.petdex.dev/pets/fox-01122/sprite.webp";
        let cat = json!({"pets":[
            {"slug":"fox","displayName":"狐狸","submittedBy":"雪","spritesheetUrl":good},
            {"slug":"fox","displayName":"重复","spritesheetUrl":good},
            {"slug":"kitten","spritesheetUrl":"https://assets.petdex.dev/curated/kitten/sprite.png"},
            {"slug":"community","spritesheetUrl":"https://assets.petdex.dev/community/duck/spritesheet.webp"},
            {"slug":"insecure","spritesheetUrl":"http://assets.petdex.dev/pets/x.png"},
            {"slug":"suffix","spritesheetUrl":"https://assets.petdex.dev.invalid/pets/x.webp"},
            {"slug":"credentials","spritesheetUrl":"https://name@assets.petdex.dev/pets/x.png"},
            {"slug":"other_port","spritesheetUrl":"https://assets.petdex.dev:8443/pets/x.png"},
            {"slug":"path","spritesheetUrl":"https://assets.petdex.dev/profile.png"},
            {"slug":"../hidden","spritesheetUrl":good},
            {"slug":"missing"}
        ]});
        let rows = parse(&serde_json::to_vec(&cat)?, client()?)?;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[2].slug, "community");
        assert!(rows[0].curated);
        assert_eq!(rows[0].name, "kitten");
        assert_eq!(
            serde_json::to_value(&rows[1])?,
            json!({
                "name":"狐狸","slug":"fox","author":"雪","curated":false
            })
        );
        Ok(())
    }

    #[test]
    fn download_is_bounded_even_without_a_content_length() {
        assert!(receive(&b"12345"[..], 4).is_err());
        assert_eq!(receive(&b"1234"[..], 4).unwrap(), b"1234");
    }

    #[test]
    fn preview_and_adoption_reuse_one_sheet_without_remote_access() -> Result<()> {
        let cat = json!({"pets":[{
            "slug":"pup","displayName":"小犬","spritesheetUrl":"https://assets.petdex.dev/pets/pup/sprite.png"
        }]});
        let client = Client::builder()
            .no_proxy()
            .resolve_to_addrs("assets.petdex.dev", &[])
            .build()?;
        let rows = parse(&serde_json::to_vec(&cat)?, client)?;
        let entry = &rows[0];
        let data = include_bytes!("../../assets/xiaoke/spritesheet.webp").to_vec();
        *entry.source.preview.lock().unwrap() = Some((entry.url.clone(), data));
        let thumb = entry.thumbnail()?;
        let png = STANDARD.decode(thumb.strip_prefix("data:image/png;base64,").unwrap())?;
        assert_eq!(art::decode(&png)?.dimensions(), (96, 104));
        let pet = entry.clone().adopt()?;
        assert_eq!(pet.persona.name, "小犬");
        assert!(entry.source.preview.lock().unwrap().is_none());
        Ok(())
    }
}
