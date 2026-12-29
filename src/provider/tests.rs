use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    thread,
};
fn mock(status: u16, body: Value) -> (Service, thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", listener.local_addr().unwrap());
    let thread = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(&mut s);
        let mut data = String::new();
        let mut len = 0;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = value.trim().parse().unwrap()
            }
            data.push_str(&line);
        }
        let mut bytes = vec![0; len];
        reader.read_exact(&mut bytes).unwrap();
        data.push('\n');
        data.push_str(&String::from_utf8_lossy(&bytes));
        let body = body.to_string();
        write!(s,"HTTP/1.1 {status} test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",body.len()).unwrap();
        data
    });
    (
        Service {
            endpoint: Endpoint {
                provider: Kind::Compatible,
                base,
                model: "mock".into(),
                auth: Auth::None,
                native_alpha: true,
            },
            secret: None,
        },
        thread,
    )
}
#[test]
fn qwen_and_openai_chat_protocol() {
    for kind in [Kind::Openai, Kind::Qwen, Kind::Compatible] {
        let (mut svc, http) = mock(
            200,
            json!({"choices":[{"message":{"content":"hello"}}],"usage":{"total_tokens":12}}),
        );
        svc.endpoint.provider = kind;
        let out = svc.chat(vec![json!({"role":"user","content":"hello"})]).unwrap();
        assert_eq!(out.text, "hello");
        assert_eq!(out.tokens, 12);
        let wire = http.join().unwrap();
        assert!(wire.starts_with("POST /v1/chat/completions "));
        assert_eq!(wire.contains("\"enable_thinking\":false"), kind == Kind::Qwen);
        assert!(!wire.to_lowercase().contains("authorization:"));
    }
}
#[test]
fn generation_and_reference_edit_have_distinct_routes() {
    for reference in [None, Some(&b"image"[..])] {
        let (mut svc, http) = mock(200, json!({"data":[{"b64_json":"YWJj"}]}));
        svc.endpoint.provider = Kind::Openai;
        assert_eq!(svc.draw("desktop", reference, false).unwrap(), b"abc");
        let req = http.join().unwrap();
        if reference.is_some() {
            assert!(req.starts_with("POST /v1/images/edits "));
            assert!(req.contains("filename=\"identity.png\""));
        } else {
            assert!(req.starts_with("POST /v1/images/generations "));
        }
        assert!(req.contains("transparent") && req.contains("output_format"));
    }
}
#[test]
fn dashscope_uses_json_reference_and_parses_data_uri() {
    let (mut svc, http) = mock(
        200,
        json!({"output":{"choices":[{"message":{"content":[{"image":"data:image/png;base64,YWJj"}]}}]}}),
    );
    svc.endpoint.provider = Kind::Qwen;
    assert_eq!(svc.draw("透明", Some(b"abc"), true).unwrap(), b"abc");
    let req = http.join().unwrap();
    assert!(req.starts_with("POST /v1/services/aigc/multimodal-generation/generation "));
    assert!(req.contains("data:image/png;base64,YWJj"));
    assert!(req.contains("\"prompt_extend\":false"));
    assert!(!req.contains("\"background\""));
}
#[test]
fn failures_dont_echo_credentials() {
    let (svc, http) = mock(401, json!({"error":{"message":"redacted_sample"}}));
    let err = svc.chat(vec![]).err().unwrap().to_string();
    assert!(err.contains("401"));
    assert!(!err.contains("redacted_sample"));
    http.join().unwrap();
}

/// Exercises real Windows Credential Manager with a throw-away target.
/// This never reads or replaces a configured service's existing entry.
#[cfg(windows)]
#[test]
#[ignore = "writes and removes a temporary Windows test credential"]
fn windows_credentials_round_trip() -> anyhow::Result<()> {
    let example = uuid::Uuid::new_v4().to_string();
    let endpoint = Endpoint {
        provider: Kind::Compatible,
        base: format!("http://127.0.0.1:11434/qa/{example}"),
        model: "local-model".into(),
        auth: Auth::Saved,
        native_alpha: false,
    };
    let sample = uuid::Uuid::new_v4().simple().to_string();
    let mut prefs = crate::store::Settings::default();
    let mut msg =
        json!({"chat":endpoint,"chatKey":sample,"image":Endpoint{auth:Auth::Chat,..endpoint.clone()}});
    let mut read = || -> Result<()> {
        prefs.configure(&mut msg, true)?;
        let serial = serde_json::to_string(&prefs)?;
        ensure!(!serial.contains(&sample), "credential serialized as settings");
        let saved: crate::store::Settings = serde_json::from_str(&serial)?;
        for purpose in [Purpose::Chat, Purpose::Image] {
            let service = saved.service(purpose)?;
            ensure!(
                service.secret.as_ref().is_some_and(|v| v.as_str() == sample),
                "stored secret round-trip failed"
            );
        }
        Ok(())
    };
    let result = read();
    endpoint.store_key(Purpose::Chat, "")?;
    ensure!(
        endpoint.connect(Purpose::Chat, &endpoint, "").is_err(),
        "temporary credential still present"
    );
    result
}
