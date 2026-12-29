use super::*;
use image::Rgba;
use litepet_core::art;
use std::{
    fs,
    time::{Duration, Instant},
};

include!(concat!(env!("OUT_DIR"), "/extras.rs"));

fn wait(hd: &mut Hd) {
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut last = 0.;
    while hd.progress() < 1. {
        hd.poll();
        assert!(hd.error().is_none(), "{:?}", hd.error());
        assert!((last..=1.).contains(&hd.progress()));
        last = hd.progress();
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(8));
    }
}

fn stock() -> Book {
    let mut book = Book::load(include_bytes!("../../assets/xiaoke/spritesheet.webp")).unwrap();
    for &(id, label, data) in EXTRAS {
        book.insert(id, label, art::decode(data).unwrap()).unwrap();
    }
    book
}

#[test]
fn lazy_factory_rows_match_registered_pixels_and_share_only_when_unedited() {
    let mut eager = stock();
    use_redrawn(&mut eager).unwrap();
    let lazy = factory_book(EXTRAS).unwrap();
    assert_eq!(lazy.0.len(), eager.0.len());
    assert_eq!(lazy.0.values().map(Clip::len).sum::<u32>(), 139);
    let mut outfit = lazy.clone();
    for (id, clip) in &lazy.0 {
        let expected = &eager.0[id];
        assert_eq!(clip.len(), expected.len());
        assert_eq!(clip.label, expected.label);
        assert_eq!(bundled_webp(clip).unwrap(), bundled_webp(expected).unwrap());
        assert!(is_redrawn(id, clip));
        assert!(
            !clip.strip.is_decoded(),
            "{id}: metadata should not inflate a row"
        );
        for frame in 0..clip.len() {
            assert!(clip.frame(frame) == expected.frame(frame), "{id}/{frame}");
        }
        assert!(std::ptr::eq(clip.strip.as_ref(), outfit.0[id].strip.as_ref()));
    }
    let edit = outfit.0.get_mut("wave").unwrap();
    edit.strip.make_mut().get_pixel_mut(95, 108)[1] ^= 1;
    assert!(!is_redrawn("wave", edit));
    assert!(bundled_webp(edit).is_none());
    assert!(lazy.0["wave"].strip == eager.0["wave"].strip);
    assert!(is_redrawn("wave", &lazy.0["wave"]));
}

#[test]
fn bundled_book_matches_each_action_without_disk_or_inference() {
    let dir = tempfile::tempdir().unwrap();
    let book = stock();
    let mut hd = Hd::start(dir.path(), &book);
    wait(&mut hd);
    assert!(dir.path().read_dir().unwrap().next().is_none());
    assert!(hd.frame("missing", 0).is_none());
    assert!(hd.strips.is_empty() && hd.active.bundled.is_none());
    assert_eq!(hd.registered.len(), book.0.len());
    for (id, clip) in &book.0 {
        assert_eq!(hd.strip(id).unwrap().dimensions(), (384 * clip.len(), 416));
        let registered = art::decode(bundled_webp(clip).unwrap()).unwrap();
        let first = hd.frame(id, 0).unwrap();
        assert_eq!(first.dimensions(), (384, 416));
        assert!(first == hd.frame(id, clip.len()).unwrap(), "{id}");
        for index in 0..clip.len() {
            let frame = hd.frame(id, index).unwrap();
            assert!(
                frame == crop_frame(&registered, index),
                "{id}/{index} was resampled"
            );
            assert!(frame.pixels().any(|p| p[3] >= 128), "{id} {index}");
        }
    }
}

#[test]
fn desktop_uses_embedded_pixels_only_for_larger_unmodified_art() {
    let mut book = Book::load(include_bytes!("../../assets/xiaoke/spritesheet.webp")).unwrap();
    let idle = book.0.get_mut("idle").unwrap();
    let mut source = FrameSource::default();
    assert!(source.frame(None, "idle", idle, 1, W) == idle.frame(1));
    let embedded = art::decode(bundled_webp(idle).unwrap()).unwrap();
    let large = source.frame(None, "idle", idle, 1, W + 1);
    assert_eq!(large.dimensions(), (384, 416));
    assert!(large == crop_frame(&embedded, 1));
    assert!(source.frame(None, "idle", idle, idle.len(), 267) == crop_frame(&embedded, 0));

    // Same action name and dimensions, but a different drawing.
    idle.strip.make_mut().get_pixel_mut(97, 96)[0] ^= 1;
    assert!(bundled_webp(idle).is_none());
    assert!(source.frame(None, "idle", idle, 0, 356) == idle.frame(0));
}

#[test]
fn redrawn_rows_keep_registration_and_leave_custom_art_untouched() {
    let original = stock();
    let mut redrawn = original.clone();
    use_redrawn(&mut redrawn).unwrap();
    let mut seen = 0;
    for (id, initial) in &original.0 {
        let clip = &redrawn.0[id];
        assert_eq!(clip.len(), initial.len());
        assert_eq!(clip.label, initial.label);
        let Some(asset) = cache::REDRAWN.iter().find(|row| row.id == id) else {
            assert!(initial.strip == clip.strip, "{id}");
            continue;
        };
        seen += 1;
        assert!(asset.replaces(&initial.strip));
        assert!(is_redrawn(id, clip));
        let large = art::decode(bundled_webp(clip).unwrap()).unwrap();
        assert!(asset.matches(&large), "{id}");
        assert_eq!(large.dimensions(), (WIDTH * clip.len(), HEIGHT));
        for index in 0..clip.len() {
            let normal = clip.frame(index);
            art::transparent(&normal).unwrap();
            let cell = crop_frame(&large, index);
            let anchor = |image: &RgbaImage| {
                image
                    .enumerate_pixels()
                    .filter_map(|(_, y, pixel)| (pixel[3] > 40).then_some(y + 1))
                    .max()
                    .unwrap()
            };
            assert!(anchor(&cell).abs_diff(2 * anchor(&normal)) <= 2, "{id}[{index}]");
        }
    }
    assert_eq!(seen, cache::REDRAWN.len());

    let mut customized = original;
    for clip in customized.0.values_mut() {
        clip.strip.make_mut().get_pixel_mut(96, 97)[0] ^= 1;
    }
    let edited = customized.clone();
    use_redrawn(&mut customized).unwrap();
    for (id, clip) in &customized.0 {
        assert!(!is_redrawn(id, clip));
        assert!(clip.strip == edited.0[id].strip);
    }
}

fn custom() -> Book {
    let mut row = RgbaImage::new(W * 2, H);
    for (x, y, p) in row.enumerate_pixels_mut() {
        if (83..110).contains(&(x % W)) && (112..151).contains(&y) {
            *p = if x < W {
                Rgba([221, 82, 40, 255])
            } else {
                Rgba([12, 62, 214, 255])
            };
        }
    }
    let mut book = Book::default();
    book.insert("idle", "待机", row).unwrap();
    book
}

#[test]
fn offline_model_preserves_alpha_motion_and_cached_pixels() {
    // The loaded DLL is locked until its process exits. Exercise a real
    // restart and let the parent release the temporary runtime files.
    const CHILD: &str = "LITEPET_TEST_HD_CACHE";
    if let Some(path) = std::env::var_os(CHILD) {
        infer_and_repair(Path::new(&path));
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .arg("--exact")
        .arg(thread::current().name().unwrap())
        .env(CHILD, dir.path())
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    let book = custom();
    let cache = dir.path().join("hd/animevideov3-2x-v1");
    let cached = cache::Key::new(&book.0["idle"].strip).load(&cache, 2).unwrap();
    let mut restarted = Hd::start(dir.path(), &book);
    wait(&mut restarted);
    assert!(cached == restarted.strips["idle"]);
    dir.close().unwrap();
}

fn infer_and_repair(dir: &Path) {
    let book = custom();
    let mut hd = Hd::start(dir, &book);
    assert!(hd.frame("idle", 0).is_none());
    wait(&mut hd);
    let red = hd.frame("idle", 0).unwrap();
    let blue = hd.frame("idle", 1).unwrap();
    assert_eq!(red.dimensions(), (384, 416));
    assert!(red.get_pixel(190, 260)[0] > 180 && red.get_pixel(190, 260)[2] < 90);
    assert!(blue.get_pixel(190, 260)[2] > 160 && blue.get_pixel(190, 260)[0] < 60);
    assert_eq!(red.get_pixel(0, 0)[3], 0);
    assert!(red.get_pixel(190, 260)[3] > 245);
    let cache_dir = dir.join("hd/animevideov3-2x-v1");
    let key = cache::Key::new(&book.0["idle"].strip);
    let cached = key.load(&cache_dir, 2).unwrap();
    assert!(cached == hd.strips["idle"]);
    let mut edited = book.clone();
    edited
        .0
        .get_mut("idle")
        .unwrap()
        .strip
        .make_mut()
        .get_pixel_mut(92, 120)[0] = 17;
    assert!(
        cache::Key::new(&edited.0["idle"].strip)
            .load(&cache_dir, 2)
            .is_none()
    );
    let saved = key.path(&cache_dir);
    fs::write(&saved, b"partial").unwrap();
    let mut retry = Hd::start(dir, &book);
    wait(&mut retry);
    assert!(key.load(&cache_dir, 2).unwrap() == cached);

    // A single imported pose has no bundled row. Compare the real model's
    // output to the same pose on the pre-rendered release sheet.
    let stock = Book::load(include_bytes!("../../assets/xiaoke/spritesheet.webp")).unwrap();
    let mut portrait = Book::default();
    portrait.insert("idle", "待机", stock.first()).unwrap();
    let mut single = Hd::start(dir, &portrait);
    wait(&mut single);
    let rendered = single.frame("idle", 0).unwrap();
    let idle = &stock.0["idle"];
    let expected = cache::Key::new(&idle.strip).load(&cache_dir, idle.len()).unwrap();
    let mut difference = 0u64;
    let mut count = 0u64;
    for (x, y, pixel) in rendered.enumerate_pixels() {
        let target = expected.get_pixel(x, y);
        if pixel[3].max(target[3]) > 127 {
            difference += pixel
                .0
                .iter()
                .zip(target.0)
                .map(|(a, b)| u64::from(a.abs_diff(b)))
                .sum::<u64>();
            count += 4;
        }
    }
    assert!(
        count > 20_000 && difference < count * 5,
        "foreground difference {difference}/{count}"
    );
}

#[test]
fn cancelled_work_does_not_start_the_runtime() {
    let dir = tempfile::tempdir().unwrap();
    let (tx, _rx) = mpsc::channel();
    assert!(render(dir.path(), custom(), &tx, &AtomicBool::new(true)).is_err());
    assert!(dir.path().read_dir().unwrap().next().is_none());
}

#[test]
fn cache_refuses_a_valid_image_missing_a_pose() {
    let dir = tempfile::tempdir().unwrap();
    let key = cache::Key::new(&custom().0["idle"].strip);
    let mut row = RgbaImage::new(WIDTH * 2, HEIGHT);
    row.put_pixel(80, 80, Rgba([100, 100, 100, 255]));
    key.save(dir.path(), &row).unwrap();
    assert!(key.load(dir.path(), 2).is_none());
}
