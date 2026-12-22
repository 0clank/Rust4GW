//! What can go wrong with the memory of the game.

/// Becomes [`gw_core::Error`] on the way to the bots, see the conversion below.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MemoryError {
    #[error("could not read {size} bytes at {address:#010x}")]
    Read { address: u32, size: usize },
    #[error("could not write {size} bytes at {address:#010x}")]
    Write { address: u32, size: usize },
    #[error("the pointer at {address:#010x} is empty")]
    NullPointer { address: u32 },
    /// Names the pattern, so that a game update can be told from a mistake.
    #[error("pattern not found: {0}")]
    PatternNotFound(String),
    #[error("the AutoIt version has modified this client: restart the game first")]
    ModifiedByAutoIt,
    #[error("the game client was closed")]
    ProcessClosed,
    #[error("{0}")]
    Other(String),
}

impl From<MemoryError> for gw_core::Error {
    fn from(error: MemoryError) -> Self {
        match error {
            MemoryError::ProcessClosed => Self::GameClosed,
            MemoryError::Read { .. } | MemoryError::NullPointer { .. } => {
                Self::Unreadable(format!("the memory of the game: {error}"))
            }
            other => Self::Failed(other.to_string()),
        }
    }
}
