//! 跨平台 OCR 引擎与后处理（xdoc 家族成员，零 UI 依赖）。
//!
//! - 引擎抽象 [`OcrEngine`]（输入图片字节 → 后处理文本 / 带行词框的 [`OcrDetailed`]）；
//! - 系统引擎：Windows `Media.Ocr`（[`MediaOcrEngine`]）/ macOS Vision（[`VisionOcrEngine`]）；
//! - 精度引擎：RapidOCR ONNX（feature `rapid`，见 [`rapid`]）；
//! - 后处理：[`postprocess`]（CJK 感知空格策略，与 `xdoc_model::text_select` 同口径）；
//! - 二维码（feature `qr`）：[`qr`]。
//!
//! 队列、落库等业务状态机不在这里：本 crate 只提供「引擎 + 纯逻辑」。

pub mod postprocess;
#[cfg(feature = "qr")]
pub mod qr;
#[cfg(feature = "rapid")]
pub mod rapid;

#[cfg(windows)]
mod media_ocr;
#[cfg(windows)]
pub use media_ocr::MediaOcrEngine;
#[cfg(target_os = "macos")]
mod vision;
#[cfg(target_os = "macos")]
pub use vision::VisionOcrEngine;

/// OCR 统一错误类型（避免把 anyhow 引入库公共 API）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OcrError {
    /// 引擎不可用（缺语言包 / 无系统引擎 / 模型未就绪）。
    Unavailable(String),
    /// 图片解码或重编码失败。
    Decode(String),
    /// 引擎初始化或识别失败。
    Engine(String),
}

impl std::fmt::Display for OcrError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable(msg) => write!(f, "OCR 引擎不可用：{msg}"),
            Self::Decode(msg) => write!(f, "{msg}"),
            Self::Engine(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for OcrError {}

pub type OcrResult<T> = std::result::Result<T, OcrError>;

/// 识别引擎抽象（接口不变换实现：系统引擎 / 拓展包 / 单测 Mock）。
pub trait OcrEngine: Send {
    /// 输入 PNG 字节，返回后处理完成的 OCR 文本（空串表示图中无文字）。
    fn recognize_png(&mut self, png: &[u8]) -> OcrResult<String>;

    /// 带行框的识别：文本与 `recognize_png` 一致，另附行级框
    /// （归一化 0-1 坐标，相对送入引擎的缩放后位图）。
    /// 默认实现只给文本、行框为空（旧引擎/单测 Mock 走此路径）。
    fn recognize_lines(&mut self, png: &[u8]) -> OcrResult<OcrDetailed> {
        Ok(OcrDetailed {
            text: self.recognize_png(png)?,
            lines: Vec::new(),
        })
    }
}

/// OCR 行框：文本 + 归一化外接框（相对识别用位图，0-1）。
/// 调用方常整体序列化为 JSON（如 `payloads.ocr_boxes`），每行约 30-60 字节。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OcrLine {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 词级框：中文引擎词多为 1-3 字，约等于按字选。
    /// 缺失（旧数据）时反序列化默认为空，预览降级为行框。
    #[serde(default)]
    pub words: Vec<OcrWord>,
}

/// OCR 词框：归一化坐标（相对识别用位图，0-1）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct OcrWord {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// 带框识别结果：全文（后处理后）+ 行框。
#[derive(Debug, Clone)]
pub struct OcrDetailed {
    pub text: String,
    pub lines: Vec<OcrLine>,
}

impl OcrLine {
    /// 归一化钳制（引擎浮点误差可能微超 0-1）。
    pub fn clamped(mut self) -> Self {
        self.x = self.x.clamp(0.0, 1.0);
        self.y = self.y.clamp(0.0, 1.0);
        self.w = self.w.clamp(0.0, 1.0 - self.x);
        self.h = self.h.clamp(0.0, 1.0 - self.y);
        self.words = self.words.into_iter().map(OcrWord::clamped).collect();
        self
    }
}

impl OcrWord {
    pub fn clamped(mut self) -> Self {
        self.x = self.x.clamp(0.0, 1.0);
        self.y = self.y.clamp(0.0, 1.0);
        self.w = self.w.clamp(0.0, 1.0 - self.x);
        self.h = self.h.clamp(0.0, 1.0 - self.y);
        self
    }
}

/// OCR 引擎选择（设置 `ocr_engine`）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OcrEngineMode {
    /// 有拓展包用拓展包，否则系统引擎（无系统引擎则无 OCR）。
    Auto,
    /// 只用系统引擎（Windows Media OCR / macOS Vision）。
    Media,
    /// 只用拓展包（模型缺失时本任务回退系统引擎）。
    Rapid,
}

impl OcrEngineMode {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "media" | "system" | "系统" => Self::Media,
            "rapid" | "pack" | "拓展包" | "高精度" => Self::Rapid,
            _ => Self::Auto,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Media => "media",
            Self::Rapid => "rapid",
        }
    }
}

/// 自动调度引擎：拓展包优先（按任务新建 session，用完即弃），
/// 失败/缺失回退系统引擎。模式切换需重启（引擎在调用方工作线程持有）。
pub struct AutoOcrEngine {
    /// 仅 `rapid` feature 下读取；默认构建用不到但保留，构造 API 三平台稳定。
    #[cfg_attr(not(feature = "rapid"), allow(dead_code))]
    mode: OcrEngineMode,
    #[cfg_attr(not(feature = "rapid"), allow(dead_code))]
    model_dir: std::path::PathBuf,
    #[cfg(windows)]
    media: Option<MediaOcrEngine>,
    /// macOS 系统引擎（Vision）。
    #[cfg(target_os = "macos")]
    media: Option<VisionOcrEngine>,
}

impl AutoOcrEngine {
    /// 在 OCR 工作线程上调用（MediaOcrEngine 与线程绑定）。
    pub fn new(mode: OcrEngineMode, model_dir: std::path::PathBuf) -> Self {
        #[cfg(windows)]
        let media = MediaOcrEngine::new();
        #[cfg(target_os = "macos")]
        let media = VisionOcrEngine::new();
        Self {
            mode,
            model_dir,
            #[cfg(any(windows, target_os = "macos"))]
            media,
        }
    }

    /// 本次任务是否走拓展包（feature + 模式 + 模型齐）。
    #[cfg_attr(not(feature = "rapid"), allow(dead_code))]
    fn use_rapid(&self) -> bool {
        #[cfg(feature = "rapid")]
        {
            matches!(self.mode, OcrEngineMode::Auto | OcrEngineMode::Rapid)
                && rapid::models_ready(&self.model_dir)
        }
        #[cfg(not(feature = "rapid"))]
        {
            false
        }
    }

    fn run_detailed(&mut self, png: &[u8]) -> OcrResult<OcrDetailed> {
        #[cfg(feature = "rapid")]
        if self.use_rapid() {
            match rapid::RapidOcrEngine::new(&self.model_dir)
                .and_then(|mut e| e.recognize_lines(png))
            {
                Ok(d) => return Ok(d),
                Err(e) => eprintln!("RapidOCR 失败，回退系统引擎: {e}"),
            }
        }
        #[cfg(any(windows, target_os = "macos"))]
        if let Some(m) = self.media.as_mut() {
            // Media 路径自带行框，保持原行为。
            return m.recognize_lines(png);
        }
        Err(OcrError::Unavailable("OCR 引擎不可用".into()))
    }
}

impl OcrEngine for AutoOcrEngine {
    fn recognize_png(&mut self, png: &[u8]) -> OcrResult<String> {
        Ok(self.run_detailed(png)?.text)
    }

    fn recognize_lines(&mut self, png: &[u8]) -> OcrResult<OcrDetailed> {
        self.run_detailed(png)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_mode_parse_and_roundtrip() {
        assert_eq!(OcrEngineMode::parse("auto"), OcrEngineMode::Auto);
        assert_eq!(OcrEngineMode::parse(""), OcrEngineMode::Auto);
        assert_eq!(OcrEngineMode::parse("未知"), OcrEngineMode::Auto);
        assert_eq!(OcrEngineMode::parse("media"), OcrEngineMode::Media);
        assert_eq!(OcrEngineMode::parse("system"), OcrEngineMode::Media);
        assert_eq!(OcrEngineMode::parse("rapid"), OcrEngineMode::Rapid);
        assert_eq!(OcrEngineMode::parse("拓展包"), OcrEngineMode::Rapid);
        assert_eq!(OcrEngineMode::Rapid.as_str(), "rapid");
    }

    /// 旧行框 JSON（无 words 字段）向前兼容：反序列化出空词表。
    #[test]
    fn legacy_line_json_without_words_parses() {
        let lines: Vec<OcrLine> =
            serde_json::from_str(r#"[{"text":"ab","x":0.0,"y":0.0,"w":1.0,"h":0.5}]"#)
                .unwrap();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].words.is_empty());
        // 新格式往返
        let back = serde_json::to_string(&lines).unwrap();
        let again: Vec<OcrLine> = serde_json::from_str(&back).unwrap();
        assert_eq!(again[0].text, "ab");
    }
}
