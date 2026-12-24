use std::path::PathBuf;
use thiserror::Error;

/// 核心库统一错误类型（所有对外提示均使用清晰中文）。
#[derive(Debug, Error)]
pub enum AtlasError {
    #[error("无法读取文件 {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("存档文件过小或已截断：实际 {actual} 字节，至少需要 {expected} 字节")]
    SaveTooShort { actual: usize, expected: usize },

    #[error("不支持的存档格式或文件头：{header:?}（期望 ISAACNGSAVE06R~10R）")]
    UnsupportedSaveHeader { header: String },

    #[error("存档校验失败：文件内校验和 0x{expected:08X} 与计算值 0x{actual:08X} 不一致，请重新选择或刷新存档")]
    ChecksumMismatch { expected: u32, actual: u32 },

    #[error("存档 Chunk {chunk_type} 解析越界：偏移 0x{offset:X}，需要 {needed} 字节，剩余 {remaining} 字节")]
    ChunkOutOfBounds {
        chunk_type: u32,
        offset: usize,
        needed: usize,
        remaining: usize,
    },

    #[error("资料库 JSON 解析失败：{0}")]
    CatalogJson(#[from] serde_json::Error),

    #[error("资料库更新校验未通过：{reasons}")]
    CatalogValidationFailed { reasons: String },

    #[error("上次选中的存档文件已失效（{path}），请重新选择，工具不会自动切换到其他玩家存档")]
    LastSelectionMissing { path: PathBuf },

    #[error("XML 资源解析失败 ({path})：{message}")]
    XmlParse { path: PathBuf, message: String },

    #[error("其他错误：{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, AtlasError>;
