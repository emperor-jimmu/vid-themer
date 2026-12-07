// Backdrops directory state and layout

use std::io;
use std::path::{Path, PathBuf};

/// Name of the output directory inside a movie folder.
pub const DIR: &str = "backdrops";
const DONE_MARKER: &str = "done.ext";

/// The backdrops directory of one movie folder.
pub struct Backdrops<'a> {
    movie_folder: &'a Path,
}

impl<'a> Backdrops<'a> {
    pub fn at(movie_folder: &'a Path) -> Self {
        Self { movie_folder }
    }

    fn dir(&self) -> PathBuf {
        self.movie_folder.join(DIR)
    }

    /// True when the done marker exists as a file.
    pub fn is_done(&self) -> bool {
        self.dir().join(DONE_MARKER).is_file()
    }

    /// Number of contiguous valid clips from backdrop1: stops at the first
    /// missing, non-file, or 0-byte file. No upper cap.
    pub fn existing_clips(&self) -> usize {
        let dir = self.dir();
        let mut count = 0;
        loop {
            let path = dir.join(format!("backdrop{}.mp4", count + 1));
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() && metadata.len() > 0 => count += 1,
                _ => break,
            }
        }
        count
    }

    /// 1-based output path: <movie>/backdrops/backdrop{n}.mp4
    pub fn clip_path(&self, n: usize) -> PathBuf {
        self.dir().join(format!("backdrop{}.mp4", n))
    }

    /// Idempotently creates <movie>/backdrops/.
    pub fn ensure_dir(&self) -> io::Result<()> {
        std::fs::create_dir_all(self.dir())
    }

    /// Idempotently ensures the directory exists, then writes done.ext with the current timestamp.
    pub fn mark_done(&self) -> io::Result<()> {
        let now = chrono::Local::now();
        let content = format!(
            "{{\n  \"completed_at\": \"{}\"\n}}\n",
            now.format("%Y-%m-%dT%H:%M:%S%:z")
        );
        let dir = self.dir();
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join(DONE_MARKER), content)
    }
}

#[cfg(test)]
#[path = "backdrops_tests.rs"]
mod tests;
