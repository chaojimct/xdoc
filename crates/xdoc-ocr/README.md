# xdoc-ocr

跨平台 OCR 引擎与后处理（xdoc 家族成员）：

- **统一引擎接口**：`OcrEngine::{recognize_png, recognize_lines}`，返回全文 + 行/词归一化框（`OcrDetailed` / `OcrLine` / `OcrWord`）。
- **系统引擎**：Windows `Windows.Media.Ocr`（`MediaOcrEngine`，WinRT，线程绑定）、macOS Vision（`VisionOcrEngine`）。
- **RapidOCR ONNX**（feature `rapid-dynamic` 或 `rapid-bundled`）：PP-OCRv6 small，模型目录由调用方提供；`rapid-dynamic` 从组件目录动态加载 `onnxruntime.dll`，`rapid-bundled` 静态链接 ort。
- **自动调度**：`AutoOcrEngine::new(mode, model_dir)`，`OcrEngineMode::{Auto, Media, Rapid}`。
- **后处理**：`postprocess::{is_cjk_char, join_words, format_result, normalize}`（CJK 感知空格策略，与 `xdoc-model::text_select` 同口径）。
- **二维码**（feature `qr`，默认开）：`qr::{decode_rgba, decode_bytes, QrCode}`（纯 Rust `rqrr`）。

只搬「引擎 + 纯逻辑」；任务队列、落库等业务状态机留在调用方（如 Clipx 的 `clipx-ocr` 队列壳、FindX 的 `findx2-content::ocr` 业务壳）。

```toml
# 只需要系统 OCR + 二维码：
xdoc-ocr = "0.3"
# 需要 RapidOCR 且从自己的组件目录加载 onnxruntime：
xdoc-ocr = { version = "0.3", default-features = false, features = ["rapid-dynamic"] }
```
