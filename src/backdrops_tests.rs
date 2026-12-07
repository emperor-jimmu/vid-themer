use super::*;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_ID: AtomicUsize = AtomicUsize::new(0);

fn temp_movie() -> PathBuf {
    let movie = std::env::temp_dir().join(format!(
        "backdrops_test_{}_{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&movie);
    fs::create_dir_all(&movie).unwrap();
    movie
}

fn write_clip(movie: &Path, n: usize, bytes: &[u8]) {
    let backdrops = Backdrops::at(movie);
    backdrops.ensure_dir().unwrap();
    fs::write(backdrops.clip_path(n), bytes).unwrap();
}

#[test]
fn missing_backdrops_is_not_done_and_empty() {
    let movie = temp_movie();
    let backdrops = Backdrops::at(&movie);

    assert!(!backdrops.is_done());
    assert_eq!(backdrops.existing_clips(), 0);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn empty_backdrops_is_not_done_and_empty() {
    let movie = temp_movie();
    let backdrops = Backdrops::at(&movie);
    backdrops.ensure_dir().unwrap();

    assert!(!backdrops.is_done());
    assert_eq!(backdrops.existing_clips(), 0);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn mark_done_creates_marker_from_scratch() {
    let movie = temp_movie();
    let backdrops = Backdrops::at(&movie);

    backdrops.mark_done().unwrap();

    assert!(backdrops.is_done());
    let content = fs::read_to_string(movie.join(DIR).join(DONE_MARKER)).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&content).unwrap();
    assert!(parsed["completed_at"].is_string());

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn marker_directory_is_not_done() {
    let movie = temp_movie();
    let backdrops = Backdrops::at(&movie);
    backdrops.ensure_dir().unwrap();
    fs::create_dir(movie.join(DIR).join(DONE_MARKER)).unwrap();

    assert!(!backdrops.is_done());

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn counts_contiguous_clips() {
    let movie = temp_movie();
    write_clip(&movie, 1, b"one");
    write_clip(&movie, 2, b"two");

    assert_eq!(Backdrops::at(&movie).existing_clips(), 2);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn count_stops_at_gap() {
    let movie = temp_movie();
    write_clip(&movie, 1, b"one");
    write_clip(&movie, 3, b"three");

    assert_eq!(Backdrops::at(&movie).existing_clips(), 1);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn count_stops_at_zero_byte_clip() {
    let movie = temp_movie();
    write_clip(&movie, 1, b"one");
    write_clip(&movie, 2, b"");
    write_clip(&movie, 3, b"three");

    assert_eq!(Backdrops::at(&movie).existing_clips(), 1);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn count_stops_at_non_file_clip() {
    let movie = temp_movie();
    write_clip(&movie, 1, b"one");
    fs::create_dir(Backdrops::at(&movie).clip_path(2)).unwrap();
    write_clip(&movie, 3, b"three");

    assert_eq!(Backdrops::at(&movie).existing_clips(), 1);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn count_is_not_capped_at_four() {
    let movie = temp_movie();
    for n in 1..=6 {
        write_clip(&movie, n, b"clip");
    }

    assert_eq!(Backdrops::at(&movie).existing_clips(), 6);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn clip_path_is_one_based() {
    let movie = temp_movie();
    let expected = movie.join(DIR).join("backdrop1.mp4");

    assert_eq!(Backdrops::at(&movie).clip_path(1), expected);

    let _ = fs::remove_dir_all(&movie);
}

#[test]
fn ensure_dir_is_idempotent() {
    let movie = temp_movie();
    let backdrops = Backdrops::at(&movie);

    backdrops.ensure_dir().unwrap();
    backdrops.ensure_dir().unwrap();

    assert!(movie.join(DIR).is_dir());

    let _ = fs::remove_dir_all(&movie);
}
