# OCR 子模块抽取调研（clipx-ocr → xdoc-ocr）

> **落地状态（2026-12-31）**：已完成。crates/xdoc-ocr（0.3.0）承载引擎/后处理/二维码，xdoc_model::text_select 合并字格选区；FindX（indx2-content::ocr、indx2-gui-native::pdf_text）与 Clipx（clipx-ocr 队列壳、clipx-app::logic）均已切到共享实现，见 0.3.0 tag xdoc-v0.3.0。下文为原调研方案，保留作设计记录。

> 2026-12-31。调研范围：`clipx/crates/clipx-ocr`（全量 6 文件）、`clipx-app/src/logic.rs` 的 OCR 选区纯逻辑、
> `findx2-content/src/ocr.rs`、`findx2-gui-native/src/pdf_text.rs`。结论：**值得抽，做成独立 crate `xdoc-ocr`，
> 但只搬"引擎 + 纯逻辑"，队列与落库留在 clipx**。本次仅出方案，未实施。

## 1. clipx-ocr 现状

| 文件 | 行数 | 内容 | 是否可搬 |
|---|---|---|---|
| `src/lib.rs` | 566 | `trait OcrEngine{ recognize_png, recognize_lines }`、`OcrLine/OcrWord/OcrDetailed`（0..1 归一化行框+词框）、`OcrEngineMode{Auto,Media,Rapid}`、`AutoOcrEngine`（Windows `Media.Ocr` WinRT / macOS Vision / 可选 `rapidocr-core 0.2.2`）、**`OcrJob/OcrQueue/worker`（写 `clipx_store`）** | 引擎与类型可搬；`OcrQueue/OcrJob/worker` 与单测里的 `Store` 依赖留在 clipx |
| `src/media_ocr.rs` | 296 | Windows `Windows.Media.Ocr`（WinRT，线程绑定） | 可搬（`windows` 0.59 → 统一到 0.61.x） |
| `src/vision.rs` | 279 | macOS `Vision`（`objc2` 0.6 直调） | 可搬 |
| `src/rapid.rs` | 324 | RapidOCR ONNX（`rapidocr-core`，feature `rapid`，`models_ready(model_dir)`） | 可搬；与 `findx2-content/src/ocr.rs` 的 RapidOCR 接入**重复**，合并为一份 |
| `src/postprocess.rs` | 174 | `is_cjk_char / join_words / format_result / normalize` 纯函数 | 可搬 |
| `src/qr.rs` | 121 | 二维码识别（`rqrr`，纯 Rust） | 可搬（feature `qr`） |

业务耦合点（必须留在 clipx）：`clipx-store`（`get_ocr / mark_ocr_pending / set_ocr_result / list_ocr_backfill /
mark_file_ocr_* …` 的 SQLite 状态机 state=2/3）与 `clipx-core`（`NewEntry` 仅测试用）。

## 2. 选区纯逻辑（真正的可复用核心）

- clipx：`clipx-app/src/logic.rs`（~L2615 的 `OcrLineView/OcrWordView`；~L7235–7600 的 `OcrFlatWord / flatten_ocr_words /
  pdf_text_to_ocr_lines / push_char_cells / ocr_selection_runs / ocr_line_range / ocr_nearest_word / ocr_text_in_word_range /
  ocr_lines_in_rect`）——OCR 框与 PDF 文本层共用同一套"字格"选区模型，零 UI 依赖。
- findx2：本轮 `crates/findx2-gui-native/src/pdf_text.rs` 是它的 PDF 文本层移植（`PdfChar` 字格、`nearest_char`、
  `press` 双击整行、`drag_update`、`selection_runs`、`selection_text`、CJK 感知 `join_words`，含全角标点不补空格的修正）。
- 两份是同一套算法，**抽成一份**放 xdoc：`xdoc_model::text_select`（纯几何/纯文本，无 UI、无 anyhow）。

## 3. 抽取方案

新建 `crates/xdoc-ocr`（版本与 xdoc-model / xdoc-gpui 同步 0.2.x）：

```
xdoc-ocr
├─ engine:  OcrEngine trait · OcrDetailed/OcrLine/OcrWord · OcrEngineMode · AutoOcrEngine
│           ├─ media  (Windows WinRT Media.Ocr / macOS Vision)       —— 默认启用
│           ├─ rapid  (feature "rapid"，可选 rapidocr-core + model_dir) —— 与 findx2-content::ocr 合并
│           └─ qr     (feature "qr"，rqrr)
└─ postprocess: is_cjk_char / join_words / format_result / normalize
```

- `xdoc-model::text_select`：统一字格 `XChar{text,x,y,w,h,line,group}` + `flatten` + `nearest_char` + `press` + `drag_update`
  + `line_range` + `selection_runs` + `selection_text`。findx2 `pdf_text.rs` 与 clipx `logic.rs` 的 `ocr_*` 都改成薄封装调用；
  `PdfChar` 直接 `type PdfChar = xdoc_model::text_select::XChar`。
- 队列/落库不搬：`OcrQueue`（`clipx-app` 侧新建 `clipx-ocr-queue` 或留在 `clipx-app`），其 worker 调 `xdoc_ocr` 引擎。
- findx2 侧：`findx2-content::ocr` 的 RapidOCR 组装（`build_engine / ocr_rgb / ocr_rgba / ocr_image_boxes / warm_up /
  engine_loaded`）迁到 `xdoc_ocr::rapid`；`findx2-content` 只保留「OCR 开关、组件包校验（`pack-ocr-component.py` 模型清单）、
  写内容索引」的业务壳。

## 4. 依赖与风险

- `windows` 版本：clipx 0.59 vs findx2 0.61.3 → xdoc-ocr 统一 0.61.x（`Media_Ocr` / `Globalization` / `Graphics_Imaging` /
  `Storage_Streams` / `Foundation`）。WinRT 引擎必须与创建它的线程同线程使用（现有 `AutoOcrEngine::new` 注释已约定）。
- 错误类型：clipx 用 `anyhow::Error`，findx2 用 `String`；`xdoc-ocr` 对外用自有 `enum OcrError`（实现 `Display/Error`），
  `anyhow` 只在测试/适配层用，避免给 xdoc-model 引入 anyhow。
- rapidocr-core / 模型文件体积（约 +25MB）只在 feature `rapid` 打开时注入；下游按需裁剪（clipx 的 `ocr-rapid`、findx2 的
  OCR 扩展组件包）。
- 平台后端 cfg：`cfg(windows)` / `cfg(target_os = "macos")` / 其他平台无系统引擎，只能走 `rapid`（或返回"引擎不可用"）。
- 版本约束照旧：三库 + `xdoc-ocr` 同版本，`xdoc-ocr` 依赖 `xdoc-model` 须同时写 `version` 和 `path`。

## 5. 建议落地顺序

1. xdoc 建 `crates/xdoc-ocr`：搬 `lib.rs`（去掉 Queue/Job/worker）、`media_ocr.rs`、`vision.rs`、`rapid.rs`、`postprocess.rs`、`qr.rs`，补 `check_xdoc_publish.py` 的发布顺序表。
2. xdoc-model 建 `text_select`，先把 findx2 `pdf_text.rs` 切过去（单测原样迁移），clipx `logic.rs` 的 `ocr_*` 随后切。
3. 合并 `findx2-content::ocr` 的 RapidOCR 组装进 `xdoc_ocr::rapid`，`findx2-content` 只留业务壳。
4. 下游 FindX / clipx 改为依赖 `xdoc-ocr` 发布版本。
