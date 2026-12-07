# Video Clip Extractor

A command-line tool that scans movie folders and extracts short backdrop clips from their videos.

## Language

**Movie folder**:
A directory named `"Movie Name (Year)"` that groups a movie's video files and its extracted backdrops.
_Avoid_: movie directory, media folder

**Clip**:
A contiguous portion of a movie, selected by start time and duration, that is a candidate for extraction.
_Avoid_: segment, excerpt

**Segment**:
A fixed-length analysis window of a movie, scored for audio intensity or motion.
_Avoid_: peak, candidate

**Backdrop**:
An encoded output file produced from a selected clip and stored in the movie folder's backdrops directory.
_Avoid_: thumbnail, preview, output clip

**Backdrops**:
The per-movie directory that holds that movie's generated backdrop files and its done marker.
_Avoid_: output directory, destination

**Done marker**:
The file inside a backdrops directory that records that the movie folder has been processed.
_Avoid_: completion file, sentinel
