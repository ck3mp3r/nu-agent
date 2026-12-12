use std::path::PathBuf;

#[derive(Debug)]
pub enum TomlConfigError {
    InvalidApiKey(String),
    CmdHelper(String),
    Paths(String),
    NotFound(PathBuf),
    Parse(toml::de::Error),
    Io(std::io::Error),
}

impl std::fmt::Display for TomlConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidApiKey(message) => write!(f, "{message}"),
            Self::CmdHelper(message) => write!(f, "{message}"),
            Self::Paths(message) => write!(f, "{message}"),
            Self::NotFound(p) => write!(f, "config not found at {}", p.display()),
            Self::Parse(e) => write!(f, "failed to parse config.toml: {e}"),
            Self::Io(e) => write!(f, "IO error reading config.toml: {e}"),
        }
    }
}

impl std::error::Error for TomlConfigError {}
