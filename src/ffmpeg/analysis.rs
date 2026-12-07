// Audio and motion intensity analysis

use std::path::Path;
use std::process::Command;

use crate::selector::{Segment, SegmentSource};

use super::constants::analysis;
use super::error::FFmpegError;

/// Audio intensity analysis as a segment source.
pub struct AudioSegmentSource;

impl SegmentSource for AudioSegmentSource {
    fn segments(&self, video_path: &Path, duration: f64) -> Result<Vec<Segment>, FFmpegError> {
        analyze_audio_intensity(video_path, duration)
    }
}

/// Motion intensity analysis as a segment source.
pub struct MotionSegmentSource;

impl SegmentSource for MotionSegmentSource {
    fn segments(&self, video_path: &Path, duration: f64) -> Result<Vec<Segment>, FFmpegError> {
        analyze_motion_intensity(video_path, duration)
    }
}

/// Helper function to extract a numeric value after a label in a string
fn extract_value_after(line: &str, label: &str) -> Option<f64> {
    if let Some(pos) = line.find(label) {
        let after_label = &line[pos + label.len()..];
        let value_str: String = after_label
            .trim_start()
            .chars()
            .take_while(|c| c.is_numeric() || *c == '.' || *c == '-')
            .collect();

        value_str.parse::<f64>().ok()
    } else {
        None
    }
}

/// Groups time-series measurements into fixed-duration segments and calculates aggregate scores
fn group_measurements_into_segments<F>(
    measurements: &[(f64, f64)],
    video_duration: f64,
    analysis_duration: f64,
    segment_duration: f64,
    aggregate_fn: F,
) -> Vec<Segment>
where
    F: Fn(&[f64]) -> f64,
{
    let scale_factor = video_duration / analysis_duration;
    let num_segments = (video_duration / segment_duration).ceil() as usize;

    let mut segments = Vec::new();

    for i in 0..num_segments {
        let segment_start = i as f64 * segment_duration;
        let segment_end = ((i + 1) as f64 * segment_duration).min(video_duration);
        let segment_duration_val = segment_end - segment_start;

        let analyzed_start = segment_start / scale_factor;
        let analyzed_end = segment_end / scale_factor;

        let segment_measurements: Vec<f64> = measurements
            .iter()
            .filter(|(time, _)| *time >= analyzed_start && *time < analyzed_end)
            .map(|(_, value)| *value)
            .collect();

        if !segment_measurements.is_empty() {
            segments.push(Segment {
                start_seconds: segment_start,
                duration_seconds: segment_duration_val,
                score: aggregate_fn(&segment_measurements),
            });
        }
    }

    segments
}

/// Analyze audio intensity across the video duration
fn analyze_audio_intensity(video_path: &Path, duration: f64) -> Result<Vec<Segment>, FFmpegError> {
    let analysis_duration = duration.min(analysis::MAX_ANALYSIS_DURATION);

    let output = Command::new("ffmpeg")
        .args(["-i"])
        .arg(video_path)
        .args([
            "-t",
            &analysis_duration.to_string(),
            "-af",
            "astats=metadata=1:reset=1,ametadata=print:key=lavfi.astats.Overall.RMS_level:file=-",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|e| {
            FFmpegError::failed(
                format!("Failed to execute ffmpeg for audio analysis: {}", e),
                None,
            )
        })?;

    let stderr = String::from_utf8_lossy(&output.stderr);

    if stderr.contains("Output file #0 does not contain any stream")
        || stderr.contains("Stream specifier ':a' in filtergraph")
        || stderr.contains("does not contain any stream")
    {
        return Err(FFmpegError::NoAudioTrack);
    }

    let mut measurements: Vec<(f64, f64)> = Vec::new();
    let mut current_time = 0.0;

    for line in stderr.lines() {
        #[allow(clippy::collapsible_if)]
        if line.contains("pts_time:") {
            if let Some(time) = extract_value_after(line, "pts_time:") {
                current_time = time;
            }
        }
        #[allow(clippy::collapsible_if)]
        if line.contains("lavfi.astats.Overall.RMS_level") {
            if let Some(level) = extract_value_after(line, "lavfi.astats.Overall.RMS_level=") {
                measurements.push((current_time, level));
            }
        }
    }

    if measurements.is_empty() {
        return analyze_audio_intensity_fallback(video_path, duration);
    }

    Ok(group_measurements_into_segments(
        &measurements,
        duration,
        analysis_duration,
        analysis::SEGMENT_DURATION,
        |values| values.iter().sum::<f64>() / values.len() as f64,
    ))
}

/// Fallback audio analysis using ebur128 filter
fn analyze_audio_intensity_fallback(
    video_path: &Path,
    duration: f64,
) -> Result<Vec<Segment>, FFmpegError> {
    const MAX_ANALYSIS_DURATION: f64 = 180.0;
    let analysis_duration = duration.min(MAX_ANALYSIS_DURATION);

    let output = Command::new("ffmpeg")
        .arg("-t")
        .arg(analysis_duration.to_string())
        .arg("-i")
        .arg(video_path)
        .arg("-filter_complex")
        .arg("ebur128=peak=true")
        .arg("-f")
        .arg("null")
        .arg("-")
        .output()
        .map_err(|e| {
            FFmpegError::failed(
                format!("Failed to execute ffmpeg for audio analysis: {}", e),
                None,
            )
        })?;

    let stderr = String::from_utf8_lossy(&output.stderr);

    if stderr.contains("Output file #0 does not contain any stream")
        || stderr.contains("Stream specifier ':a' in filtergraph")
    {
        return Err(FFmpegError::NoAudioTrack);
    }

    let mut measurements: Vec<(f64, f64)> = Vec::new();

    for line in stderr.lines() {
        #[allow(clippy::collapsible_if)]
        if line.contains("Parsed_ebur128") && line.contains("t:") {
            #[allow(clippy::collapsible_if)]
            if let Some(time) = extract_value_after(line, "t:") {
                if let Some(peak) = extract_value_after(line, "FTPK:") {
                    measurements.push((time, peak));
                }
            }
        }
    }

    if measurements.is_empty() {
        return Err(FFmpegError::NoAudioTrack);
    }

    Ok(group_measurements_into_segments(
        &measurements,
        duration,
        analysis_duration,
        analysis::SEGMENT_DURATION,
        |values| values.iter().sum::<f64>() / values.len() as f64,
    ))
}

/// Analyze motion intensity using scene detection
///
/// This function samples frames at regular intervals and analyzes them for motion/action.
/// Uses a lower frame rate for faster processing while still capturing motion patterns.
fn analyze_motion_intensity(video_path: &Path, duration: f64) -> Result<Vec<Segment>, FFmpegError> {
    let analysis_duration = duration.min(analysis::MAX_ANALYSIS_DURATION);

    // Sample at 0.2 fps (1 frame every 5 seconds) for faster processing
    // Use scdet with a low threshold to capture more motion data
    let output = Command::new("ffmpeg")
        .args(["-i"])
        .arg(video_path)
        .args([
            "-t",
            &analysis_duration.to_string(),
            "-vf",
            "fps=0.2,scdet=threshold=5.0:sc_pass=1",
            "-f",
            "null",
            "-",
        ])
        .output()
        .map_err(|e| {
            FFmpegError::failed(
                format!("Failed to execute ffmpeg for motion analysis: {}", e),
                None,
            )
        })?;

    let stderr = String::from_utf8_lossy(&output.stderr);

    let mut measurements: Vec<(f64, f64)> = Vec::new();

    // Parse scdet output: look for scene change detection messages
    for line in stderr.lines() {
        if line.contains("lavfi.scd.time:")
            && let Some(time) = extract_value_after(line, "lavfi.scd.time:")
            && let Some(score) = extract_value_after(line, "lavfi.scd.score:")
        {
            measurements.push((time, score));
        }
    }

    if measurements.is_empty() {
        return Ok(Vec::new());
    }

    Ok(group_measurements_into_segments(
        &measurements,
        duration,
        analysis_duration,
        analysis::SEGMENT_DURATION,
        |values| values.iter().sum::<f64>(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_value_after_reads_decimal_and_negative() {
        assert_eq!(
            extract_value_after("pts_time:12.5", "pts_time:"),
            Some(12.5)
        );
        assert_eq!(
            extract_value_after("pts_time:-3.25 rest", "pts_time:"),
            Some(-3.25)
        );
        assert_eq!(extract_value_after("no label here", "pts_time:"), None);
    }

    #[test]
    fn group_measurements_scales_analysis_time_to_video_time() {
        let measurements = [(0.0, 10.0), (10.0, 20.0), (30.0, 40.0)];
        let segments =
            group_measurements_into_segments(&measurements, 100.0, 50.0, 50.0, |values| {
                values.iter().sum::<f64>() / values.len() as f64
            });

        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].start_seconds, 0.0);
        assert_eq!(segments[0].duration_seconds, 50.0);
        assert_eq!(segments[0].score, 15.0);
        assert_eq!(segments[1].start_seconds, 50.0);
        assert_eq!(segments[1].score, 40.0);
    }

    #[test]
    fn group_measurements_keeps_mean_and_sum_aggregations_separate() {
        let measurements = [(0.0, 10.0), (10.0, 20.0)];
        let mean = group_measurements_into_segments(&measurements, 50.0, 50.0, 50.0, |values| {
            values.iter().sum::<f64>() / values.len() as f64
        });
        let sum = group_measurements_into_segments(&measurements, 50.0, 50.0, 50.0, |values| {
            values.iter().sum::<f64>()
        });

        assert_eq!(mean[0].score, 15.0);
        assert_eq!(sum[0].score, 30.0);
    }

    #[test]
    fn group_measurements_uses_half_open_segments() {
        let segments =
            group_measurements_into_segments(&[(25.0, 5.0)], 100.0, 50.0, 50.0, |values| values[0]);

        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].start_seconds, 50.0);
    }

    #[test]
    fn group_measurements_is_empty_without_measurements() {
        let segments = group_measurements_into_segments(&[], 100.0, 100.0, 50.0, |values| {
            values.iter().sum::<f64>()
        });

        assert!(segments.is_empty());
    }
}
