# AGENTS.md — xdoc 仓库约束

xdoc = `findx2-pinyin` / `xdoc-model` / `xdoc-ocr` / `xdoc-gpui` 的独立仓库（从 FindX 2 拆出）。
发版、升级 gpui-kit、版本策略、失败处置，一律照 `docs/XDOC-RELEASE-RUNBOOK.md` 执行（AI 可直接按步骤做）。

## 硬约束（校验器会拦）

- 发布顺序：`findx2-pinyin → xdoc-model → xdoc-ocr → xdoc-gpui`
- 四个库版本**显式 semver 且四者一致**，禁止 `version.workspace = true`
- 内部依赖的 `version` 必须等于库版本，且同时写 `path`
- `xdoc-gpui` 的 `gpui-kit` 必须精确 pin（`=X.Y.Z`），并与 `src/lib.rs::GPUI_KIT_VERSION` 一致
- 库代码零业务依赖：不得引用宿主 crate（`findx2-gui-native` / `findx2-service`）
- 发布前跑：`python scripts/check_xdoc_publish.py` + `pwsh -File scripts/publish-xdoc.ps1 -DryRun`
- 发布后再打 tag：`git tag xdoc-v<libversion>`

## 目录约定

- `crates/<name>/` 四个 crate，各自带 `README.md`（含兼容矩阵）
- `docs/` 发版手册与设计/调研文档
- `scripts/` 发版校验与发布脚本
