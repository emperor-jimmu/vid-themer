// Failure logging for debugging

use crate::processor::ProcessOutcome;
use chrono::Local;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct FailureLogger {
    log_path: PathBuf,
}

impl FailureLogger {
    /// Create a new failure logger with a timestamped log file in the current working directory
    pub fn new() -> std::io::Result<Self> {
        // Get current working directory (where the executable is running from)
        let current_dir = std::env::current_dir()?;

        // Generate timestamp for log filename using local time zone (format: YYYY-MM-DD-HH-MM-SS-micros.log)
        let now = Local::now();
        let timestamp = now.format("%Y-%m-%d-%H-%M-%S-%f.log").to_string();

        let log_path = current_dir.join(timestamp);

        // Create or truncate the log file
        let mut file = File::create(&log_path)?;
        writeln!(file, "Video Clip Extractor - Failure Log")?;
        writeln!(file, "====================================")?;
        writeln!(file)?;

        Ok(Self { log_path })
    }

    /// Log a failed processing result with detailed error information
    pub fn log_failure(&self, outcome: &ProcessOutcome) {
        if let Err(e) = self.write_failure(outcome) {
            eprintln!("Warning: Failed to write to log file: {}", e);
        }
    }

    fn write_failure(&self, outcome: &ProcessOutcome) -> std::io::Result<()> {
        let ProcessOutcome::Failed {
            video_path,
            error_message,
            ffmpeg_stderr,
            clips_generated,
            output_path,
        } = outcome
        else {
            return Ok(());
        };

        let mut file = OpenOptions::new().append(true).open(&self.log_path)?;

        writeln!(file, "----------------------------------------")?;
        writeln!(file, "FAILURE: {}", video_path.display())?;
        writeln!(file, "----------------------------------------")?;

        writeln!(file, "Error: {}", error_message)?;

        // Include clip generation information for multi-clip failures
        writeln!(file, "Clips Generated: {}", clips_generated)?;

        if let Some(path) = output_path {
            writeln!(file, "Output Path: {}", path.display())?;
        }

        if let Some(stderr) = ffmpeg_stderr {
            writeln!(file)?;
            writeln!(file, "FFmpeg Error Output:")?;
            writeln!(file, "{}", stderr)?;
        }

        writeln!(file)?;

        Ok(())
    }

    /// Get the path to the log file
    pub fn log_path(&self) -> &Path {
        &self.log_path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn test_logger_creation() {
        let temp_dir = std::env::temp_dir().join(format!("logger_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        let logger = FailureLogger::new();
        assert!(logger.is_ok());

        let logger = logger.unwrap();
        assert!(logger.log_path().exists());
        assert!(logger.log_path().is_file());

        // Clean up
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_log_failure() {
        let temp_dir =
            std::env::temp_dir().join(format!("logger_failure_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        // Sleep briefly to ensure unique timestamp
        std::thread::sleep(std::time::Duration::from_millis(10));

        let logger = FailureLogger::new().unwrap();

        // Use a realistic path that will work on all platforms
        let video_path = temp_dir.join("test").join("video.mp4");
        let output_path = temp_dir.join("test").join("backdrops").join("backdrop.mp4");

        let outcome = ProcessOutcome::Failed {
            video_path: video_path.clone(),
            error_message: "Test error".to_string(),
            ffmpeg_stderr: Some("FFmpeg stderr output".to_string()),
            clips_generated: 0,
            output_path: Some(output_path),
        };

        logger.log_failure(&outcome);

        // Verify log file contains the failure
        let log_content = fs::read_to_string(logger.log_path()).unwrap();
        // Check for the full video path (platform-agnostic)
        let video_path_str = video_path.display().to_string();
        assert!(
            log_content.contains(&video_path_str) || log_content.contains("video.mp4"),
            "Log should contain video path or filename. Expected path: {}, Got log content:\n{}",
            video_path_str,
            log_content
        );
        assert!(log_content.contains("FAILURE:"));
        assert!(log_content.contains("Test error"));
        assert!(log_content.contains("FFmpeg stderr output"));
        assert!(log_content.contains("Clips Generated: 0"));

        // Clean up
        let _ = fs::remove_dir_all(&temp_dir);
        // Clean up the log file created in current directory
        let _ = fs::remove_file(logger.log_path());
    }

    #[test]
    fn test_log_failure_with_multiple_clips() {
        let temp_dir =
            std::env::temp_dir().join(format!("logger_multi_clip_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&temp_dir);
        fs::create_dir_all(&temp_dir).unwrap();

        // Sleep briefly to ensure unique timestamp
        std::thread::sleep(std::time::Duration::from_millis(20));

        let logger = FailureLogger::new().unwrap();

        // Use realistic paths
        let video_path = temp_dir.join("test").join("video.mp4");
        let output_path = temp_dir
            .join("test")
            .join("backdrops")
            .join("backdrop2.mp4");

        let outcome = ProcessOutcome::Failed {
            video_path: video_path.clone(),
            error_message: "Failed to extract clip 2 of 3".to_string(),
            ffmpeg_stderr: None,
            clips_generated: 1,
            output_path: Some(output_path),
        };

        logger.log_failure(&outcome);

        // Verify log file contains the multi-clip failure information
        let log_content = fs::read_to_string(logger.log_path()).unwrap();
        let video_path_str = video_path.display().to_string();
        assert!(
            log_content.contains(&video_path_str) || log_content.contains("video.mp4"),
            "Log should contain video path or filename. Expected path: {}, Got log content:\n{}",
            video_path_str,
            log_content
        );
        assert!(
            log_content.contains("FAILURE:"),
            "Log content:\n{}",
            log_content
        );
        assert!(
            log_content.contains("Failed to extract clip 2 of 3"),
            "Log content:\n{}",
            log_content
        );
        assert!(
            log_content.contains("Clips Generated: 1"),
            "Log content:\n{}",
            log_content
        );

        // Clean up
        let _ = fs::remove_dir_all(&temp_dir);
        // Clean up the log file created in current directory
        let _ = fs::remove_file(logger.log_path());
    }
}
