// FFmpeg integration module

pub mod analysis;
pub mod command_builder;
pub mod constants;
pub mod error;
pub mod executor;
pub mod metadata;

// Re-export commonly used types
pub use analysis::{AudioSegmentSource, MotionSegmentSource};
pub use error::FFmpegError;
pub use executor::FFmpegExecutor;
pub use metadata::get_video_metadata as probe;
