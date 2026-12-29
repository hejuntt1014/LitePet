mod settings;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use litepet_core::art::MAX_FILE;
use reqwest::{
    Url,
    blocking::{Client, RequestBuilder, Response, multipart},
    redirect::Policy,
};
use serde_json::{Value, json};
use settings::local;
pub use settings::{Auth, Endpoint, Kind, Purpose};
use std::{io::Read, time::Duration};
use zeroize::Zeroizing;

pub struct Service {
    pub endpoint: Endpoint,
    secret: Option<Zeroizing<String>>,
}
pub struct Answer {
    pub text: String,
    pub tokens: u64,
}

fn client(timeout: u64) -> Result<Client> {
    let mut b = Client::builder()
        .timeout(Duration::from_secs(timeout))
        .connect_timeout(Duration::from_secs(15))
        .redirect(Policy::none());
    if cfg!(test) {
        b = b.no_proxy()
    }
    b.build().context("无法启动网络连接")
}

fn checked(request: RequestBuilder, max: usize) -> Result<Vec<u8>> {
    let response = request.send().map_err(|e| {
        if e.is_timeout() {
            anyhow::anyhow!("请求超时，请检查网络。服务商可能已收到请求。")
        } else {
            anyhow::anyhow!("无法连接模型服务，请检查服务地址、网络和代理。")
        }
    })?;
    check_status(&response)?;
    let mut data = Vec::new();
    response
        .take(max as u64 + 1)
        .read_to_end(&mut data)
        .context("读取响应失败")?;
    ensure!(data.len() <= max, "模型返回内容过大");
    Ok(data)
}

fn check_status(response: &Response) -> Result<()> {
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let hint = match status.as_u16() {
        400 | 422 => "参数不受支持，请核对模型 ID、参考图、尺寸和透明选项",
        401 | 403 => "密钥无效或无模型权限，请检查地域和凭据",
        402 => "服务商余额不足",
        404 => "未找到接口或模型，请核对基础地址与模型 ID",
        408 | 504 => "服务响应超时",
        429 => "已达速率或账户额度上限，请稍后再试",
        300..=399 => "为保护凭据，未跟随重定向。请使用最终服务地址",
        _ => "服务暂不可用，请稍后再试",
    };
    // Do not surface provider error bodies. Some echo part of the bearer token.
    bail!("HTTP {} · {hint}", status.as_u16())
}

fn json_response(req: RequestBuilder, max: usize) -> Result<Value> {
    let v: Value = serde_json::from_slice(&checked(req, max)?).context("服务未返回合法 JSON")?;
    ensure!(
        v["error"].is_null() && v["code"].is_null(),
        "模型服务返回错误，请检查模型权限和参数。"
    );
    Ok(v)
}

impl Service {
    fn authorize(&self, req: RequestBuilder) -> RequestBuilder {
        if let Some(k) = &self.secret {
            req.bearer_auth(k.as_str())
        } else {
            req
        }
    }
    pub fn test(&self, purpose: Purpose) -> Result<String> {
        if purpose == Purpose::Chat {
            self.chat(vec![
                json!({"role":"user","content":"Reply only with JSON: {\"say\":\"OK\"}."}),
            ])?;
            return Ok("对话连接成功，已收到模型回复。".into());
        }
        let c = client(25)?;
        let val = json_response(self.authorize(c.get(self.endpoint.models_url())), 4 * 1024 * 1024)?;
        let models = val["data"]
            .as_array()
            .context("此服务没有提供标准模型列表，请用创建宠物验证生图。")?;
        if models.iter().any(|m| m["id"] == self.endpoint.model) {
            Ok("已连接，列表中包含此模型。未生成图片。".into())
        } else {
            Ok("服务可连接，列表中未找到此模型。请核对模型 ID，未生成图片。".into())
        }
    }
    pub fn chat(&self, messages: Vec<Value>) -> Result<Answer> {
        self.ask(messages, false)
    }
    pub fn game(&self, messages: Vec<Value>) -> Result<Answer> {
        self.ask(messages, true)
    }
    fn ask(&self, messages: Vec<Value>, long: bool) -> Result<Answer> {
        let c = client(if long { 300 } else { 90 })?;
        let mut body = json!({"model":self.endpoint.model,"messages":messages,"stream":false});
        match self.endpoint.provider {
            Kind::Qwen => {
                body["enable_thinking"] = false.into();
                body["max_tokens"] = (if long { 16000 } else { 1400 }).into();
            }
            Kind::Openai => {
                body["max_completion_tokens"] = (if long { 16000 } else { 2400 }).into();
                if self.endpoint.model.starts_with("gpt-5.") {
                    body["reasoning_effort"] = "low".into()
                }
            }
            Kind::Compatible => {}
        }
        let req = c
            .post(format!("{}/chat/completions", self.endpoint.base))
            .json(&body);
        let val = json_response(self.authorize(req), 2 * 1024 * 1024)?;
        let text = val["choices"][0]["message"]["content"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .context("没有收到对话内容，确认模型支持 Chat Completions。")?;
        Ok(Answer {
            text: text.to_owned(),
            tokens: val["usage"]["total_tokens"].as_u64().unwrap_or_default(),
        })
    }

    /// All work is synchronous on a worker. Only a user action initiates a paid drawing.
    pub fn draw(&self, prompt: &str, reference: Option<&[u8]>, wide: bool) -> Result<Vec<u8>> {
        let c = client(320)?;
        let e = &self.endpoint;
        let req = if e.provider == Kind::Qwen {
            let mut content = Vec::new();
            if let Some(png) = reference {
                content.push(json!({"image":format!("data:image/png;base64,{}",STANDARD.encode(png))}));
            }
            content.push(json!({"text":prompt}));
            c.post(format!(
                "{}/services/aigc/multimodal-generation/generation",
                e.base
            ))
            .json(&json!({
                "model":e.model,"input":{"messages":[{"role":"user","content":content}]},
                "parameters":{"n":1,"size":if wide{"2048*640"}else{"1024*1024"},
                    "response_format":"b64_json","prompt_extend":false,"watermark":false}
            }))
        } else {
            let size = if !wide {
                "1024x1024"
            } else if e.provider == Kind::Compatible {
                "1536x1024"
            } else {
                "1920x640"
            };
            let alpha = e.native_alpha;
            if let Some(png) = reference {
                let part = multipart::Part::bytes(png.to_owned())
                    .file_name("identity.png")
                    .mime_str("image/png")?;
                let mut form = multipart::Form::new()
                    .text("model", e.model.clone())
                    .text("prompt", prompt.to_owned())
                    .text("size", size)
                    .text("n", "1")
                    .part("image", part);
                if alpha {
                    form = form
                        .text("background", "transparent")
                        .text("output_format", "png")
                }
                c.post(format!("{}/images/edits", e.base)).multipart(form)
            } else {
                let mut body = json!({"model":e.model,"prompt":prompt,"n":1,"size":size});
                if alpha {
                    body["background"] = "transparent".into();
                    body["output_format"] = "png".into();
                }
                c.post(format!("{}/images/generations", e.base)).json(&body)
            }
        };
        let value = json_response(self.authorize(req), 32 * 1024 * 1024)?;
        let data = &value["data"][0];
        let item = data["b64_json"]
            .as_str()
            .or_else(|| data["url"].as_str())
            .or_else(|| {
                value["output"]["choices"][0]["message"]["content"]
                    .as_array()?
                    .iter()
                    .find_map(|o| o["image"].as_str())
            })
            .context("未返回图片，请检查生图模型和参数。")?;
        let bytes = if item.starts_with("https://") || item.starts_with("http://") {
            // Never forward a provider credential to the file host.
            let url = Url::parse(item).context("返回的图片地址无效")?;
            let root = Url::parse(&e.base)?;
            let same = url.origin() == root.origin();
            ensure!(
                (same || (url.scheme() == "https" && !local(&url) && url.domain().is_some()))
                    && url.username().is_empty()
                    && url.password().is_none(),
                "服务返回了不受支持的图片地址"
            );
            checked(c.get(url), MAX_FILE)?
        } else {
            let b64 = if item.starts_with("data:image/") {
                item.split_once(',').context("图片编码无效")?.1
            } else {
                item
            };
            STANDARD.decode(b64).context("模型返回的图片编码无效")?
        };
        ensure!(
            !bytes.is_empty() && bytes.len() <= MAX_FILE,
            "图片为空或超过 20 MB"
        );
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests;
