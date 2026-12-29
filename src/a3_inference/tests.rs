use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use litepet_core::art::Book;
use serde_json::json;
use std::{process::Command, time::Instant};

fn tensor(dtype: &str, shape: &[usize], value: u8) -> Value {
    let width = match dtype {
        "float32" => 4,
        "int64" => 8,
        _ => 1,
    };
    let mut bytes = vec![0; shape.iter().product::<usize>() * width];
    for x in bytes.chunks_exact_mut(width) {
        x[0] = value;
    }
    json!({"dtype":dtype,"shape":shape,"data":STANDARD.encode(bytes)})
}

fn example(name: &str, branches: usize, moves: usize) -> Value {
    let mut feeds = json!({});
    let mut input = |key: &str, ty: &str, dims: &[usize], value| feeds[key] = tensor(ty, dims, value);
    let grand = name.starts_with("grand-");
    let index = if grand { "uint8" } else { "int64" };
    let n = if name.ends_with("-play") { 1 } else { branches };
    match name {
        "grand-declare" | "rnad-declare" => {
            input("hand_feat", "float32", &[1, if grand { 80 } else { 76 }], 0)
        }
        "rl-v6" | "rl-v9" => input(
            "obs_action",
            "float32",
            &[moves, if name == "rl-v6" { 902 } else { 1425 }],
            0,
        ),
        "rl" => {
            input("obs_static", "float32", &[moves, 556], 0);
            input("hist_tokens", "float32", &[moves, 24, 88], 0);
            input("action_feat", "float32", &[moves, 111], 0);
        }
        _ => {
            input("actor_cards", "uint8", &[n, 16, 52], 0);
            input("actor_global", "float32", &[n, if grand { 104 } else { 96 }], 0);
            input("hist_meta", index, &[n, 3, 7], 1);
            input("hist_cards", "int64", &[n, 3], 1);
            if name.ends_with("-critic") {
                input("oracle_extra_cards", "uint8", &[n, 4, 52], 0);
                input("oracle_extra_global", "float32", &[n, 16], 0);
            } else {
                input("id_valid_mask", "uint8", &[n, 16], 1);
                input("seat_active_mask", "uint8", &[n, 3], 1);
                let batch = name.ends_with("-batch");
                let dims = |width| {
                    if batch {
                        vec![n, moves, width]
                    } else {
                        vec![moves, width]
                    }
                };
                input("action_cards", index, &dims(5), 52);
                input("action_meta", "float32", &dims(if grand { 34 } else { 28 }), 0);
                if batch {
                    input("action_valid", "uint8", &[n, moves], 1);
                }
            }
        }
    }
    json!({"model":name,"inputs":feeds})
}

fn await_reply(worker: &mut Worker, id: u64) -> Result<Value> {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        if let Some((actual, result)) = worker.poll() {
            assert_eq!(actual, id);
            return result;
        }
        assert!(Instant::now() < deadline, "worker timed out");
        thread::sleep(Duration::from_millis(1));
    }
}

fn floats(output: &Value) -> Vec<f32> {
    assert_eq!(output["dtype"], "float32");
    let bytes = STANDARD.decode(output["data"].as_str().unwrap()).unwrap();
    let values: Vec<_> = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect();
    let len = output["shape"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n.as_u64().unwrap() as usize)
        .product::<usize>();
    assert_eq!(values.len(), len);
    values
}

#[test]
fn rejects_foreign_models_wrong_dtypes_dimensions_and_sizes() {
    let mut value = example("rnad-play", 2, 3);
    assert!(tensors::Input::parse(value.clone()).is_ok());
    for invalid in ["../rl", "rl.onnx", "https://example.invalid/a", "onnxruntime.dll"] {
        value["model"] = json!(invalid);
        assert!(tensors::Input::parse(value.clone()).is_err());
    }
    for (key, field, bad) in [
        ("hist_meta", "dtype", json!("float32")),
        ("hist_cards", "data", json!("AAAA")),
        ("actor_cards", "shape", json!([1, 16, 51])),
        ("action_meta", "shape", json!([3, 34])),
        ("action_cards", "shape", json!([1537, 5])),
        ("hist_cards", "shape", json!([1, 97])),
    ] {
        let mut payload = example("rnad-play", 1, 3);
        payload["inputs"][key][field] = bad;
        assert!(tensors::Input::parse(payload).is_err(), "{key} {field}");
    }
    let mut value = example("grand-batch", 2, 5);
    value["inputs"]["extra"] = tensor("uint8", &[1], 1);
    assert!(tensors::Input::parse(value).is_err());
}

// Windows locks the loaded DLL for the lifetime of the process. Isolate the
// first-use race and let the parent reclaim every file when the child exits.
pub(crate) fn isolated(test: fn(&Path) -> Result<()>) -> Result<()> {
    const CHILD: &str = "LITEPET_A3_TEST_CACHE";
    if let Some(path) = std::env::var_os(CHILD) {
        return test(Path::new(&path));
    }
    let dir = tempfile::tempdir()?;
    let status = Command::new(std::env::current_exe()?)
        .arg("--include-ignored")
        .arg("--exact")
        .arg(thread::current().name().unwrap())
        .arg("--nocapture")
        .env(CHILD, dir.path())
        .status()?;
    assert!(status.success(), "inference child failed");
    assert!(dir.path().join("hd/onnxruntime-1.31.1-x64.dll").is_file());
    dir.close()?;
    Ok(())
}

#[test]
fn all_embedded_models_work_alongside_hd() -> Result<()> {
    isolated(|dir| {
        let mut worker = Worker::new(dir);
        worker.submit(100, json!({"model":"../unknown","inputs":{}}))?;
        assert!(worker.submit(99, Value::Null).is_err());
        assert!(await_reply(&mut worker, 100).is_err());
        let original = Book::load(include_bytes!("../../assets/xiaoke/spritesheet.webp"))?;
        let mut custom = Book::default();
        custom.insert("idle", "待机", original.first())?;
        let mut hd = crate::hd::Hd::start(dir, &custom);
        for (i, m) in catalog::MODELS.iter().enumerate() {
            let id = i as u64;
            let name = m.name;
            let payload = example(name, 4, 3);
            let start = Instant::now();
            worker.submit(id, payload)?;
            let result = await_reply(&mut worker, id).with_context(|| name)?;
            let (key, len) = match name {
                "rl" => ("play_q", 3),
                "rl-v6" | "rl-v9" => ("q_value", 3),
                _ if name.ends_with("-batch") => ("action_logits", 12),
                _ if name.ends_with("-critic") => ("oracle_value", 4),
                _ if name.ends_with("-declare") => ("delta_ev", 1),
                _ => ("action_probs", 3),
            };
            let values = floats(&result["outputs"][key]);
            assert_eq!(values.len(), len);
            assert!(values.iter().all(|v| v.is_finite()), "{name}: {values:?}");
            eprintln!("{name} cold {:?}, {key} {}", start.elapsed(), values[0]);
        }
        let deadline = Instant::now() + Duration::from_secs(90);
        while hd.progress() < 1. {
            hd.poll();
            assert!(hd.error().is_none(), "{:?}", hd.error());
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(hd.frame("idle", 0).unwrap().dimensions(), (384, 416));
        for name in ["grand-batch", "rnad-batch"] {
            worker.submit(105, example(name, 64, 65))?;
            let large = await_reply(&mut worker, 105)?;
            assert_eq!(large["outputs"]["action_logits"]["shape"], json!([64, 65]));
            let values = floats(&large["outputs"]["action_logits"]);
            assert!(values.iter().all(|v| v.is_finite()));
            worker.submit(106, example(name, 1, 65))?;
            let single = await_reply(&mut worker, 106)?;
            let one = floats(&single["outputs"]["action_logits"]);
            assert!(
                values
                    .chunks_exact(65)
                    .all(|row| row.iter().zip(&one).all(|(a, b)| (a - b).abs() < 0.002))
            );
        }
        Ok(())
    })
}

// Generate the reference tensors with the local onnxruntime-node host:
// node assets/games/a3/engine/test-models.mjs <a3-3d> --golden target/a3-quality/golden
#[test]
#[ignore = "requires the local A3 reference engine fixtures"]
fn matches_reference_cpu_tensors() -> Result<()> {
    isolated(|cache| {
        let mut sessions = Sessions::new();
        let stop = AtomicBool::new(false);
        let dir = cache.join("hd");
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/a3-quality/golden");
        let mut count = 0;
        for model in catalog::MODELS {
            let name = model.name;
            let bytes = std::fs::read(fixtures.join(format!("{name}.json")))?;
            let mut request: Value = serde_json::from_slice(&bytes)?;
            let expected = request.as_object_mut().unwrap().remove("outputs").unwrap();
            assert_eq!(request["model"], name);
            let mut timings = Vec::new();
            let mut delta = 0f32;
            let mut tensors = 0;
            for run in 0..4 {
                let value = request.clone();
                let start = Instant::now();
                let produced = evaluate(value, &dir, &mut sessions, &stop).with_context(|| name)?;
                timings.push(start.elapsed().as_secs_f64() * 1e3);
                let outputs = &produced["outputs"];
                assert_eq!(
                    outputs.as_object().unwrap().len(),
                    expected.as_object().unwrap().len()
                );
                for (key, want) in expected.as_object().unwrap() {
                    let got = &outputs[key];
                    assert_eq!(got["shape"], want["shape"], "{name}/{key}");
                    for (i, (actual, reference)) in floats(got).into_iter().zip(floats(want)).enumerate() {
                        if run == 0 {
                            count += 1;
                            tensors += 1;
                        }
                        if actual == reference {
                            continue;
                        }
                        let error = (actual - reference).abs();
                        delta = delta.max(error);
                        assert!(
                            error <= 2e-5 * reference.abs().max(1.),
                            "{name}/{key} {i}: {actual} vs {reference}"
                        );
                    }
                }
            }
            timings[1..].sort_by(f64::total_cmp);
            eprintln!(
                "{name} values={tensors} max_abs={delta:.8} cold_ms={:.3} warm_ms={:.3}",
                timings[0], timings[2]
            );
        }
        eprintln!("verified {count} values across {} models", sessions.len());
        assert_eq!(sessions.len(), 11);
        Ok(())
    })
}
