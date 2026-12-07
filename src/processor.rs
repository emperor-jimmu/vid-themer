// Video processing pipeline coordination

use crate::backdrops::Backdrops;
use crate::ffmpeg::{FFmpegExecutor, probe};
use crate::scanner::VideoFile;
use crate::selector::ClipSelector;
use std::path::PathBuf;

pub struct VideoProcessor {
    selector: ClipSelector,
    ffmpeg: FFmpegExecutor,
    clip_count: u8,
    force: bool,
}

impl VideoProcessor {
    pub fn new(
        selector: ClipSelector,
        ffmpeg: FFmpegExecutor,
        clip_count: u8,
        force: bool,
    ) -> Self {
        Self {
            selector,
            ffmpeg,
            clip_count,
            force,
        }
    }

    pub fn process_video<F>(&self, video: &VideoFile, mut progress_callback: F) -> ProcessOutcome
    where
        F: FnMut(usize, usize, &str),
    {
        let backdrops = Backdrops::at(&video.parent_dir);
        let existing_clip_count = if self.force {
            0
        } else {
            backdrops.existing_clips()
        };

        if existing_clip_count >= self.clip_count as usize {
            if let Err(e) = backdrops.mark_done() {
                eprintln!(
                    "Warning: Failed to write done marker for {}: {}",
                    video.path.display(),
                    e
                );
            }
            return ProcessOutcome::Skipped;
        }

        let clips_to_generate = self.clip_count as usize - existing_clip_count;

        let metadata = match probe(&video.path) {
            Ok(metadata) => metadata,
            Err(e) => {
                let error_message = match &e {
                    crate::ffmpeg::FFmpegError::CorruptedFile { .. } => {
                        format!("Skipping corrupted or incomplete video file: {}", e)
                    }
                    _ => format!("Failed to get video duration: {}", e),
                };
                return ProcessOutcome::Failed {
                    video_path: video.path.clone(),
                    error_message,
                    ffmpeg_stderr: e.stderr().map(|s| s.to_string()),
                    clips_generated: 0,
                    output_path: None,
                };
            }
        };

        let time_ranges = self
            .selector
            .select(&video.path, metadata.duration, clips_to_generate);
        if time_ranges.is_empty() {
            return ProcessOutcome::Failed {
                video_path: video.path.clone(),
                error_message: format!(
                    "No valid clips could be selected (requested: {} clips)",
                    clips_to_generate
                ),
                ffmpeg_stderr: None,
                clips_generated: 0,
                output_path: None,
            };
        }

        if time_ranges.len() < clips_to_generate {
            eprintln!(
                "Warning: Only generated {} of {} requested clips for {}",
                time_ranges.len(),
                clips_to_generate,
                video.path.display()
            );
        }

        if let Err(e) = backdrops.ensure_dir() {
            return ProcessOutcome::Failed {
                video_path: video.path.clone(),
                error_message: format!(
                    "Failed to create output directory for {}: {}",
                    video.path.display(),
                    e
                ),
                ffmpeg_stderr: None,
                clips_generated: 0,
                output_path: None,
            };
        }

        let total_clips = time_ranges.len();

        for (index, time_range) in time_ranges.iter().enumerate() {
            let clip_num = existing_clip_count + index + 1;
            let output_path = backdrops.clip_path(clip_num);
            let output_filename = output_path
                .file_name()
                .map(|name| name.to_string_lossy())
                .unwrap_or_default();

            if let Err(e) =
                self.ffmpeg
                    .extract_clip(&video.path, time_range, &output_path, &metadata)
            {
                return ProcessOutcome::Failed {
                    video_path: video.path.clone(),
                    error_message: format!(
                        "Failed to extract clip {} of {} (backdrop{}.mp4): {}",
                        index + 1,
                        time_ranges.len(),
                        clip_num,
                        e
                    ),
                    ffmpeg_stderr: e.stderr().map(|s| s.to_string()),
                    clips_generated: index,
                    output_path: Some(output_path),
                };
            }

            progress_callback(index + 1, total_clips, &output_filename);
        }

        if let Err(e) = backdrops.mark_done() {
            eprintln!(
                "Warning: Failed to write done marker for {}: {}",
                video.path.display(),
                e
            );
        }

        ProcessOutcome::Extracted
    }
}

#[derive(Debug)]
pub enum ProcessOutcome {
    Skipped,
    Extracted,
    Failed {
        video_path: PathBuf,
        error_message: String,
        ffmpeg_stderr: Option<String>,
        clips_generated: usize,
        output_path: Option<PathBuf>,
    },
}
