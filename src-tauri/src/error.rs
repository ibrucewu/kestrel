use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("无效路径: {0}")]
    InvalidPath(String),

    #[error("解析错误: {0}")]
    ParseError(String),

    #[error("目标已存在: {0}")]
    AlreadyExists(String),

    #[error("文件过大或为二进制文件: {0}")]
    UnsupportedFile(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}
