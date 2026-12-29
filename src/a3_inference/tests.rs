use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use litepet_core::art::Book;
use serde_json::json;
use std::{process::Command, time::Instant};

pub(crate) fn rl_payload(rows: usize) -> Value {
    let zeros = |shape: &[usize]| {
        let bytes = vec![0u8; shape.iter().product::<usize>() * size_of::<f32>()];
        json!({"dtype":"float32","shape":shape,"data":STANDARD.encode(bytes)})
    };
    json!({"model":"rl","inputs":{
        "obs_static": zeros(&[rows, 556]),
        "hist_tokens": zeros(&[rows, 24, 88]),
        "action_feat": zeros(&[rows, 111]),
    }})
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
    let valid = rl_payload(3);
    assert!(tensors::Input::parse(valid.clone()).is_ok());
    for invalid in [
        "../rl",
        "rl.onnx",
        "https://example.invalid/a",
        "onnxruntime.dll",
        "rnad-play",
        "grand-declare",
        "rl-v6",
        "rl-v9",
    ] {
        let mut payload = valid.clone();
        payload["model"] = json!(invalid);
        assert!(tensors::Input::parse(payload).is_err(), "{invalid}");
    }
    for (key, field, bad) in [
        ("hist_tokens", "dtype", json!("int64")),
        ("obs_static", "data", json!("AAAA")),
        ("obs_static", "shape", json!([3, 555])),
        ("hist_tokens", "shape", json!([3, 23, 88])),
        ("hist_tokens", "shape", json!([3, 24, 89])),
        ("action_feat", "shape", json!([3, 110])),
    ] {
        let mut payload = valid.clone();
        payload["inputs"][key][field] = bad;
        assert!(tensors::Input::parse(payload).is_err(), "{key} {field}");
    }
    let mut mismatched = valid.clone();
    mismatched["inputs"]["action_feat"] = rl_payload(2)["inputs"]["action_feat"].take();
    assert!(tensors::Input::parse(mismatched).is_err());
    assert!(tensors::Input::parse(rl_payload(0)).is_err());
    assert!(tensors::Input::parse(rl_payload(129)).is_err());
    let mut extra = valid;
    extra["inputs"]["extra"] = extra["inputs"]["obs_static"].clone();
    assert!(tensors::Input::parse(extra).is_err());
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
        let start = Instant::now();
        worker.submit(101, rl_payload(1))?;
        let single = await_reply(&mut worker, 101)?;
        let outputs = &single["outputs"];
        assert_eq!(outputs["play_q"]["shape"], json!([1]));
        assert_eq!(outputs["declare_q"]["shape"], json!([1, 2]));
        let score = floats(&outputs["play_q"])[0];
        assert!(score.is_finite());
        assert!(floats(&outputs["declare_q"]).iter().all(|v| v.is_finite()));
        eprintln!("rl cold {:?}, play_q {score}", start.elapsed());
        let deadline = Instant::now() + Duration::from_secs(90);
        while hd.progress() < 1. {
            hd.poll();
            assert!(hd.error().is_none(), "{:?}", hd.error());
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(hd.frame("idle", 0).unwrap().dimensions(), (384, 416));
        // The game scores at most 128 candidate plays per call.
        worker.submit(102, rl_payload(128))?;
        let batch = await_reply(&mut worker, 102)?;
        let plays = &batch["outputs"]["play_q"];
        assert_eq!(plays["shape"], json!([128]));
        assert!(floats(plays).iter().all(|v| (v - score).abs() < 0.002));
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
        assert_eq!(sessions.len(), catalog::MODELS.len());
        Ok(())
    })
}
