//! The six things to do after every YouTube upload, as RustCut options (from Chiamaka Okoli's
//! "Do These 6 Things AFTER Every YouTube Upload", summarised in
//! `docs/guides/youtube-after-upload.md`):
//!
//! 1. **Hold 2–24 h** before going public: upload private or scheduled so YouTube finishes
//!    processing and its copyright checks before anyone sees it ([`hold_publish_at`]).
//! 2. **A keyword file name** instead of `export-0012.mp4` ([`keyword_file_name`]).
//! 3. **A keyword-optimised description** (the ✨ Write with AI prompt in `crate::youtube`).
//! 4. **A community post** that gives the video a second chance with subscribers
//!    ([`community_post`]; YouTube's API can't post, so it's copied for the user).
//! 5. **2–3 Shorts** that point to the long video ([`shorts_moments`], [`shorts_caption`]).
//! 6. **End screen and cards** ([`end_screen_check`]; added in YouTube Studio).
//!
//! Everything here is free and local.

use crate::localtime::LocalTime;
use crate::model::Project;
use crate::youtube::{tag_list, Details, Visibility};
use std::path::{Path, PathBuf};

/// The six steps, in the order the video gives them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Hold,
    FileName,
    Description,
    CommunityPost,
    Shorts,
    EndScreen,
}

impl Step {
    pub const ALL: [Step; 6] = [Step::Hold, Step::FileName, Step::Description, Step::CommunityPost, Step::Shorts, Step::EndScreen];

    pub fn title(self) -> &'static str {
        match self {
            Step::Hold => "1. Hold it 2–24 hours before going public",
            Step::FileName => "2. Keyword file name",
            Step::Description => "3. Keyword-optimised description",
            Step::CommunityPost => "4. Community post",
            Step::Shorts => "5. Shorts that point to the video",
            Step::EndScreen => "6. End screen and cards",
        }
    }

    pub fn how(self) -> &'static str {
        match self {
            Step::Hold => "Upload Private or Scheduled, not Public. YouTube finishes HD processing and its copyright checks first, so a claim shows up before anyone sees the video, and it goes public fully processed.",
            Step::FileName => "Name the file with the video's main keywords (artist-song-official-music-video.mp4), not a string of numbers.",
            Step::Description => "Open with 2–3 lines that use the main keywords naturally, then chapters, lyrics and hashtags.",
            Step::CommunityPost => "YouTube doesn't notify every subscriber, so post it on your channel's Posts tab: a line about the video, the link, and your own photo or a still (not the thumbnail).",
            Step::Shorts => "Cut 2–3 vertical Shorts from the strongest moments. When you upload each one, set its Related video to this video in YouTube Studio.",
            Step::EndScreen => "Add an end screen (the last 5–20 s) with your next video and a subscribe button, and a card or two where it fits. YouTube Studio → Editor.",
        }
    }
}

/// "Goes public at" for a hold of `hours` from `now`, rounded up to the next quarter hour.
pub fn hold_publish_at(now: i64, hours: i64) -> String {
    let t = now + hours * 3600;
    let t = (t + 899) / 900 * 900; // next quarter hour (local zones are whole quarter hours)
    LocalTime::from_unix(t).to_input()
}

/// A tip when the details go straight to Public (step 1).
pub fn hold_tip(d: &Details) -> Option<&'static str> {
    (d.visibility == Visibility::Public).then_some("Tip: Public right away skips the 2–24 h hold. Choose Scheduled → \"Hold 2 h\" so YouTube finishes processing and copyright checks first.")
}

fn slug_words(s: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            cur.push(c.to_ascii_lowercase());
        } else if c == '\'' || c == '’' {
            // "We're" → "were"
        } else if !cur.is_empty() {
            words.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }
    words
}

/// A keyword file name from the title, then the first tags that add new words
/// ("aidan-b-champagne-dreams-official-music-video-rnb.mp4"), at most about 90 characters.
pub fn keyword_file_name(d: &Details, ext: &str) -> String {
    let mut words: Vec<String> = slug_words(&d.title);
    for tag in tag_list(&d.tags) {
        let all: Vec<String> = slug_words(&tag).into_iter().filter(|w| w.len() > 1).collect();
        let new: Vec<String> = all.iter().filter(|w| !words.contains(w)).cloned().collect();
        // Only tags that are mostly new words ("new rnb 2026", not "new music" after "music").
        if new.is_empty() || new.len() * 2 <= all.len() {
            continue;
        }
        let len: usize = words.iter().chain(new.iter()).map(|w| w.len() + 1).sum();
        if len > 90 {
            break;
        }
        words.extend(new);
    }
    let mut stem = String::new();
    for w in &words {
        if stem.len() + w.len() + 1 > 90 {
            break;
        }
        if !stem.is_empty() {
            stem.push('-');
        }
        stem.push_str(w);
    }
    if stem.is_empty() {
        stem = "video".into();
    }
    let ext = ext.trim_start_matches('.');
    if ext.is_empty() {
        stem
    } else {
        format!("{stem}.{}", ext.to_ascii_lowercase())
    }
}

/// True when the file name already carries keywords (not "export 12", "final_v3", a date or digits).
pub fn has_keyword_name(video: &Path) -> bool {
    let stem = video.file_stem().map(|s| s.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let generic = ["export", "final", "video", "untitled", "render", "output", "preview", "copy", "new", "draft", "v", "mp4", "720p", "1080p", "4k"];
    let words: Vec<String> = slug_words(&stem);
    let meaningful = words.iter().filter(|w| w.len() > 2 && !w.chars().all(|c| c.is_ascii_digit()) && !generic.contains(&w.as_str()) && !(w.starts_with('v') && w[1..].chars().all(|c| c.is_ascii_digit()))).count();
    meaningful >= 2
}

/// Renames `video` to its keyword name in the same folder (adding -2, -3 … if taken) and
/// returns the new path. Unchanged when it already has that name.
pub fn rename_to_keywords(video: &Path, d: &Details) -> std::io::Result<PathBuf> {
    let ext = video.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
    let name = keyword_file_name(d, &ext);
    let dir = video.parent().unwrap_or(Path::new("."));
    if video.file_name().map(|n| n.to_string_lossy() == name).unwrap_or(false) {
        return Ok(video.to_path_buf());
    }
    let stem = name.trim_end_matches(&format!(".{}", ext.to_ascii_lowercase())).to_string();
    let mut target = dir.join(&name);
    let mut n = 2;
    while target.exists() {
        target = dir.join(format!("{stem}-{n}.{}", ext.to_ascii_lowercase()));
        n += 1;
    }
    std::fs::rename(video, &target)?;
    Ok(target)
}

/// The description's first real line (the hook): not the title, a chapter, a heading or hashtags.
fn hook(d: &Details) -> Option<String> {
    let is_chapter = |l: &str| l.split_whitespace().next().is_some_and(|t| t.contains(':') && t.split(':').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())));
    // Stop at the chapters or lyrics: what comes after isn't a hook.
    d.description
        .lines()
        .map(str::trim)
        .take_while(|l| !is_chapter(l) && !l.eq_ignore_ascii_case("lyrics:"))
        .find(|l| !l.is_empty() && !l.starts_with('#') && *l != d.title.trim())
        .map(str::to_string)
}

fn hashtags(d: &Details, n: usize) -> Vec<String> {
    let mut out: Vec<String> = d
        .description
        .split_whitespace()
        .filter(|w| w.starts_with('#') && w.len() > 2)
        .map(|w| w.trim_end_matches(|c: char| !c.is_alphanumeric()).to_string())
        .collect();
    out.dedup();
    out.truncate(n);
    out
}

/// A community post for the Posts tab: what the video is, why to watch, the link and a question.
pub fn community_post(d: &Details, url: &str) -> String {
    let mut s = format!("🎬 NEW: {}\n\n", d.title.trim());
    if let Some(h) = hook(d) {
        s.push_str(&h);
        s.push_str("\n\n");
    }
    s.push_str(&format!("▶ Watch it here: {url}\n\nWhich moment hit you hardest? Tell me in the comments 👇"));
    let tags = hashtags(d, 3);
    if !tags.is_empty() {
        s.push_str("\n\n");
        s.push_str(&tags.join(" "));
    }
    s
}

/// The caption for a Short that promotes the long video (with the Related video set to it).
pub fn shorts_caption(d: &Details) -> String {
    let mut tags = hashtags(d, 2);
    tags.insert(0, "#shorts".into());
    format!("{} 🔥 Full video: tap the link above ⬆\n{}", d.title.trim(), tags.join(" "))
}

/// The Shorts caption for a video with affiliate products: Shorts descriptions can't hold
/// clickable links, so it points to the full video's description.
pub fn shorts_caption_for(d: &Details, project: &Project) -> String {
    let c = shorts_caption(d);
    if project.shop.products.is_empty() {
        return c;
    }
    match c.split_once('\n') {
        Some((first, tags)) => format!("{first}\n{}\n{tags}", crate::affiliate::SHORTS_LINE),
        None => format!("{c}\n{}", crate::affiliate::SHORTS_LINE),
    }
}

/// Good moments for Shorts: choruses and hooks first, then the most energetic sections, each
/// trimmed to `max_len` seconds (YouTube Shorts are up to 3 minutes; 15–45 s works best).
/// `(start, end, name)` in timeline seconds.
pub fn shorts_moments(project: &Project, n: usize, max_len: f64) -> Vec<(f64, f64, String)> {
    let marks = crate::music::timeline_sections(project);
    let names = crate::music::section_names(&marks);
    let mut cands: Vec<(f64, f64, String, f32, bool)> = marks
        .iter()
        .zip(names)
        .filter(|(m, _)| m.end - m.start >= 8.0)
        .map(|(m, name)| {
            let hooky = ["chorus", "hook", "drop"].iter().any(|k| m.label.to_ascii_lowercase().contains(k));
            (m.start, (m.end).min(m.start + max_len), name, m.energy, hooky)
        })
        .collect();
    cands.sort_by(|a, b| b.4.cmp(&a.4).then(b.3.partial_cmp(&a.3).unwrap_or(std::cmp::Ordering::Equal)));
    let mut out: Vec<(f64, f64, String)> = Vec::new();
    for (s, e, name, _, _) in cands {
        if out.len() >= n {
            break;
        }
        out.push((s, e, name));
    }
    if out.is_empty() {
        // No song sections: evenly spaced picks after the first 10 %.
        let dur = project.duration();
        if dur >= 20.0 {
            for i in 0..n {
                let s = dur * (0.15 + 0.7 * i as f64 / n.max(1) as f64);
                out.push((s, (s + max_len).min(dur), format!("Moment {}", i + 1)));
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    out
}

/// Whether the video can take an end screen and how the ending looks for one.
#[derive(Clone, Debug, PartialEq)]
pub struct EndScreen {
    pub ok: bool,
    pub message: String,
}

/// YouTube allows end screens on videos at least 25 s long, in the last 5–20 s, not on
/// made-for-kids videos. A last main-track clip of 5 s or more (an end card) gives them room.
pub fn end_screen_check(project: &Project, made_for_kids: Option<bool>) -> EndScreen {
    let dur = project.duration();
    if made_for_kids == Some(true) {
        return EndScreen { ok: false, message: "Made-for-kids videos can't have end screens or cards.".into() };
    }
    if dur < 25.0 {
        return EndScreen { ok: false, message: format!("The video is {dur:.0} s; YouTube needs at least 25 s for an end screen.") };
    }
    let last = project.main_track_id().and_then(|id| project.tracks.iter().find(|t| t.id == id)).and_then(|t| t.clips.iter().max_by(|a, b| a.end().partial_cmp(&b.end()).unwrap_or(std::cmp::Ordering::Equal)));
    match last {
        Some(c) if c.end() >= dur - 0.5 && c.duration >= 5.0 => EndScreen {
            ok: true,
            message: format!("The last {:.0} s ({}) can hold the end screen: put your next video and a subscribe button over it.", c.duration.min(20.0), crate::youtube::timestamp(dur - c.duration.min(20.0))),
        },
        _ => EndScreen { ok: false, message: "The video ends on a short shot. Add a 10–20 s end card (the HyperFrames outro template) so the end screen doesn't cover the action.".into() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d() -> Details {
        Details {
            title: "Aidan B. - Champagne Dreams (Official Music Video)".into(),
            description: "Aidan B. - Champagne Dreams (Official Music Video)\n\nOne golden night above the city, until the thunder wakes him.\n\n0:00 Intro\n\n#AidanB #ChampagneDreams #RnB".into(),
            tags: "Aidan B, Champagne Dreams, R&B music video, new rnb 2026".into(),
            ..Default::default()
        }
    }

    #[test]
    fn hold_rounds_up_to_a_quarter_hour() {
        let now = 1_797_700_000; // any time
        let a = LocalTime::parse(&hold_publish_at(now, 2)).unwrap().to_unix();
        assert!(a >= now + 2 * 3600 - 60 && a < now + 2 * 3600 + 900 + 60, "{a}");
        assert_eq!(LocalTime::parse(&hold_publish_at(now, 2)).unwrap().minute % 15, 0);
        assert!(hold_tip(&Details { visibility: Visibility::Public, ..d() }).is_some());
        assert!(hold_tip(&Details { visibility: Visibility::Scheduled, ..d() }).is_none());
    }

    #[test]
    fn keyword_names() {
        assert_eq!(keyword_file_name(&d(), "MP4"), "aidan-b-champagne-dreams-official-music-video-new-rnb-2026.mp4");
        let long = Details { title: "word ".repeat(40), ..Default::default() };
        assert!(keyword_file_name(&long, "mp4").len() <= 94);
        assert_eq!(keyword_file_name(&Details::default(), "mp4"), "video.mp4");
        assert!(!has_keyword_name(Path::new("C:/x/export-0012.mp4")));
        assert!(!has_keyword_name(Path::new("final_v3 (1080p).mp4")));
        assert!(has_keyword_name(Path::new("aidan-b-champagne-dreams.mp4")));
    }

    #[test]
    fn renames_without_overwriting() {
        let dir = std::env::temp_dir().join(format!("rc-boost-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("export 1.mp4");
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(dir.join(keyword_file_name(&d(), "mp4")), b"taken").unwrap();
        let got = rename_to_keywords(&a, &d()).unwrap();
        assert!(got.file_name().unwrap().to_string_lossy().ends_with("-2.mp4"), "{got:?}");
        assert!(!a.exists() && got.exists());
        assert_eq!(rename_to_keywords(&got, &Details { title: "x".into(), ..Default::default() }).unwrap().file_name().unwrap(), "x.mp4");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn posts_and_captions() {
        let p = community_post(&d(), "https://youtu.be/abc");
        assert!(p.contains("One golden night above the city"));
        assert!(p.contains("https://youtu.be/abc"));
        assert!(p.contains("#AidanB #ChampagneDreams #RnB"));
        let bare = Details { description: "Champagne Dreams\n\n0:00 Intro\n0:35 Verse 1\n\nLyrics:\nI'm feeling alive".into(), ..d() };
        assert!(!community_post(&bare, "u").contains("0:35"), "{}", community_post(&bare, "u"));
        let c = shorts_caption(&d());
        assert!(c.starts_with("Aidan B. - Champagne Dreams") && c.contains("#shorts #AidanB #ChampagneDreams"));
        let mut p = Project::default();
        assert_eq!(shorts_caption_for(&d(), &p), c);
        p.shop.products.push(crate::affiliate::Product { id: 9, name: "Coupes".into(), ..Default::default() });
        let with = shorts_caption_for(&d(), &p);
        assert_eq!(with.lines().nth(1), Some(crate::affiliate::SHORTS_LINE));
        assert!(with.ends_with("#shorts #AidanB #ChampagneDreams"));
    }

    #[test]
    fn end_screen_needs_length() {
        let p = Project::default();
        assert!(!end_screen_check(&p, Some(false)).ok);
        assert!(end_screen_check(&p, Some(true)).message.contains("kids"));
        assert!(shorts_moments(&p, 3, 30.0).is_empty());
    }

    /// Free: `BOOST_PROJECT=<.rcproj>` prints the Shorts moments, the end-screen check and the
    /// community post for a real project.
    #[test]
    #[ignore]
    fn boost_on_project() {
        let path = std::env::var("BOOST_PROJECT").expect("BOOST_PROJECT");
        let p = Project::load(Path::new(&path)).unwrap();
        let d = crate::youtube::suggest(&p, &Details::default());
        println!("file name: {}", keyword_file_name(&d, "mp4"));
        for (s, e, n) in shorts_moments(&p, 3, 30.0) {
            println!("short: {} - {} {n}", crate::youtube::timestamp(s), crate::youtube::timestamp(e));
        }
        println!("end screen: {:?}", end_screen_check(&p, Some(false)));
        println!("post:\n{}", community_post(&d, "https://youtu.be/XXXX"));
    }
}
