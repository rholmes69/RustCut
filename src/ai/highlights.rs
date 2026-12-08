//! Teaser / trailer: the best 15–60 s of the video, scored by the song (beat energy,
//! a chorus start) and the picture (how lively the cutting is, how many different
//! shots), trimmed into its own project with fades and an end card. Free and local.

use crate::model::{MediaItem, MediaKind, Project, TextStyle, TrackKind, Transition, TransitionKind};
use crate::music;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Window {
    pub start: f64,
    pub end: f64,
    pub score: f32,
    /// Why it was picked, for the UI.
    pub why: String,
}

/// Cuts and distinct media on the main track inside `[a, b)`.
fn picture_stats(p: &Project, a: f64, b: f64) -> (usize, usize) {
    let Some(main) = p.tracks.iter().rposition(|t| t.kind == TrackKind::Video) else { return (0, 0) };
    let clips: Vec<_> = p.tracks[main].clips.iter().filter(|c| c.end() > a && c.start < b).collect();
    let cuts = clips.iter().filter(|c| c.start > a + 0.05 && c.start < b - 0.05).count();
    let mut media: Vec<_> = clips.iter().filter_map(|c| c.media_id()).collect();
    media.sort();
    media.dedup();
    (cuts, media.len())
}

/// Seconds from `t` to the next cut (a clip start) on the main track, if any.
fn next_cut(p: &Project, t: f64) -> Option<f64> {
    let main = p.tracks.iter().rposition(|tr| tr.kind == TrackKind::Video)?;
    p.tracks[main].clips.iter().map(|c| c.start - t).filter(|d| *d > -0.05).min_by(|a, b| a.total_cmp(b)).map(|d| d.max(0.0))
}

/// The best window of about `seconds`, starting on a downbeat when the song has beats.
pub fn best(project: &Project, seconds: f64) -> Option<Window> {
    let total = project.duration();
    if total <= 0.0 {
        return None;
    }
    if total <= seconds + 0.5 {
        return Some(Window { start: 0.0, end: total, score: 0.0, why: "the whole video is shorter than that".into() });
    }
    let beats = music::timeline_beats(project);
    let sections = music::timeline_sections(project);
    let mut starts: Vec<f64> = beats.iter().filter(|b| b.downbeat && b.time + seconds <= total).map(|b| b.time).collect();
    if starts.is_empty() {
        starts = (0..).map(|i| i as f64).take_while(|t| t + seconds <= total).collect();
    }
    // Picture liveliness, normalised over the candidates.
    let stats: Vec<(usize, usize)> = starts.iter().map(|&s| picture_stats(project, s, s + seconds)).collect();
    let max_cuts = stats.iter().map(|s| s.0).max().unwrap_or(1).max(1) as f32;
    let max_media = stats.iter().map(|s| s.1).max().unwrap_or(1).max(1) as f32;
    let mut best: Option<Window> = None;
    for (&s, &(cuts, media)) in starts.iter().zip(&stats) {
        let energy: Vec<f32> = beats.iter().filter(|b| b.time >= s && b.time < s + seconds).map(|b| b.energy).collect();
        let music = if energy.is_empty() { 0.5 } else { energy.iter().sum::<f32>() / energy.len() as f32 };
        let chorus = sections.iter().any(|x| x.label.eq_ignore_ascii_case("chorus") && (x.start - s).abs() < 0.3);
        let picture = 0.5 * cuts as f32 / max_cuts + 0.5 * media as f32 / max_media;
        // Open cleanly: starting on a cut is good, a scrap (< 1 s) of the previous shot is not.
        let opening = match next_cut(project, s) {
            Some(d) if d < 0.05 => 0.04,
            Some(d) if d < 1.0 => -0.08,
            _ => 0.0,
        };
        // An intro-only window is a weak teaser; later, louder, busier is better.
        let score = 0.6 * music + 0.3 * picture + opening + if chorus { 0.12 } else { 0.0 };
        if best.as_ref().is_none_or(|b| score > b.score) {
            let why = format!(
                "{}{} cuts across {} different shots, song energy {:.0}%",
                if chorus { "starts on a chorus · " } else { "" },
                cuts,
                media,
                music * 100.0
            );
            best = Some(Window { start: s, end: s + seconds, score, why });
        }
    }
    let mut w = best?;
    // End on a downbeat near the target length.
    let target = w.start + seconds;
    if let Some(e) = beats.iter().filter(|b| b.downbeat && (b.time - target).abs() <= 1.5).map(|b| b.time).min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs())) {
        w.end = e.min(total);
    }
    Some(w)
}

/// The intro and outro title cards to put on a teaser (e.g. the music video's
/// "… - intro with logo (HyperFrames).mov" and "… - outro with logo (HyperFrames).mp4").
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cards {
    pub intro: Option<MediaItem>,
    pub outro: Option<MediaItem>,
}

impl Cards {
    pub fn is_empty(&self) -> bool {
        self.intro.is_none() && self.outro.is_none()
    }
}

/// Whether a file name is an intro (`Some(true)`) or outro (`Some(false)`) title card.
pub fn card_kind(path: &Path) -> Option<bool> {
    let s = path.file_stem()?.to_string_lossy().to_lowercase();
    let card = s.contains("with logo") || s.contains("(hyperframes)") || s.contains("title card");
    if !card {
        return None;
    }
    match (s.contains("intro"), s.contains("outro") || s.contains("end card")) {
        (true, false) => Some(true),
        (false, true) => Some(false),
        _ => None,
    }
}

/// The project's intro and outro cards: from its media library first (the cards placed
/// in the music video), else video files next to the project. Files on disk are probed.
pub fn find_cards(project: &Project, project_dir: Option<&Path>) -> Cards {
    let mut cards = Cards::default();
    let set = |cards: &mut Cards, m: MediaItem, intro: bool| {
        let slot = if intro { &mut cards.intro } else { &mut cards.outro };
        if slot.is_none() {
            *slot = Some(m);
        }
    };
    for m in project.media.iter().filter(|m| m.kind == MediaKind::Video) {
        if let Some(intro) = card_kind(&m.path) {
            set(&mut cards, m.clone(), intro);
        }
    }
    if let Some(Ok(rd)) = project_dir.map(std::fs::read_dir) {
        let mut files: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| ["mov", "mp4", "webm"].contains(&x.to_string_lossy().to_ascii_lowercase().as_str()))).collect();
        files.sort();
        for p in files {
            let Some(intro) = card_kind(&p) else { continue };
            if (intro && cards.intro.is_some()) || (!intro && cards.outro.is_some()) {
                continue;
            }
            if let Ok(info) = crate::media::ffmpeg::probe(&p) {
                set(&mut cards, info.into_media_item(p), intro);
            }
        }
    }
    cards
}

/// The media id for `m` in `p`, adding it to the library when it isn't there yet.
fn media_id(p: &mut Project, m: &MediaItem) -> crate::model::Id {
    match p.media.iter().find(|x| x.path == m.path) {
        Some(x) => x.id,
        None => p.add_media(m.clone()),
    }
}

/// Puts the cards on a finished teaser: the intro over the opening shot on its own
/// track, the outro after the last shot with a dip to black of 4 beats (`beat` seconds
/// each), and the song carried on under the outro when there is more of it. Cards are
/// fitted inside the frame (not cropped), so 16:9 cards keep their titles in 9:16.
fn add_cards(p: &mut Project, cards: &Cards, beat: f64) {
    let len = p.duration();
    // A card the window already took from the timeline (a teaser of the opening or the
    // ending) is not added a second time.
    let in_cut = |p: &Project, m: &MediaItem| p.tracks.iter().flat_map(|t| &t.clips).any(|c| c.media_id().and_then(|id| p.media(id)).is_some_and(|x| x.path == m.path));
    if let Some(m) = cards.intro.as_ref().filter(|m| !in_cut(p, m)) {
        let id = media_id(p, m);
        let main = p.main_track();
        if let Some(mut c) = p.new_media_clip(id, 0.0) {
            c.duration = c.duration.min(len);
            let ti = p.insert_track(TrackKind::Video, Some(main));
            p.tracks[ti].name = "Intro card".into();
            p.tracks[ti].clips.push(c);
        }
    }
    if let Some(m) = cards.outro.as_ref().filter(|m| !in_cut(p, m)) {
        let id = media_id(p, m);
        let main = p.main_track();
        let end = p.tracks[main].end();
        let Some(mut c) = p.new_media_clip(id, end) else {
            return;
        };
        let dip = (4.0 * beat).clamp(0.5, c.duration / 3.0);
        c.transition_in = Some(Transition { kind: TransitionKind::DipBlack, duration: dip });
        let outro_len = c.duration;
        if let Some(last) = p.tracks[main].clips.last_mut() {
            // The dip to black replaces the last shot's fade-out.
            last.fade_out = 0.0;
        }
        p.tracks[main].clips.push(c);
        // Carry the song on under the outro, fading out at its end.
        let lens: std::collections::HashMap<_, _> = p.media.iter().map(|m| (m.id, m.source_len())).collect();
        for c in p.tracks.iter_mut().filter(|t| t.kind == TrackKind::Audio).flat_map(|t| t.clips.iter_mut()) {
            if (c.end() - end).abs() > 0.05 {
                continue;
            }
            let Some(Some(total)) = c.media_id().and_then(|m| lens.get(&m)) else {
                continue;
            };
            let more = ((total - c.source_in) / c.speed.max(0.01) - c.duration).max(0.0).min(outro_len);
            if more > 0.5 {
                c.duration += more;
                c.fade_out = 2.0_f64.min(c.duration / 4.0);
            }
        }
    }
}

/// Seconds per beat of the song (the median gap between beats), 0.5 when unknown.
fn beat_seconds(project: &Project) -> f64 {
    let beats = music::timeline_beats(project);
    let mut gaps: Vec<f64> = beats.windows(2).map(|w| w[1].time - w[0].time).filter(|g| *g > 0.2 && *g < 1.5).collect();
    gaps.sort_by(|a, b| a.total_cmp(b));
    gaps.get(gaps.len() / 2).copied().unwrap_or(0.5)
}

/// A new project with just the window: song fades, a short fade from black, and an
/// end card (`end_card` empty = none; left out when there is an outro card). `vertical`
/// re-fits it for 9:16. `cards` adds the intro and outro title cards.
pub fn make(project: &Project, w: &Window, end_card: &str, vertical: bool, cards: &Cards) -> Project {
    let mut p = project.clone();
    p.keep_ranges(&[(w.start, w.end)]);
    let len = p.duration();
    for c in p.tracks.iter_mut().filter(|t| t.kind == TrackKind::Audio).flat_map(|t| t.clips.iter_mut()) {
        c.fade_in = c.fade_in.max(0.3_f64.min(c.duration / 4.0));
        c.fade_out = c.fade_out.max(1.2_f64.min(c.duration / 4.0));
    }
    if let Some(main) = p.tracks.iter().rposition(|t| t.kind == TrackKind::Video) {
        if let Some(first) = p.tracks[main].clips.first_mut() {
            first.fade_in = first.fade_in.max(0.4_f64.min(first.duration / 3.0));
        }
        if let Some(last) = p.tracks[main].clips.last_mut() {
            last.fade_out = last.fade_out.max(0.8_f64.min(last.duration / 3.0));
        }
    }
    let card = if cards.outro.is_some() { "" } else { end_card.trim() };
    if !card.is_empty() && len > 4.0 {
        let style = TextStyle { content: card.to_string(), ..TextStyle::default() };
        let mut c = p.new_text_clip(style, (len - 2.8).max(0.0));
        c.duration = 2.6;
        c.fade_in = 0.4;
        c.fade_out = 0.4;
        let ti = p.insert_track(TrackKind::Text, None);
        p.tracks[ti].name = "End card".into();
        p.tracks[ti].clips.push(c);
    }
    p.name = format!("{} - teaser {:.0}s", project.name, len);
    p.markers.clear();
    if vertical {
        p = crate::ui::export_queue::reshaped(&p, crate::model::Aspect::Portrait);
    }
    // After re-fitting, so the cards are fitted inside the frame rather than cropped.
    if !cards.is_empty() {
        add_cards(&mut p, cards, beat_seconds(project));
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MediaItem, MediaKind};

    #[test]
    fn prefers_lively_picture_and_makes_a_teaser() {
        let mut p = Project::default();
        let mk = |p: &mut Project, i: usize| p.add_media(MediaItem { id: 0, path: format!("{i}.mp4").into(), name: format!("{i}"), kind: MediaKind::Video, duration: 60.0, width: 1280, height: 720, fps: 30.0, has_audio: false });
        let main = p.main_track();
        // 0–60 s: one long shot; 60–120 s: a new shot every 2 s.
        let a = mk(&mut p, 0);
        let mut c = p.new_media_clip(a, 0.0).unwrap();
        c.duration = 60.0;
        p.tracks[main].clips.push(c);
        for k in 0..30 {
            let m = mk(&mut p, k + 1);
            let mut c = p.new_media_clip(m, 60.0 + k as f64 * 2.0).unwrap();
            c.duration = 2.0;
            p.tracks[main].clips.push(c);
        }
        let w = best(&p, 30.0).unwrap();
        assert!(w.start >= 60.0, "the busy half wins: {w:?}");
        let t = make(&p, &w, "Full video out now", true, &Cards::default());
        assert!((t.duration() - 30.0).abs() < 0.01);
        assert_eq!(t.aspect, crate::model::Aspect::Portrait);
        assert!(t.tracks.iter().any(|tr| tr.name == "End card" && tr.clips.len() == 1));
        assert!(t.name.contains("teaser 30s"));
    }

    #[test]
    fn recognises_card_files() {
        assert_eq!(card_kind(Path::new("Post LA Remix - intro with logo (HyperFrames).mov")), Some(true));
        assert_eq!(card_kind(Path::new("Last Night - outro with logo (HyperFrames).mp4")), Some(false));
        assert_eq!(card_kind(Path::new("intro-shot.mp4")), None);
        assert_eq!(card_kind(Path::new("Post LA Remix - music video (1080p).mp4")), None);
    }

    /// A 30 s teaser of a 3-minute song: the intro goes over the opening shot on its own
    /// track, the outro after the last shot with a dip to black, the song runs on under it,
    /// and the cards are fitted (not cropped) in 9:16.
    #[test]
    fn teaser_with_intro_and_outro_cards() {
        let mut p = Project::default();
        let main = p.main_track();
        let shot = p.add_media(MediaItem { id: 0, path: "shot.mp4".into(), name: "shot".into(), kind: MediaKind::Video, duration: 200.0, width: 1920, height: 1080, fps: 30.0, has_audio: false });
        for k in 0..60 {
            let mut c = p.new_media_clip(shot, k as f64 * 3.0).unwrap();
            c.duration = 3.0;
            p.tracks[main].clips.push(c);
        }
        let song = p.add_media(MediaItem { id: 0, path: "song.wav".into(), name: "song".into(), kind: MediaKind::Audio, duration: 180.0, width: 0, height: 0, fps: 0.0, has_audio: true });
        let mut s = p.new_media_clip(song, 0.0).unwrap();
        s.duration = 180.0;
        p.place_clip(s, None);
        let card = |path: &str, d: f64| MediaItem { id: 0, path: path.into(), name: path.into(), kind: MediaKind::Video, duration: d, width: 1920, height: 1080, fps: 30.0, has_audio: false };
        let cards = Cards { intro: Some(card("X - intro with logo (HyperFrames).mov", 5.8)), outro: Some(card("X - outro with logo (HyperFrames).mp4", 10.0)) };
        let w = Window { start: 60.0, end: 90.0, score: 1.0, why: String::new() };
        let t = make(&p, &w, "Full video out now", true, &cards);
        assert!((t.duration() - 40.0).abs() < 0.01, "30 s + the 10 s outro: {}", t.duration());
        let intro_track = t.tracks.iter().find(|tr| tr.name == "Intro card").expect("intro track");
        let intro = &intro_track.clips[0];
        assert_eq!((intro.start, intro.duration, intro.transform.scale), (0.0, 5.8, 1.0));
        let main = t.tracks.iter().rposition(|tr| tr.kind == TrackKind::Video).unwrap();
        let outro = t.tracks[main].clips.last().unwrap();
        assert!((outro.start - 30.0).abs() < 1e-6 && outro.transform.scale == 1.0);
        assert_eq!(outro.transition_in.map(|x| x.kind), Some(TransitionKind::DipBlack));
        // The shots were re-fitted to fill 9:16; the last one's fade gave way to the dip.
        assert!(t.tracks[main].clips[0].transform.scale > 1.5);
        assert_eq!(t.tracks[main].clips[t.tracks[main].clips.len() - 2].fade_out, 0.0);
        // The song carries on under the outro, and the text end card is left out.
        let song = t.tracks.iter().filter(|tr| tr.kind == TrackKind::Audio).flat_map(|tr| &tr.clips).next().unwrap();
        assert!((song.end() - 40.0).abs() < 1e-6 && song.fade_out > 1.0);
        assert!(!t.tracks.iter().any(|tr| tr.name == "End card"));
    }

    /// Manual: `TEASER_PROJECT=song.rcproj TEASER_OUT=dir cargo test --lib teaser_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn teaser_live() {
        let Ok(path) = std::env::var("TEASER_PROJECT") else { return };
        let out = std::path::PathBuf::from(std::env::var("TEASER_OUT").unwrap());
        let p = Project::load(std::path::Path::new(&path)).unwrap();
        for secs in [15.0, 30.0, 60.0] {
            let w = best(&p, secs).unwrap();
            println!("{secs:.0}s: {:.1}–{:.1} ({})", w.start, w.end, w.why);
        }
        let w = best(&p, 30.0).unwrap();
        let cards = find_cards(&p, std::path::Path::new(&path).parent());
        println!("cards: intro {:?} | outro {:?}", cards.intro.as_ref().map(|m| &m.name), cards.outro.as_ref().map(|m| &m.name));
        let t = make(&p, &w, "Full video out now", true, &cards);
        println!("teaser: {} | {:.1}s | {:?}", t.name, t.duration(), t.aspect);
        std::fs::write(out.join("teaser-start.png"), crate::export::render_frame_png(&t, 1.0, 360).unwrap()).unwrap();
        std::fs::write(out.join("teaser-end.png"), crate::export::render_frame_png(&t, t.duration() - 1.2, 360).unwrap()).unwrap();
    }
}
