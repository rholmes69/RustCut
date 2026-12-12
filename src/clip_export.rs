//! Export what sits under one clip, to take a shot into another tool (e.g. a
//! singing-avatar service) and bring the result back with "Replace clip":
//! - the timeline's audio mix over the clip's span (the song exactly as it plays there);
//! - a still of the clip: either clean (straight from its source file, full size, no
//!   titles or effects) or as shown (the finished frame with every track and title).

use crate::export;
use crate::media::ffmpeg;
use crate::model::{Clip, Id, MediaKind, Project, MIN_CLIP_LEN};
use anyhow::{anyhow, bail, Context, Result};
use std::path::Path;
use std::process::Stdio;

/// How the still is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameMode {
    /// The clip's own source frame at full resolution, no titles, grades or effects.
    Clean,
    /// The finished frame at that time, exactly as it exports.
    Shown,
}

/// The time to take a still from: the playhead when it is over the clip, else the clip's first frame.
pub fn frame_time(clip: &Clip, playhead: f64) -> f64 {
    if clip.is_active(playhead) {
        playhead
    } else {
        clip.start
    }
}

/// The project cut down to `[lo, hi)` and moved to start at zero. Clips are split, not
/// re-timed, so volumes, fades and keyframes inside the window stay exact.
pub fn crop(project: &Project, lo: f64, hi: f64) -> Project {
    let mut p = project.clone();
    let ids: Vec<Id> = p
        .tracks
        .iter()
        .flat_map(|t| t.clips.iter().map(|c| c.id))
        .collect();
    for id in ids {
        let Some(c) = p.clip(id).cloned() else {
            continue;
        };
        if c.end() <= lo + 1e-6 || c.start >= hi - 1e-6 {
            p.remove_clip(id);
            continue;
        }
        let mut keep = id;
        if c.start < lo {
            if let Some(right) = p.split_clip(id, lo) {
                p.remove_clip(id);
                keep = right;
            }
        }
        if p.clip(keep).is_some_and(|c| c.end() > hi) {
            if let Some(right) = p.split_clip(keep, hi) {
                p.remove_clip(right);
            }
        }
    }
    for c in p.tracks.iter_mut().flat_map(|t| t.clips.iter_mut()) {
        c.start -= lo;
        // A split refused right at an edge (within MIN_CLIP_LEN): trim the overhang by hand.
        if c.start < 0.0 {
            let d = -c.start;
            c.source_in += d * c.speed;
            c.duration -= d;
            c.start = 0.0;
        }
        let len = hi - lo;
        if c.end() > len {
            c.duration = (len - c.start).max(MIN_CLIP_LEN);
        }
        if c.start < 1e-6 {
            c.transition_in = None;
        }
    }
    p
}

fn audio_codec(out: &Path) -> &'static [&'static str] {
    match out
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("wav") => &["-c:a", "pcm_s16le", "-ar", "48000"],
        Some("m4a" | "aac") => &["-c:a", "aac", "-b:a", "256k", "-ar", "48000"],
        _ => &["-c:a", "libmp3lame", "-b:a", "320k", "-ar", "44100"],
    }
}

/// HeyGen won't take audio shorter than this.
pub const HEYGEN_MIN_SECONDS: f64 = 10.0;

/// The stretch of timeline an audio export covers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioSpan {
    /// Timeline time the audio starts at.
    pub start: f64,
    pub seconds: f64,
    /// How far before the clip the audio starts (0 unless the clip is near the end of the
    /// timeline): trim this much off the front of a video made from it.
    pub lead_in: f64,
}

/// The span for a clip's audio when it must last at least `min_seconds`: from the clip's
/// first frame, so a video made from it lines up with the clip; extended past the clip's
/// end when it is shorter, and moved earlier only when the timeline ends too soon.
pub fn audio_span(clip: &Clip, timeline_end: f64, min_seconds: f64) -> AudioSpan {
    let len = clip.duration.max(min_seconds.max(0.0));
    let end = timeline_end.max(clip.end());
    let start = if clip.start + len > end {
        (end - len).max(0.0)
    } else {
        clip.start
    };
    let seconds = len.min(end - start);
    AudioSpan {
        start,
        seconds,
        lead_in: clip.start - start,
    }
}

/// Writes the timeline's audio mix from the clip's start for at least `min_seconds`
/// (0 = the clip's own length), as `.mp3`, `.wav` or `.m4a`. Returns what it covers.
pub fn export_audio(
    project: &Project,
    clip_id: Id,
    min_seconds: f64,
    out: &Path,
) -> Result<AudioSpan> {
    let c = project
        .clip(clip_id)
        .ok_or_else(|| anyhow!("that clip no longer exists"))?;
    let span = audio_span(c, project.duration(), min_seconds);
    let (lo, len) = (span.start, span.seconds);
    let hi = lo + len;
    let mut snap = crop(project, lo, hi);
    // A measured master gain is a fixed gain + limiter, so the clip's audio matches the
    // full export. The single-pass `loudnorm` fallback is dynamic: on a few seconds it
    // lands at a different level than on the whole song, and it ends the file ~0.07 s
    // early. Export the mix at its own level instead.
    if snap.audio.master_gain_db.is_none() {
        snap.audio.loudness = None;
    }
    let audible = snap.tracks.iter().flat_map(|t| &t.clips).any(|c| {
        c.volume > 0.001
            && c.media_id()
                .and_then(|m| snap.media(m))
                .is_some_and(|m| m.has_sound())
    });
    if !audible {
        bail!("there is no audio under this clip (every clip there is silent or muted)");
    }
    let work = ffmpeg::work_dir("clip-audio")?;
    let result = (|| -> Result<AudioSpan> {
        let g = export::build_graph(&snap, 360, snap.fps, &work, Some(len), false, true)?;
        let label = g.audio_label.context("no audio under this clip")?;
        let o = ffmpeg::command(&ffmpeg::ffmpeg_bin())
            .args(["-hide_banner", "-loglevel", "error", "-y"])
            .args(&g.inputs)
            .args(export::filter_complex_args(g.filter, &work)?)
            .args([
                "-map",
                &format!("[{label}]"),
                "-t",
                &format!("{len:.4}"),
                "-ac",
                "2",
            ])
            .args(audio_codec(out))
            .arg(out)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .context("could not start ffmpeg")?;
        if !o.status.success() || !out.is_file() {
            bail!(
                "FFmpeg could not write the audio: {}",
                String::from_utf8_lossy(&o.stderr).trim()
            );
        }
        Ok(span)
    })();
    let _ = std::fs::remove_dir_all(&work);
    result
}

/// Writes a still of the clip at timeline time `t` (`.png` or `.jpg`).
pub fn export_frame(
    project: &Project,
    clip_id: Id,
    t: f64,
    mode: FrameMode,
    out: &Path,
) -> Result<()> {
    let c = project
        .clip(clip_id)
        .ok_or_else(|| anyhow!("that clip no longer exists"))?;
    let t = t.clamp(c.start, (c.end() - 0.001).max(c.start));
    match mode {
        FrameMode::Shown => {
            let png = export::render_frame_png(project, t, 1080)?;
            if out
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("png"))
            {
                std::fs::write(out, png)?;
            } else {
                // Re-encode the PNG to the extension's format.
                let tmp = ffmpeg::work_dir("clip-frame")?.join("frame.png");
                std::fs::write(&tmp, png)?;
                let r = still(&tmp, None, out);
                let _ = std::fs::remove_dir_all(tmp.parent().unwrap_or(&tmp));
                r?;
            }
        }
        FrameMode::Clean => {
            let m = c
                .media_id()
                .and_then(|m| project.media(m))
                .ok_or_else(|| anyhow!("pick a video or image clip"))?;
            match m.kind {
                MediaKind::Video => still(&m.path, Some(c.source_time(t)), out)?,
                MediaKind::Image => still(&m.path, None, out)?,
                _ => bail!("pick a video or image clip"),
            }
        }
    }
    if !out.is_file() {
        bail!("the still was not written");
    }
    Ok(())
}

fn still(src: &Path, at: Option<f64>, out: &Path) -> Result<()> {
    let mut cmd = ffmpeg::command(&ffmpeg::ffmpeg_bin());
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
    if let Some(at) = at {
        cmd.args(["-ss", &format!("{:.4}", at.max(0.0))]);
    }
    cmd.arg("-i")
        .arg(src)
        .args(["-frames:v", "1", "-update", "1"]);
    if out
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("jpg") || e.eq_ignore_ascii_case("jpeg"))
    {
        cmd.args(["-q:v", "2"]);
    }
    let o = cmd
        .arg(out)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .context("could not start ffmpeg")?;
    if !o.status.success() {
        bail!(
            "FFmpeg could not take the still: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        );
    }
    Ok(())
}

/// What to cut from a video clip's source: where to start, how many source seconds,
/// and the speed filters (empty at 1×).
#[derive(Clone, Debug, PartialEq)]
pub struct Segment {
    pub from: f64,
    pub source_seconds: f64,
    pub video_filter: Option<String>,
    pub audio_filter: Option<String>,
}

/// The clip's span of its source at its speed, clamped to the media's length.
pub fn segment(clip: &Clip, media_duration: f64) -> Segment {
    let speed = if clip.speed > 0.0 { clip.speed } else { 1.0 };
    let from = clip.source_in.max(0.0);
    let mut source_seconds = clip.duration * speed;
    if media_duration > 0.0 {
        source_seconds = source_seconds.min((media_duration - from).max(MIN_CLIP_LEN));
    }
    let at_1x = (speed - 1.0).abs() < 1e-6;
    Segment {
        from,
        source_seconds,
        video_filter: (!at_1x).then(|| format!("setpts=(PTS-STARTPTS)/{speed:.6}")),
        audio_filter: (!at_1x).then(|| atempo_chain(speed)),
    }
}

/// `atempo` only takes 0.5–2.0 per stage, so chain stages for other speeds.
fn atempo_chain(speed: f64) -> String {
    let mut left = speed;
    let mut parts = Vec::new();
    while left > 2.0 {
        parts.push("atempo=2.0".to_string());
        left /= 2.0;
    }
    while left < 0.5 {
        parts.push("atempo=0.5".to_string());
        left /= 0.5;
    }
    parts.push(format!("atempo={left:.6}"));
    parts.join(",")
}

/// Saves a video clip's own footage (its trimmed span of the source, at the clip's
/// speed, without titles or effects) as a new MP4, to add to the media library.
pub fn export_segment(project: &Project, clip_id: Id, out: &Path) -> Result<()> {
    let c = project
        .clip(clip_id)
        .ok_or_else(|| anyhow!("that clip no longer exists"))?;
    let m = c
        .media_id()
        .and_then(|m| project.media(m))
        .filter(|m| m.kind == MediaKind::Video)
        .ok_or_else(|| anyhow!("pick a video clip"))?;
    let seg = segment(c, m.duration);
    let mut cmd = ffmpeg::command(&ffmpeg::ffmpeg_bin());
    cmd.args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(["-ss", &format!("{:.4}", seg.from)])
        .args(["-t", &format!("{:.4}", seg.source_seconds)])
        .arg("-i")
        .arg(&m.path);
    if let Some(vf) = &seg.video_filter {
        cmd.args(["-vf", vf]);
    }
    cmd.args(["-map", "0:v:0", "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"]);
    if m.has_audio {
        cmd.args(["-map", "0:a:0?"]);
        if let Some(af) = &seg.audio_filter {
            cmd.args(["-af", af]);
        }
        cmd.args(["-c:a", "aac", "-b:a", "192k"]);
    } else {
        cmd.arg("-an");
    }
    let o = cmd
        .args(["-movflags", "+faststart"])
        .arg(out)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .context("could not start ffmpeg")?;
    if !o.status.success() || !out.is_file() {
        bail!(
            "FFmpeg could not save the clip: {}",
            String::from_utf8_lossy(&o.stderr).trim()
        );
    }
    Ok(())
}

/// A file-name stem like "Post LA Remix 1m02.5-1m08.0" for the clip's exports.
pub fn file_stem(project_name: &str, clip: &Clip) -> String {
    let ts = |t: f64| format!("{}m{:04.1}", (t / 60.0).floor() as u32, t % 60.0);
    let name = if project_name.trim().is_empty() {
        "clip"
    } else {
        project_name.trim()
    };
    format!("{name} {}-{}", ts(clip.start), ts(clip.end()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MediaItem;
    use std::path::PathBuf;

    fn media(p: &mut Project, path: PathBuf, kind: MediaKind, dur: f64, audio: bool) -> Id {
        p.add_media(MediaItem {
            id: 0,
            name: "x".into(),
            path,
            kind,
            duration: dur,
            width: 320,
            height: 180,
            fps: 24.0,
            has_audio: audio,
        })
    }

    /// A video clip at 2–5 s over a song clip at 0–10 s.
    fn project() -> (Project, Id, Id) {
        let mut p = Project::default();
        let v = media(&mut p, "v.mp4".into(), MediaKind::Video, 20.0, false);
        let a = media(&mut p, "song.mp3".into(), MediaKind::Audio, 60.0, true);
        let mut vc = p.new_media_clip(v, 2.0).unwrap();
        vc.duration = 3.0;
        vc.source_in = 1.0;
        let vid = vc.id;
        p.place_clip(vc, None);
        let mut ac = p.new_media_clip(a, 0.0).unwrap();
        ac.duration = 10.0;
        ac.source_in = 30.0;
        let aid = ac.id;
        p.place_clip(ac, None);
        (p, vid, aid)
    }

    #[test]
    fn segment_takes_the_clip_span_at_its_speed() {
        let (p, vid, _) = project();
        let c = p.clip(vid).unwrap().clone();
        let s = segment(&c, 20.0);
        assert_eq!((s.from, s.source_seconds), (1.0, 3.0));
        assert!(s.video_filter.is_none() && s.audio_filter.is_none());

        let mut fast = c.clone();
        fast.speed = 2.5;
        let s = segment(&fast, 20.0);
        assert!((s.source_seconds - 7.5).abs() < 1e-9);
        assert_eq!(s.video_filter.as_deref(), Some("setpts=(PTS-STARTPTS)/2.500000"));
        assert_eq!(s.audio_filter.as_deref(), Some("atempo=2.0,atempo=1.250000"));

        let mut slow = c.clone();
        slow.speed = 0.25;
        assert_eq!(segment(&slow, 20.0).audio_filter.as_deref(), Some("atempo=0.5,atempo=0.500000"));

        // Never reads past the end of the source.
        let mut late = c;
        late.source_in = 18.5;
        assert!((segment(&late, 20.0).source_seconds - 1.5).abs() < 1e-9);
    }

    #[test]
    fn export_segment_writes_the_clip_at_its_speed() {
        let dir = ffmpeg::work_dir("segment-test").unwrap();
        let src = dir.join("src.mp4");
        let made = ffmpeg::command(&ffmpeg::ffmpeg_bin())
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=160x90:rate=24:duration=10", "-f", "lavfi", "-i", "sine=frequency=440:duration=10", "-shortest", "-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"])
            .arg(&src)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            eprintln!("ffmpeg not available; skipping");
            return;
        }
        let mut p = Project::default();
        let m = media(&mut p, src, MediaKind::Video, 10.0, true);
        let mut c = p.new_media_clip(m, 0.0).unwrap();
        c.source_in = 2.0;
        c.speed = 2.0;
        c.duration = 2.0; // 4 s of source played in 2 s
        let id = c.id;
        p.place_clip(c, None);
        let out = dir.join("out.mp4");
        export_segment(&p, id, &out).unwrap();
        let info = ffmpeg::probe(&out).unwrap();
        assert!((info.duration - 2.0).abs() < 0.15, "duration {}", info.duration);
        assert!(info.has_audio);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn crop_keeps_the_span_and_moves_it_to_zero() {
        let (p, vid, _) = project();
        let c = crop(&p, 2.0, 5.0);
        let clips: Vec<&Clip> = c.tracks.iter().flat_map(|t| &t.clips).collect();
        assert_eq!(clips.len(), 2);
        let song = clips
            .iter()
            .find(|c| c.media_id() != p.clip(vid).unwrap().media_id())
            .unwrap();
        assert!((song.start).abs() < 1e-9);
        assert!((song.duration - 3.0).abs() < 1e-9);
        // The song is read from 30 + 2 = 32 s of its file.
        assert!((song.source_in - 32.0).abs() < 1e-9);
        let shot = clips
            .iter()
            .find(|c| c.media_id() == p.clip(vid).unwrap().media_id())
            .unwrap();
        assert!(
            (shot.start).abs() < 1e-9
                && (shot.duration - 3.0).abs() < 1e-9
                && (shot.source_in - 1.0).abs() < 1e-9
        );
    }

    #[test]
    fn frame_time_uses_the_playhead_only_over_the_clip() {
        let (p, vid, _) = project();
        let c = p.clip(vid).unwrap();
        assert_eq!(frame_time(c, 3.5), 3.5);
        assert_eq!(frame_time(c, 8.0), 2.0);
    }

    #[test]
    fn stem_names_the_span() {
        let (p, vid, _) = project();
        assert_eq!(
            file_stem("Post", p.clip(vid).unwrap()),
            "Post 0m02.0-0m05.0"
        );
    }

    #[test]
    fn audio_span_starts_at_the_clip_and_runs_on() {
        let (p, vid, _) = project();
        let c = p.clip(vid).unwrap(); // 2–5 s
                                      // The clip's own length.
        assert_eq!(
            audio_span(c, 30.0, 0.0),
            AudioSpan {
                start: 2.0,
                seconds: 3.0,
                lead_in: 0.0
            }
        );
        // HeyGen's 10 s: from the clip's start, on past its end.
        assert_eq!(
            audio_span(c, 30.0, HEYGEN_MIN_SECONDS),
            AudioSpan {
                start: 2.0,
                seconds: 10.0,
                lead_in: 0.0
            }
        );
        // A minimum below the clip's length never cuts the clip short.
        assert_eq!(audio_span(c, 30.0, 1.0).seconds, 3.0);
        // The timeline ends at 8 s: start 2 s earlier, and say so.
        assert_eq!(
            audio_span(c, 8.0, 10.0),
            AudioSpan {
                start: 0.0,
                seconds: 8.0,
                lead_in: 2.0
            }
        );
        assert_eq!(
            audio_span(c, 11.0, 10.0),
            AudioSpan {
                start: 1.0,
                seconds: 10.0,
                lead_in: 1.0
            }
        );
    }

    /// Real FFmpeg: a 440 Hz song and a coloured video; the audio comes out the clip's
    /// length and the clean still the source's full size.
    #[test]
    fn exports_audio_and_stills() {
        if !ffmpeg::is_available() {
            return;
        }
        let dir =
            std::env::temp_dir().join(format!("rustcut-test-clipexport-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let gen = |args: &[&str], out: &Path| {
            assert!(ffmpeg::command(&ffmpeg::ffmpeg_bin())
                .args(["-hide_banner", "-loglevel", "error", "-y"])
                .args(args)
                .arg(out)
                .status()
                .unwrap()
                .success());
        };
        let (vpath, apath) = (dir.join("v.mp4"), dir.join("song.wav"));
        gen(
            &[
                "-f",
                "lavfi",
                "-i",
                "color=c=red:s=640x360:r=24:d=20",
                "-c:v",
                "libx264",
                "-pix_fmt",
                "yuv420p",
            ],
            &vpath,
        );
        gen(
            &["-f", "lavfi", "-i", "sine=frequency=440:duration=60"],
            &apath,
        );
        let (mut p, vid, aid) = project();
        let vm = p.clip(vid).unwrap().media_id().unwrap();
        let am = p.clip(aid).unwrap().media_id().unwrap();
        for (m, path, w, h) in [(vm, vpath, 640, 360), (am, apath, 0, 0)] {
            let item = p.media.iter_mut().find(|x| x.id == m).unwrap();
            item.path = path;
            item.width = w;
            item.height = h;
        }
        // Single-pass loudness on (as in Post LA Remix): the file must still be full length.
        p.audio.loudness = Some(-14.0);
        let audio = dir.join("a.wav");
        let span = export_audio(&p, vid, 0.0, &audio).unwrap();
        assert!((span.seconds - 3.0).abs() < 1e-9);
        let info = ffmpeg::probe(&audio).unwrap();
        assert!(
            (info.duration - 3.0).abs() < 0.05,
            "audio is {} s",
            info.duration
        );
        // At least 6 s: runs on past the clip's end into the song.
        let long = dir.join("long.mp3");
        let span = export_audio(&p, vid, 6.0, &long).unwrap();
        assert_eq!((span.start, span.lead_in), (2.0, 0.0));
        let info = ffmpeg::probe(&long).unwrap();
        assert!(
            (info.duration - 6.0).abs() < 0.08,
            "audio is {} s",
            info.duration
        );
        let clean = dir.join("clean.png");
        export_frame(&p, vid, 3.0, FrameMode::Clean, &clean).unwrap();
        let ci = ffmpeg::probe(&clean).unwrap();
        assert_eq!((ci.width, ci.height), (640, 360));
        let shown = dir.join("shown.jpg");
        export_frame(&p, vid, 3.0, FrameMode::Shown, &shown).unwrap();
        assert!(shown.is_file());
        // The song clip itself muted: nothing to export.
        p.clip_mut(aid).unwrap().volume = 0.0;
        assert!(export_audio(&p, vid, 0.0, &dir.join("none.mp3")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
