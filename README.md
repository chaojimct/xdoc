# xdoc

文档解析与 GPUI 渲染的可复用库集合（从 FindX 2 拆出的独立仓库）。

| crate | 版本 | 作用 |
|---|---|---|
| `findx2-pinyin` | 0.3.0 | 拼音字母表唯一实现：CJK → ASCII 全拼/首字母、音节切分、模糊音。无 IO / 索引依赖 |
| `xdoc-model` | 0.3.0 | 文档格式解析与版式模型：docx/doc/xlsx/xls/pptx/ppt/markdown/csv/rtf/pdf 文本与页面光栅 + 命中定位。零 UI 依赖 |
| `xdoc-ocr` | 0.3.0 | 跨平台 OCR 引擎与后处理：Windows Media OCR / macOS Vision / RapidOCR ONNX（可选）+ 二维码识别 + 行框/词框。零 UI 依赖 |
| `xdoc-gpui` | 0.3.0 | GPUI 文档视图组件：docx / markdown / pptx / xlsx / pdf 通用渲染，配色与图片解码由宿主注入（零业务依赖） |

依赖方向（发布顺序，硬约束）：

```
findx2-pinyin  →  xdoc-model  →  xdoc-ocr  →  (独立)
                              →  xdoc-gpui  →  gpui-kit (=0.9.1 精确 pin)
```

## 目录

```
crates/
  findx2-pinyin/   # 拼音基础库
  xdoc-model/      # 格式解析 + 版式模型 + PDF/图片光栅（text_select 共享字格选区）
  xdoc-ocr/        # OCR 引擎（Media / Vision / RapidOCR）+ 后处理 + 二维码
  xdoc-gpui/       # GPUI 渲染组件（Host 注入 DocTheme / ImageProvider）
docs/
  XDOC-RELEASE-RUNBOOK.md   # 发版手册（给 AI / 维护者照做）
  OCR.md                    # OCR 子模块抽取方案（已落地 xdoc-ocr 0.3.0）
scripts/
  check_xdoc_publish.py     # 发布前静态校验
  publish-xdoc.ps1          # 按依赖顺序发布 + 等索引（-DryRun 演练）
```

## 构建与测试

```powershell
cargo test -p findx2-pinyin --lib --offline
cargo test -p xdoc-model --lib --offline
cargo test -p xdoc-ocr --lib --offline
cargo test -p xdoc-gpui --lib --offline
python scripts/check_xdoc_publish.py
pwsh -File scripts/publish-xdoc.ps1 -DryRun
```

## 发布

照 `docs/XDOC-RELEASE-RUNBOOK.md` 执行；`AGENTS.md` 里列了校验器会拦的硬约束。
发版后在独立仓库打 tag：`git tag xdoc-v<libversion>`。

## 与下游（FindX / clipx）的关系

- 发布产物是 crates.io 上的四个 crate；下游用 `version`（registry）或 git tag 依赖。
- 在独立仓库落地之前，FindX 2 与 clipx 各自在自己的 workspace 里保留了一份拷贝（`crates/xdoc-*`、`crates/findx2-pinyin`）。
- 切换下游到本仓库（二选一，等远端仓库就绪后做）：
  1. **registry 依赖**：下游 `Cargo.toml` 写 `xdoc-gpui = "0.2.0"`、`xdoc-model = "0.2.0"`（先按 runbook 发到 crates.io）；
  2. **git 依赖**：`xdoc-gpui = { git = "https://github.com/chaojimct/xdoc", tag = "xdoc-v0.3.0", package = "xdoc-gpui" }`；
  3. 本地联调：`path = "../xdoc/crates/xdoc-gpui"`（同时删掉下游自己的拷贝，避免两份漂移）。
- `xdoc-gpui` 的 `gpui-kit = "=0.9.1"` 决定了下游的 kit 版本，升级按 runbook §6。
