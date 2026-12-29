# LitePet HD assets

The Windows x64 executable carries the CPU runtime, model, notices and the
prepared high-resolution animation rows. Building or using HD requires no
additional model or runtime download.

* Real-ESRGAN `realesr-animevideov3.onnx` is the BSD-3-Clause model used by
  Hermes Desktop Lite. The pinned file's SHA-256 is
  `231389f751906dc54bec06a93ed463bd5dfbb576d9fca5bb8d0a2c67ba938356`.
  See [LICENSE-realesrgan](LICENSE-realesrgan).
* `onnxruntime-1.31.1-x64.dll.deflate` is the raw DEFLATE-compressed
  `runtimes/win-x64/native/onnxruntime.dll` from Microsoft.ML.OnnxRuntime
  1.31.1. Its uncompressed SHA-256 is
  `cb2fa518b18356617f6f9f460c012501da2819ec7e5c1d80bd8f5de20492db0c`.
  See [LICENSE-onnxruntime](LICENSE-onnxruntime) and
  [ThirdPartyNotices-onnxruntime.txt](ThirdPartyNotices-onnxruntime.txt).
* The two lossless WebPs under `bundled/` are Xiaoke's pre-rendered sheet
  and dance strip from the same release. Their filenames begin with the
  first 128 bits of the corresponding original artwork's SHA-256.
  The remaining moves already contain high-resolution art.

The build checks the fixed assets and pairs each 2× row with the SHA-256
of its regular RGBA pixels. Custom drawings use local inference and a
versioned WebP cache. A cache miss leaves the regular drawing on screen
until its complete animation is ready. The runtime is extracted only for
inference and verified before loading. The raster cache is limited to
128 MiB and 256 rows.

Run `cargo test --locked hd::` on Windows x64 to cover the bundled rows,
offline CPU inference, cancellation, cache recovery and runtime verification.
