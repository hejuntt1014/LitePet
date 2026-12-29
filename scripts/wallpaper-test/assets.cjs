'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

function findRoot(start) {
  let dir = start;
  while (dir !== path.dirname(dir)) {
    if (
      ['src/themes.rs', 'src/train.rs', 'ui/wallpaper.js', 'Cargo.toml'].every((name) =>
        fs.existsSync(path.join(dir, name)),
      )
    )
      return dir;
    dir = path.dirname(dir);
  }
  throw new Error('Place the wall-test folder inside the LitePet checkout.');
}

const root = findRoot(__dirname);
const out = path.join(root, 'target', 'qa', 'wall-rendered');
const write = (name, value) => fs.writeFileSync(path.join(out, name), value);
const relativeFile = (name) => path.relative(root, path.join(out, name)).split(path.sep).join('/');

function fixtures(reuse) {
  fs.mkdirSync(out, { recursive: true });
  const data = path.join(out, 'scenes.json');
  const temp = path.join(out, 'temp');
  fs.mkdirSync(temp, { recursive: true });
  // Keep Chromium's temporary profile and compiler scratch in the ignored target.
  Object.assign(process.env, { TEMP: temp, TMP: temp, TMPDIR: temp });
  if (!reuse) {
    // The exported fixture calls the production registry without linking
    // Wry, Win32 or any provider. No copies of the art live in the tests.
    const rel = path.relative(out, root).split(path.sep).join('/');
    write(
      'Cargo.toml',
      [
        '[package]',
        'name="litepet-wall-fixture"',
        'version="0.0.0"',
        'edition="2024"',
        'publish=false',
        '[workspace]',
        '[[bin]]',
        'name="litepet-wall-fixture"',
        'path="fixture.rs"',
        '[dependencies]',
        'base64="0.22"',
        'chrono="0.4"',
        'serde_json="1"',
        '[profile.dev]',
        'debug=0',
        '',
      ].join('\n'),
    );
    write(
      'fixture.rs',
      [
        '#[path="' + rel + '/src/themes.rs"] mod themes;',
        '#[path="' + rel + '/src/train.rs"] mod train;',
        '#[path="' + rel + '/src/wallpaper/document.rs"] mod document;',
        'fn main() {',
        '    let out = std::path::PathBuf::from(std::env::args_os().nth(1).unwrap());',
        '    std::fs::write(out.join("wallpaper.html"), document::document()).unwrap();',
        '    std::fs::write(out.join("organizer.html"), document::organizer()).unwrap();',
        '    let cards = themes::desktop_previews();',
        '    let mut data = serde_json::json!({});',
        '    for entry in cards.as_array().unwrap() {',
        '        let id = entry["id"].as_str().unwrap();',
        '        assert!(themes::valid(id));',
        '        assert_eq!(entry["dark"], themes::is_dark(id));',
        '        data[id] = themes::assets(id);',
        '    }',
        '    data["cards"] = cards;',
        '    std::fs::write(out.join("scenes.json"), serde_json::to_vec(&data).unwrap()).unwrap();',
        '}',
        '',
      ].join('\n'),
    );
    fs.copyFileSync(path.join(root, 'Cargo.lock'), path.join(out, 'Cargo.lock'));
    execFileSync(
      'cargo',
      [
        'run',
        '--quiet',
        '--offline',
        '--manifest-path',
        path.join(out, 'Cargo.toml'),
        '--target-dir',
        path.join(out, 'build'),
        '--',
        out,
      ],
      {
        cwd: root,
        env: { ...process.env, CARGO_NET_OFFLINE: 'true', RUSTUP_NO_UPDATE_CHECK: '1' },
        stdio: 'inherit',
        windowsHide: true,
      },
    );
  }
  return JSON.parse(fs.readFileSync(data, 'utf8'));
}

function chromium() {
  for (const pkg of ['playwright', 'playwright-core', '@playwright/test']) {
    try {
      return require(pkg).chromium;
    } catch (error) {
      if (error.code !== 'MODULE_NOT_FOUND') throw error;
    }
  }
  throw new Error('A locally installed Playwright module is required. Set NODE_PATH if needed.');
}

function wallpaperHtml() {
  return fs.readFileSync(path.join(out, 'wallpaper.html'), 'utf8');
}

module.exports = { root, out, write, relativeFile, fixtures, chromium, wallpaperHtml };
