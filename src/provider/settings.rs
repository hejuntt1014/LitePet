use anyhow::{Result, bail, ensure};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Openai,
    Qwen,
    Compatible,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Auth {
    #[default]
    Auto,
    Saved,
    Environment,
    None,
    Chat,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose {
    Chat,
    Image,
}
impl Purpose {
    fn id(self) -> &'static str {
        match self {
            Self::Chat => "chat",
            Self::Image => "image",
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Endpoint {
    pub provider: Kind,
    pub base: String,
    pub model: String,
    pub auth: Auth,
    pub native_alpha: bool,
}
impl Default for Endpoint {
    fn default() -> Self {
        Self {
            provider: Kind::Openai,
            base: "https://api.openai.com/v1".into(),
            model: "gpt-5.4-mini".into(),
            auth: Auth::Auto,
            native_alpha: true,
        }
    }
}

pub fn local(url: &Url) -> bool {
    matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

impl Endpoint {
    pub fn default_image() -> Self {
        Self {
            model: "gpt-image-2.6-flare".into(),
            ..Default::default()
        }
    }
    pub fn normalized(&self, purpose: Purpose) -> Result<Self> {
        let mut next = self.clone();
        next.model = next.model.trim().into();
        ensure!(
            !next.model.is_empty() && next.model.len() <= 160 && !next.model.chars().any(char::is_whitespace),
            "请填写正确的模型 ID"
        );
        let base = next.base.trim().trim_end_matches('/');
        ensure!(base.len() <= 320, "接口地址过长");
        let url = Url::parse(base).map_err(|_| anyhow::anyhow!("请输入完整的服务地址"))?;
        ensure!(
            url.has_host()
                && (url.scheme() == "https" || (url.scheme() == "http" && local(&url)))
                && url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "服务地址须使用 HTTPS，本机服务可用 HTTP。请勿在地址中填写密钥。"
        );
        match self.provider {
            Kind::Openai => ensure!(base == "https://api.openai.com/v1", "自定义地址请选择兼容接口"),
            Kind::Qwen => {
                let host = url.host_str().unwrap_or_default();
                ensure!(
                    matches!(
                        host,
                        "dashscope.aliyuncs.com"
                            | "dashscope-intl.aliyuncs.com"
                            | "dashscope-us.aliyuncs.com"
                    ) || host.ends_with(".maas.aliyuncs.com"),
                    "请选择百炼服务地址，其他地址请用兼容接口"
                );
                let path = if purpose == Purpose::Chat {
                    "/compatible-mode/v1"
                } else {
                    "/api/v1"
                };
                ensure!(
                    url.port().is_none() && url.path().trim_end_matches('/') == path,
                    "请使用当前服务对应的百炼地址"
                );
            }
            Kind::Compatible => {
                ensure!(
                    !base.ends_with("/chat/completions")
                        && !base.ends_with("/images/generations")
                        && !base.ends_with("/images/edits"),
                    "请只填写基础地址，如 http://localhost:11434/v1"
                );
                ensure!(self.auth != Auth::Environment, "兼容接口需单独设置密钥");
            }
        }
        ensure!(
            self.auth != Auth::Chat || purpose == Purpose::Image,
            "对话服务不能复用自身密钥"
        );
        next.base = url.as_str().trim_end_matches('/').to_string();
        Ok(next)
    }
    pub fn shares_origin(&self, other: &Self) -> bool {
        self.provider == other.provider
            && matches!((Url::parse(&self.base), Url::parse(&other.base)),
                (Ok(left), Ok(right)) if left.origin() == right.origin())
    }
    pub fn models_url(&self) -> String {
        let base = if self.provider == Kind::Qwen {
            self.base
                .trim_end_matches("/api/v1")
                .trim_end_matches("/compatible-mode/v1")
                .to_owned()
                + "/compatible-mode/v1"
        } else {
            self.base.clone()
        };
        format!("{base}/models")
    }
    fn environment(&self) -> Option<(&'static str, Zeroizing<String>)> {
        let names: &[&str] = match self.provider {
            Kind::Openai => &["OPENAI_API_KEY", "OPENIAI_API", "OPENAI_API"],
            Kind::Qwen => &["DASHSCOPE_API_KEY", "QWEN_API_KEY"],
            Kind::Compatible => &[],
        };
        for &name in names {
            if let Ok(v) = std::env::var(name) {
                let v = Zeroizing::new(v);
                if !v.trim().is_empty() {
                    return Some((name, Zeroizing::new(v.trim().to_string())));
                }
            }
        }
        None
    }

    #[cfg(windows)]
    fn entry(&self, purpose: Purpose) -> Result<keyring::Entry> {
        keyring::Entry::new("LitePet", &format!("{}.{}", purpose.id(), self.base))
            .map_err(|_| anyhow::anyhow!("无法访问 Windows 凭据管理器"))
    }
    #[cfg(windows)]
    fn stored(&self, purpose: Purpose) -> Result<Option<Zeroizing<String>>> {
        match self.entry(purpose)?.get_password() {
            Ok(s) => Ok(Some(Zeroizing::new(s))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(_) => bail!("无法读取 Windows 凭据"),
        }
    }
    #[cfg(not(windows))]
    fn stored(&self, _: Purpose) -> Result<Option<Zeroizing<String>>> {
        Ok(None)
    }

    #[cfg(windows)]
    pub fn store_key(&self, purpose: Purpose, value: &str) -> Result<()> {
        let entry = self.entry(purpose)?;
        if value.is_empty() {
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(_) => bail!("未能清除凭据"),
            }
        } else {
            ensure!(
                value.len() <= 1200 && value.bytes().all(|b| b.is_ascii_graphic()),
                "密钥格式有误"
            );
            entry
                .set_password(value)
                .map_err(|_| anyhow::anyhow!("无法保存到 Windows 凭据管理器"))
        }
    }
    #[cfg(not(windows))]
    pub fn store_key(&self, _: Purpose, _: &str) -> Result<()> {
        bail!("当前平台没有本机凭据支持")
    }

    pub fn check_saved(&self, current: &Self, purpose: Purpose) -> Result<()> {
        // Preserve a cleared service without requiring a replacement just to edit
        // the other card. A new destination must have its own credential.
        if self.auth != Auth::Saved
            || (current.auth == Auth::Saved && current.provider == self.provider && current.base == self.base)
        {
            return Ok(());
        }
        let label = if purpose == Purpose::Chat {
            "对话"
        } else {
            "生图"
        };
        ensure!(
            self.stored(purpose)?.is_some(),
            "{label}服务还没有保存密钥，请填写密钥或改选其他凭据来源"
        );
        Ok(())
    }

    pub fn source(&self, purpose: Purpose) -> String {
        match self.auth {
            Auth::None => return "免密".into(),
            Auth::Chat => return "同对话服务".into(),
            Auth::Auto | Auth::Saved if self.stored(purpose).ok().flatten().is_some() => {
                return "已保存到本机".into();
            }
            _ => {}
        }
        if matches!(self.auth, Auth::Auto | Auth::Environment)
            && let Some((name, _)) = self.environment()
        {
            return format!("环境变量 {name}");
        }
        "未设置密钥".into()
    }
    pub fn connect(&self, purpose: Purpose, chat: &Endpoint, override_key: &str) -> Result<super::Service> {
        let target = self.normalized(purpose)?;
        if self.auth == Auth::Chat {
            let other = chat.normalized(Purpose::Chat)?;
            ensure!(target.shares_origin(&other), "仅同一服务商和域名可以复用对话密钥");
            let mut chat = other.connect(Purpose::Chat, &other, override_key)?;
            chat.endpoint = target;
            return Ok(chat);
        }
        let mut secret = None;
        if !override_key.trim().is_empty() {
            ensure!(
                matches!(target.auth, Auth::Auto | Auth::Saved),
                "当前凭据来源不接受手动密钥，请重新选择"
            );
            secret = Some(Zeroizing::new(override_key.trim().to_owned()));
        } else {
            if matches!(self.auth, Auth::Saved | Auth::Auto) {
                secret = target.stored(purpose)?;
            }
            if secret.is_none() && matches!(self.auth, Auth::Auto | Auth::Environment) {
                secret = target.environment().map(|(_, s)| s);
            }
        }
        if self.auth != Auth::None && secret.is_none() {
            bail!("请先在「设置 → 模型服务」配置密钥")
        }
        ensure!(
            secret
                .as_ref()
                .is_none_or(|s| s.len() <= 1200 && s.bytes().all(|b| b.is_ascii_graphic())),
            "密钥格式有误"
        );
        Ok(super::Service {
            endpoint: target,
            secret,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn editing_a_second_service_does_not_require_replacing_a_cleared_key() -> Result<()> {
        let mut prefs = crate::store::Settings::default();
        prefs.chat.auth = Auth::Saved;
        let image = Endpoint {
            provider: Kind::Compatible,
            base: "http://127.0.0.1:11434/v1".into(),
            auth: Auth::None,
            ..Endpoint::default_image()
        };
        let mut msg = serde_json::json!({"chat":prefs.chat, "image":image, "ai":false});
        prefs.configure(&mut msg, false)?;
        assert!(prefs.chat.auth == Auth::Saved && prefs.image == image && !prefs.ai);

        msg["imageKey"] = "unused-sample".into();
        assert!(prefs.configure(&mut msg, false).is_err());
        assert!(msg["imageKey"].is_null());
        assert!(prefs.image.auth == Auth::None);
        Ok(())
    }

    #[test]
    fn credential_sources_are_bound_to_hosts() {
        for base in [
            "https://api.openai.com.evil.invalid/v1",
            "http://example.org/v1",
            "https://k@api.openai.com/v1",
            "https://api.openai.com/v1?token=insecure",
        ] {
            let x = Endpoint {
                base: base.into(),
                ..Default::default()
            };
            assert!(x.normalized(Purpose::Chat).is_err());
        }
        let a = Endpoint {
            provider: Kind::Compatible,
            base: "http://127.0.0.1:11434/v1/".into(),
            auth: Auth::None,
            ..Default::default()
        };
        assert_eq!(
            a.normalized(Purpose::Chat).unwrap().base,
            "http://127.0.0.1:11434/v1"
        );
        let image = Endpoint {
            auth: Auth::Chat,
            ..a.clone()
        };
        assert!(image.connect(Purpose::Image, &Endpoint::default(), "").is_err());
        assert!(image.connect(Purpose::Image, &a, "").is_ok());
        let secure = Endpoint {
            base: "https://127.0.0.1:11434/v1".into(),
            ..a.clone()
        };
        assert!(!a.shares_origin(&secure));
        assert!(a.connect(Purpose::Chat, &a, "unused-sample").is_err());
        assert!(image.connect(Purpose::Image, &secure, "unused-sample").is_err());
    }
}
