//! Uploads to the user's YouTube channel with everything YouTube asks for: title, description,
//! tags, category, language, privacy or a scheduled publish time, "made for kids", the altered or
//! synthetic content disclosure, licence, embedding, subscriber notification and a custom
//! thumbnail. [`suggest`] fills the details in from the project for free (name, lyrics, song
//! sections as chapters, AI shots → disclosure); [`write_with_ai`] drafts them with the editor
//! model (≈ 1¢). Uses the `youtube.upload` scope; sign-in and the upload protocol are in
//! `crate::google`.

use crate::google::{self, enc, Resumable, SCOPE_YOUTUBE};
use crate::localtime;
use crate::model::Project;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

const UPLOAD_API: &str = "https://www.googleapis.com/upload/youtube/v3";

pub const TITLE_MAX: usize = 100;
pub const DESCRIPTION_MAX_BYTES: usize = 5000;
pub const TAGS_MAX: usize = 500;
pub const THUMBNAIL_MAX_BYTES: u64 = 2 * 1024 * 1024;

/// YouTube's assignable video categories (the same in most regions).
pub const CATEGORIES: &[(&str, &str)] = &[
    ("1", "Film & Animation"),
    ("2", "Autos & Vehicles"),
    ("10", "Music"),
    ("15", "Pets & Animals"),
    ("17", "Sports"),
    ("19", "Travel & Events"),
    ("20", "Gaming"),
    ("22", "People & Blogs"),
    ("23", "Comedy"),
    ("24", "Entertainment"),
    ("25", "News & Politics"),
    ("26", "Howto & Style"),
    ("27", "Education"),
    ("28", "Science & Technology"),
    ("29", "Nonprofits & Activism"),
];

pub const LANGUAGES: &[(&str, &str)] = &[
    ("", "Not set"),
    ("en", "English"),
    ("en-US", "English (United States)"),
    ("en-GB", "English (United Kingdom)"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("it", "Italian"),
    ("pt", "Portuguese"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("zh-Hans", "Chinese (Simplified)"),
    ("hi", "Hindi"),
    ("ar", "Arabic"),
    ("yo", "Yoruba"),
    ("sw", "Swahili"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Visibility {
    Private,
    Unlisted,
    Public,
    /// Private until the publish time, then public.
    Scheduled,
}

impl Visibility {
    pub const ALL: [Visibility; 4] = [Visibility::Private, Visibility::Unlisted, Visibility::Public, Visibility::Scheduled];
    pub fn label(self) -> &'static str {
        match self {
            Visibility::Private => "Private",
            Visibility::Unlisted => "Unlisted",
            Visibility::Public => "Public",
            Visibility::Scheduled => "Scheduled",
        }
    }
}

/// Everything YouTube's upload form asks for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Details {
    pub title: String,
    pub description: String,
    /// Comma-separated in the form; sent as a list.
    pub tags: String,
    pub category: String,
    /// The title and description's language, and the audio's.
    pub language: String,
    pub visibility: Visibility,
    /// Local time for `Scheduled`, as typed ("2026-11-25 18:00").
    pub publish_at: String,
    /// YouTube requires an answer; `None` until the user chooses.
    pub made_for_kids: Option<bool>,
    /// Realistic altered or synthetic content (YouTube's AI disclosure).
    pub synthetic: bool,
    pub creative_commons: bool,
    pub embeddable: bool,
    pub notify_subscribers: bool,
    pub show_likes: bool,
    pub thumbnail: Option<PathBuf>,
    /// The search keywords ✨ Write with AI found and worked into the title and description
    /// (comma-separated; not sent to YouTube, shown so the user can check them).
    #[serde(default)]
    pub keywords: String,
    /// What the video is, so titles and descriptions are about it (filled from the project
    /// folder's treatment.md or theme.txt; editable in the form).
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub song: String,
    #[serde(default)]
    pub genre: String,
    /// The video's logline or story, for the AI writer (not shown or sent to YouTube).
    #[serde(default)]
    pub story: String,
    /// The video includes paid product placement (YouTube's "Includes paid promotion").
    #[serde(default)]
    pub paid_promotion: bool,
}

impl Default for Details {
    fn default() -> Self {
        Self {
            title: String::new(),
            description: String::new(),
            tags: String::new(),
            category: "24".into(),
            language: String::new(),
            visibility: Visibility::Private,
            publish_at: String::new(),
            made_for_kids: None,
            synthetic: false,
            creative_commons: false,
            embeddable: true,
            notify_subscribers: true,
            show_likes: true,
            thumbnail: None,
            keywords: String::new(),
            artist: String::new(),
            song: String::new(),
            genre: String::new(),
            story: String::new(),
            paid_promotion: false,
        }
    }
}

pub fn tag_list(tags: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in tags.split(',').map(|t| t.trim().trim_start_matches('#').trim()).filter(|t| !t.is_empty()) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    }
    out
}

/// YouTube's count for the 500-character tag limit: tags with spaces count their quotes, and
/// tags are separated by commas.
pub fn tags_length(tags: &[String]) -> usize {
    tags.iter().map(|t| t.chars().count() + if t.contains(' ') { 2 } else { 0 }).sum::<usize>() + tags.len().saturating_sub(1)
}

/// Affiliate problems that block an upload of a video with products: the disclosure must be
/// in the description's first lines, Amazon links need the tracking ID, and a paid product
/// needs the paid-promotion box.
pub fn product_problems(d: &Details, project: &Project, s: &crate::affiliate::AffiliateSettings) -> Vec<String> {
    use crate::affiliate;
    let shop = &project.shop;
    let mut e = Vec::new();
    if shop.products.is_empty() {
        return e;
    }
    if !affiliate::disclosure_on_top(&d.description, s.disclosure()) {
        e.push("Put the affiliate disclosure in the description's first lines (🛍 Insert product links).".to_string());
    }
    let untagged: Vec<&str> = shop.products.iter().filter(|p| d.description.contains(p.link.trim()) && !affiliate::link_has_tag(&p.link, &s.amazon_tag)).map(|p| p.name.trim()).collect();
    if !untagged.is_empty() {
        e.push(format!("Amazon link without your tracking ID: {} (fix it in 🛍 Products).", untagged.join(", ")));
    }
    if shop.any_paid() && !d.paid_promotion {
        e.push("A brand paid for a product: tick \"Includes paid promotion\".".to_string());
    }
    e
}

/// Puts the disclosure and the product list into the description. Returns how many product
/// lines didn't fit.
pub fn insert_products(d: &mut Details, project: &Project, s: &crate::affiliate::AffiliateSettings) -> usize {
    let block = crate::affiliate::description_block(project);
    let (desc, dropped) = crate::affiliate::apply_to_description(&d.description, s.disclosure(), &block);
    d.description = desc;
    if project.shop.any_paid() {
        d.paid_promotion = true;
    }
    dropped
}

/// Problems that would make YouTube refuse the upload, in the order the form shows the fields.
pub fn validate(d: &Details, video: Option<&Path>, now: i64) -> Vec<String> {
    let mut e = Vec::new();
    match video {
        None => e.push("Choose the video file to upload.".to_string()),
        Some(p) if !p.is_file() => e.push(format!("{} doesn't exist.", p.display())),
        _ => {}
    }
    let title = d.title.trim();
    if title.is_empty() {
        e.push("Add a title.".into());
    } else if title.chars().count() > TITLE_MAX {
        e.push(format!("The title is {} characters; YouTube allows {TITLE_MAX}.", title.chars().count()));
    }
    if title.contains(['<', '>']) {
        e.push("The title can't contain < or >.".into());
    }
    if d.description.len() > DESCRIPTION_MAX_BYTES {
        e.push(format!("The description is {} bytes; YouTube allows {DESCRIPTION_MAX_BYTES}.", d.description.len()));
    }
    if d.description.contains(['<', '>']) {
        e.push("The description can't contain < or >.".into());
    }
    let tags = tag_list(&d.tags);
    if tags_length(&tags) > TAGS_MAX {
        e.push(format!("The tags add up to {} characters; YouTube allows {TAGS_MAX}.", tags_length(&tags)));
    }
    if tags.iter().any(|t| t.contains(['<', '>'])) {
        e.push("Tags can't contain < or >.".into());
    }
    if d.made_for_kids.is_none() {
        e.push("Say whether the video is made for kids (YouTube requires it).".into());
    }
    if d.visibility == Visibility::Scheduled {
        match localtime::LocalTime::parse(&d.publish_at) {
            Err(err) => e.push(format!("Publish time: {err}.")),
            Ok(t) if t.to_unix() < now + 15 * 60 => e.push("The publish time must be at least 15 minutes from now.".into()),
            Ok(_) => {}
        }
    }
    if let Some(t) = &d.thumbnail {
        match std::fs::metadata(t) {
            Err(_) => e.push(format!("The thumbnail {} doesn't exist.", t.display())),
            Ok(m) if m.len() > THUMBNAIL_MAX_BYTES => e.push(format!("The thumbnail is {}; YouTube allows 2 MB.", google::size_label(m.len()))),
            Ok(_) => {}
        }
        let ext = t.extension().and_then(|x| x.to_str()).unwrap_or("").to_ascii_lowercase();
        if !matches!(ext.as_str(), "jpg" | "jpeg" | "png") {
            e.push("The thumbnail must be a JPG or PNG.".into());
        }
    }
    e
}

/// The `videos.insert` body for these details.
pub fn resource(d: &Details) -> Result<Value> {
    let mut snippet = json!({
        "title": d.title.trim(),
        "description": d.description,
        "tags": tag_list(&d.tags),
        "categoryId": d.category,
    });
    if !d.language.is_empty() {
        snippet["defaultLanguage"] = json!(d.language);
        snippet["defaultAudioLanguage"] = json!(d.language);
    }
    let mut status = json!({
        "privacyStatus": match d.visibility {
            Visibility::Private | Visibility::Scheduled => "private",
            Visibility::Unlisted => "unlisted",
            Visibility::Public => "public",
        },
        "selfDeclaredMadeForKids": d.made_for_kids.unwrap_or(false),
        "containsSyntheticMedia": d.synthetic,
        "license": if d.creative_commons { "creativeCommon" } else { "youtube" },
        "embeddable": d.embeddable,
        "publicStatsViewable": d.show_likes,
    });
    if d.visibility == Visibility::Scheduled {
        let t = localtime::LocalTime::parse(&d.publish_at)?;
        status["publishAt"] = json!(localtime::rfc3339_utc(t.to_unix()));
    }
    let mut v = json!({ "snippet": snippet, "status": status });
    if d.paid_promotion {
        v["paidProductPlacementDetails"] = json!({ "hasPaidProductPlacement": true });
    }
    Ok(v)
}

// ── filling the form in from the project ─────────────────────────────────────

/// The lyric lines on the timeline, in order (from text tracks named Lyrics or caption tracks).
pub fn lyric_lines(project: &Project) -> Vec<String> {
    let mut lines: Vec<(f64, String)> = Vec::new();
    for t in &project.tracks {
        let lyric_track = t.captions || t.name.to_ascii_lowercase().contains("lyric");
        if !lyric_track {
            continue;
        }
        for c in &t.clips {
            if let Some(s) = c.text() {
                let line = s.content.split_whitespace().collect::<Vec<_>>().join(" ");
                if !line.is_empty() {
                    lines.push((c.start, line));
                }
            }
        }
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines.dedup_by(|a, b| a.1 == b.1);
    lines.into_iter().map(|(_, l)| l).collect()
}

/// "1:05" / "1:02:03".
pub fn timestamp(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Chapters from the song sections, following YouTube's rules: the first at 0:00, at least
/// three, each at least 10 s long (shorter ones are merged into the one before).
pub fn chapters(project: &Project) -> Vec<(f64, String)> {
    let marks = crate::music::timeline_sections(project);
    let names = crate::music::section_names(&marks);
    let mut out: Vec<(f64, f64, String)> = Vec::new();
    for (m, name) in marks.iter().zip(names) {
        match out.last_mut() {
            Some(last) if m.start - last.0 < 10.0 => last.1 = m.end,
            _ => out.push((m.start, m.end, name)),
        }
    }
    if let Some(first) = out.first_mut() {
        first.0 = 0.0;
    }
    // A short last chapter joins the one before it.
    while out.len() >= 2 && out.last().is_some_and(|l| l.1 - l.0 < 10.0) {
        let l = out.pop().unwrap();
        out.last_mut().unwrap().1 = l.1;
    }
    if out.len() < 3 {
        return Vec::new();
    }
    out.into_iter().map(|(s, _, n)| (s, n)).collect()
}

/// True when the project uses footage or stills RustCut's AI tools made.
pub fn uses_ai_media(project: &Project) -> bool {
    project.media.iter().any(|m| {
        let p = m.path.to_string_lossy().to_ascii_lowercase().replace('\\', "/");
        p.contains("/rustcut ai/") || p.contains("/music-video-") || p.contains("/reshoots/") || p.contains("/new shots/")
    })
}

/// A title without RustCut's own words ("… music video" stays; file-ish suffixes go).
fn clean_title(name: &str) -> String {
    let t = name.trim();
    let t = t.strip_suffix(".rcproj").unwrap_or(t);
    let t = t.replace(['_'], " ");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a video is about, read from the files next to the project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongFacts {
    pub artist: String,
    pub song: String,
    pub genre: String,
    pub story: String,
    /// lyrics.txt's sung lines, for projects without lyric clips.
    pub lyrics: Vec<String>,
}

/// "AIDAN B. – "Champagne Dreams". Sexy R&B / soul, 76 BPM. High above…" (a treatment or theme
/// heading) → artist, song and the rest of the line.
pub fn parse_heading(line: &str) -> Option<(String, String, String)> {
    let line = line.trim().trim_start_matches('#').trim();
    let open = line.find(['"', '“'])?;
    let after = &line[open + line[open..].chars().next()?.len_utf8()..];
    let close = after.find(['"', '”'])?;
    let song = after[..close].trim().to_string();
    let artist = line[..open].trim().trim_end_matches(['–', '—', '-', ':', ',']).trim().to_string();
    if song.is_empty() || artist.is_empty() || artist.chars().count() > 60 {
        return None;
    }
    let mut rest = after[close + after[close..].chars().next()?.len_utf8()..].trim_start_matches(['.', ',', ' ']).to_string();
    if rest.starts_with('(') {
        rest = rest.split_once(')').map(|(_, r)| r.trim_start_matches(['.', ',', ' ']).to_string()).unwrap_or_default();
    }
    Some((artist_case(&artist), song, rest.trim().to_string()))
}

/// "AIDAN B." → "Aidan B." (headings are often in capitals); mixed case is kept as typed.
fn artist_case(a: &str) -> String {
    if a.chars().any(|c| c.is_lowercase()) {
        return a.to_string();
    }
    a.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(f) => f.to_uppercase().collect::<String>() + &c.as_str().to_lowercase(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The genre at the start of "Sexy R&B / soul, 76 BPM. …" or "Sexy R&B / soul · 76 BPM · 3:25".
fn genre_of(rest: &str) -> String {
    let g = rest.split([',', '·', '|']).next().unwrap_or("").trim().trim_end_matches('.');
    if g.chars().count() > 60 || g.to_ascii_lowercase().contains("bpm") {
        String::new()
    } else {
        g.to_string()
    }
}

/// At most `max` characters, cut at the end of a sentence where possible.
fn sentences(s: &str, max: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= max {
        return s;
    }
    let cut: String = s.chars().take(max).collect();
    match cut.rfind(". ") {
        Some(i) if i > max / 3 => cut[..=i].to_string(),
        _ => format!("{}…", cut.trim_end()),
    }
}

/// The artist, song, genre, story and lyrics from `treatment.md`, `theme.txt` and `lyrics.txt`
/// in `dirs` (the project's folder, the video's folder), first found wins.
pub fn song_facts(dirs: &[PathBuf]) -> SongFacts {
    let mut f = SongFacts::default();
    for dir in dirs {
        if f.song.is_empty() {
            if let Ok(t) = std::fs::read_to_string(dir.join("treatment.md")) {
                let mut lines = t.lines();
                if let Some((a, s, rest)) = lines.next().and_then(parse_heading) {
                    f.artist = a;
                    f.song = s;
                    f.genre = genre_of(if rest.is_empty() { lines.next().unwrap_or("") } else { &rest });
                    // The paragraph under "## Logline".
                    let mut it = t.lines().skip_while(|l| !l.trim().eq_ignore_ascii_case("## logline")).skip(1);
                    let para: Vec<&str> = it.by_ref().skip_while(|l| l.trim().is_empty()).take_while(|l| !l.trim().is_empty() && !l.starts_with('#')).collect();
                    f.story = sentences(&para.join(" "), 500);
                }
            }
        }
        if f.song.is_empty() || f.story.is_empty() {
            if let Ok(t) = std::fs::read_to_string(dir.join("theme.txt")) {
                if let Some((a, s, rest)) = t.lines().next().and_then(parse_heading) {
                    if f.song.is_empty() {
                        f.artist = a;
                        f.song = s;
                        f.genre = genre_of(&rest);
                    }
                    if f.story.is_empty() {
                        // After "…, 76 BPM." comes the story.
                        let story = rest.split_once("BPM.").map(|(_, r)| r).unwrap_or("");
                        f.story = sentences(story, 500);
                    }
                }
            }
        }
        if f.lyrics.is_empty() {
            if let Ok(t) = std::fs::read_to_string(dir.join("lyrics.txt")) {
                f.lyrics = t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('[')).map(str::to_string).collect();
            }
        }
    }
    f
}

/// "Aidan B. - Champagne Dreams (Official Music Video)", or "(Lyric Video)" for lyric projects.
pub fn standard_title(artist: &str, song: &str, lyric: bool) -> String {
    let kind = if lyric { "Lyric Video" } else { "Official Music Video" };
    let t = if artist.trim().is_empty() { format!("{} ({kind})", song.trim()) } else { format!("{} - {} ({kind})", artist.trim(), song.trim()) };
    t.chars().take(TITLE_MAX).collect()
}

fn mentions(hay: &str, needle: &str) -> bool {
    let norm = |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let n = norm(needle);
    n.is_empty() || norm(hay).contains(&n)
}

/// Makes sure the title, description and tags name the artist and song (the AI sometimes
/// writes a generic "creative showcase" when it doesn't see them).
pub fn ensure_identity(d: &mut Details, lyric: bool) {
    let (artist, song) = (d.artist.trim().to_string(), d.song.trim().to_string());
    if song.is_empty() {
        return;
    }
    if !mentions(&d.title, &song) || !mentions(&d.title, &artist) {
        d.title = standard_title(&artist, &song, lyric);
    }
    if !mentions(&d.description, &song) || !mentions(&d.description, &artist) {
        let kind = if lyric { "the lyric video" } else { "the official music video" };
        let by = if artist.is_empty() { String::new() } else { format!(" by {artist}") };
        d.description = format!("\"{song}\"{by} – {kind}.\n\n{}", d.description.trim_start());
        while d.description.len() > DESCRIPTION_MAX_BYTES {
            d.description.pop();
        }
    }
    let mut tags = tag_list(&d.tags);
    let mut front: Vec<String> = Vec::new();
    for t in [artist.clone(), song.clone(), format!("{artist} {song}").trim().to_string()] {
        if !t.is_empty() && !tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) && !front.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
            front.push(t);
        }
    }
    front.extend(tags.drain(..));
    while tags_length(&front) > TAGS_MAX {
        front.pop();
    }
    d.tags = front.join(", ");
}

/// [`suggest_with`] with no project folder to read.
pub fn suggest(project: &Project, keep: &Details) -> Details {
    suggest_with(project, keep, &[])
}

/// Free first draft of the details from the project: title from its name, a description with
/// chapters and lyrics, tags from the title, Music when it has a song, the AI disclosure
/// when it uses AI footage, and its thumbnail. The user's choices (kids, visibility) are kept.
///
/// `dirs` are folders to read the artist, song and story from (the project's and the video's):
/// with them the title is "Artist - Song (Official Music Video)" and the description opens with
/// the song, artist and logline.
pub fn suggest_with(project: &Project, keep: &Details, dirs: &[PathBuf]) -> Details {
    let facts = song_facts(dirs);
    let artist = if keep.artist.trim().is_empty() { facts.artist.clone() } else { keep.artist.trim().to_string() };
    let song = if keep.song.trim().is_empty() { facts.song.clone() } else { keep.song.trim().to_string() };
    let genre = if keep.genre.trim().is_empty() { facts.genre.clone() } else { keep.genre.clone() };
    let story = if facts.story.is_empty() { keep.story.clone() } else { facts.story.clone() };
    let lyric = project.name.to_ascii_lowercase().contains("lyric");
    let title: String = if song.is_empty() { clean_title(&project.name).chars().take(TITLE_MAX).collect() } else { standard_title(&artist, &song, lyric) };
    let mut description = String::new();
    if song.is_empty() {
        description.push_str(&title);
    } else {
        let by = if artist.is_empty() { String::new() } else { format!(" by {artist}") };
        description.push_str(&format!("\"{song}\"{by} – {}.", if lyric { "the lyric video" } else { "the official music video" }));
        if !story.is_empty() {
            description.push_str("\n\n");
            description.push_str(&sentences(&story, 300));
        }
    }
    let ch = chapters(project);
    if !ch.is_empty() {
        description.push_str("\n\n");
        for (s, n) in &ch {
            description.push_str(&format!("{} {}\n", timestamp(*s), n));
        }
    }
    let mut lyrics = lyric_lines(project);
    if lyrics.is_empty() {
        lyrics = facts.lyrics.clone();
    }
    if !lyrics.is_empty() {
        description.push_str(if ch.is_empty() { "\n\nLyrics:\n" } else { "\nLyrics:\n" });
        for l in &lyrics {
            if description.len() + l.len() + 1 > DESCRIPTION_MAX_BYTES - 40 {
                description.push_str("…\n");
                break;
            }
            description.push_str(l);
            description.push('\n');
        }
    }
    let lower = title.to_ascii_lowercase();
    let mut tags: Vec<String> = Vec::new();
    if !song.is_empty() {
        for t in [artist.clone(), song.clone(), format!("{artist} {song}").trim().to_string()] {
            if !t.is_empty() {
                tags.push(t);
            }
        }
        // "Sexy R&B / soul" → "Sexy R&B", "soul", and "R&B music" style search phrases.
        for g in genre.split('/').map(str::trim).filter(|g| g.chars().count() > 1) {
            tags.push(g.to_string());
            let core = g.split_whitespace().last().unwrap_or(g);
            tags.push(format!("{core} music"));
        }
    }
    // Without a known song, the title's words are the best guess at search terms.
    for part in title.split([' ', '-', '–', '|', '(', ')']).map(str::trim).filter(|_| song.is_empty()) {
        if part.chars().count() > 2 && !["the", "and", "video", "music", "lyric", "official"].contains(&part.to_ascii_lowercase().as_str()) {
            tags.push(part.to_string());
        }
    }
    let has_song = !project.music.is_empty() || !song.is_empty();
    if lower.contains("lyric") {
        tags.push("lyric video".into());
        tags.push("lyrics".into());
    } else if has_song {
        tags.push("music video".into());
    }
    if has_song {
        tags.push("new music".into());
    }
    let mut tag_str = tag_list(&tags.join(", ")).join(", ");
    while tags_length(&tag_list(&tag_str)) > TAGS_MAX {
        let mut l = tag_list(&tag_str);
        l.pop();
        tag_str = l.join(", ");
    }
    Details {
        title,
        description: description.trim_end().to_string(),
        tags: tag_str,
        category: if has_song { "10".into() } else { keep.category.clone() },
        synthetic: uses_ai_media(project) || keep.synthetic,
        thumbnail: project.thumbnail.clone().filter(|t| t.is_file() && validate_thumb(t)).or_else(|| keep.thumbnail.clone()),
        artist,
        song,
        genre,
        story,
        ..keep.clone()
    }
}

fn validate_thumb(t: &Path) -> bool {
    let ok_ext = matches!(t.extension().and_then(|x| x.to_str()).map(str::to_ascii_lowercase).as_deref(), Some("jpg" | "jpeg" | "png"));
    ok_ext && std::fs::metadata(t).map(|m| m.len() <= THUMBNAIL_MAX_BYTES).unwrap_or(false)
}

/// Drafts the title, description and tags with the editor model (≈ 1¢, recorded in the cost
/// report), starting from [`suggest`]'s draft so chapters and lyrics stay accurate.
pub fn write_with_ai(project: &Project, draft: &Details) -> Result<Details> {
    let settings = crate::ai::openrouter::AiSettings::load();
    let client = crate::ai::openrouter::Client::from_settings(&settings)?;
    let schema = json!({
        "type": "object",
        "properties": {
            "title": { "type": "string" },
            "keywords": { "type": "array", "items": { "type": "string" } },
            "description": { "type": "string" },
            "tags": { "type": "array", "items": { "type": "string" } }
        },
        "required": ["title", "keywords", "description", "tags"],
        "additionalProperties": false
    });
    let lyric = project.name.to_ascii_lowercase().contains("lyric");
    let mut lyrics = lyric_lines(project);
    if lyrics.is_empty() {
        lyrics = draft.description.split_once("Lyrics:").map(|(_, l)| l.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()).unwrap_or_default();
    }
    let facts = json!({
        "artist": draft.artist.trim(),
        "song_title": draft.song.trim(),
        "genre": draft.genre.trim(),
        "story": draft.story.trim(),
        "video_type": if lyric { "lyric video" } else { "official music video" },
        "required_title": if draft.song.trim().is_empty() { String::new() } else { standard_title(&draft.artist, &draft.song, lyric) },
        "project_name": project.name,
        "duration_seconds": project.duration().round(),
        "draft_title": draft.title,
        "draft_description": draft.description,
        "draft_tags": draft.tags,
        "lyrics": lyrics,
        "uses_ai_visuals": uses_ai_media(project),
    });
    let messages = json!([
        { "role": "system", "content": "You write YouTube upload details for a video creator. Return JSON with title, keywords, description and tags.\n\
- Accuracy first: the video is exactly what artist, song_title, genre, video_type, story and lyrics say. Name the artist and the song. Never write a generic title or description (\"creative showcase\", \"work in progress\", \"original project\"), and never call it a preview or work in progress. If required_title is given, use it as the title exactly.\n\
- Keywords: from the artist, song, genre, story and lyrics, pick the 5–8 phrases people would actually search for this video (artist, song, genre, mood, the story's images), most important first.\n\
- Title: under 70 characters, containing the main keyword, compelling and accurate, the artist and song name first when known (e.g. \"Artist - Song (Official Music Video)\"). No clickbait, no emoji spam, never use < or >.\n\
- Description: 2–3 short opening lines that hook the viewer and say what the video is, using the main keyword in the first sentence and 3–5 of the keywords naturally (no keyword lists, no stuffing; the first two lines show in search), then keep the draft's chapter list (timestamps exactly as given, first 0:00) and lyrics unchanged if present. Add 3–5 relevant hashtags on the last line. Under 4500 characters. Never use < or >. Don't invent facts (release dates, labels, links, credits) that aren't in the input.\n\
- Tags: 10–20 search phrases people would type, most specific first, together under 450 characters.\n\
If uses_ai_visuals is true, you may say the visuals were created with AI." },
        { "role": "user", "content": facts.to_string() }
    ]);
    let (v, _usage) = client.chat_json(&settings.edit_model, messages, "youtube_details", schema)?;
    let title: String = v["title"].as_str().unwrap_or(&draft.title).replace(['<', '>'], "").chars().take(TITLE_MAX).collect();
    let mut description = v["description"].as_str().unwrap_or(&draft.description).replace(['<', '>'], "");
    while description.len() > DESCRIPTION_MAX_BYTES {
        description.pop();
    }
    let tags: Vec<String> = v["tags"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default();
    let mut tags = tag_list(&tags.join(", "));
    while tags_length(&tags) > TAGS_MAX {
        tags.pop();
    }
    let keywords: Vec<String> = v["keywords"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.trim().replace(['<', '>'], ""))).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let mut out = Details { title, description, tags: tags.join(", "), keywords: keywords.join(", "), ..draft.clone() };
    ensure_identity(&mut out, lyric);
    Ok(out)
}

// ── uploading ────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
pub struct Published {
    pub id: String,
    pub title: String,
    /// What YouTube says about the upload ("uploaded", "processed", …).
    pub status: String,
    /// Shown after the upload, e.g. a thumbnail YouTube refused.
    pub warnings: Vec<String>,
}

impl Published {
    pub fn watch_url(&self) -> String {
        format!("https://youtu.be/{}", self.id)
    }
    pub fn studio_url(&self) -> String {
        format!("https://studio.youtube.com/video/{}/edit", self.id)
    }
}

/// True when the saved account may upload to YouTube.
pub fn ready() -> bool {
    google::load().can(SCOPE_YOUTUBE)
}

/// Uploads `video` with `details`, then sets the thumbnail. `Ok(None)` when cancelled.
pub fn upload(video: &Path, details: &Details, cancel: &AtomicBool, report: &mut dyn FnMut(f32, &str)) -> Result<Option<Published>> {
    let problems = validate(details, Some(video), localtime::now_unix());
    if !problems.is_empty() {
        bail!("{}", problems.join(" "));
    }
    let account = google::load();
    if !account.can(SCOPE_YOUTUBE) {
        bail!("connect YouTube first (File > ▶ Upload to YouTube…)");
    }
    let size = std::fs::metadata(video).with_context(|| format!("reading {}", video.display()))?.len();
    report(0.0, "Connecting to YouTube…");
    let token = google::access_token(&account, SCOPE_YOUTUBE)?;
    let mut body = resource(details)?;
    let url_for = |parts: &str| format!("{UPLOAD_API}/videos?uploadType=resumable&part={parts}&notifySubscribers={}", details.notify_subscribers && details.visibility == Visibility::Public);
    let mut warnings = Vec::new();
    let mut progress = |n: u64| report(if size > 0 { 0.97 * n as f32 / size as f32 } else { 0.97 }, &format!("Uploading {} of {}", google::size_label(n), google::size_label(size)));
    let mime = crate::gdrive::mime_for(video);
    let mut up = if details.paid_promotion {
        match Resumable::start(&account, SCOPE_YOUTUBE, token.clone(), &url_for("snippet,status,paidProductPlacementDetails"), &body, mime, Some(size), cancel, &mut progress) {
            Ok(up) => up,
            Err(_) => {
                // Not accepted through the API here: upload without it and say so.
                if let Some(o) = body.as_object_mut() {
                    o.remove("paidProductPlacementDetails");
                }
                warnings.push("YouTube didn't take the paid-promotion setting through the API: tick \"Includes paid promotion\" in YouTube Studio → Details → Show more.".to_string());
                Resumable::start(&account, SCOPE_YOUTUBE, token, &url_for("snippet,status"), &body, mime, Some(size), cancel, &mut progress)?
            }
        }
    } else {
        Resumable::start(&account, SCOPE_YOUTUBE, token, &url_for("snippet,status"), &body, mime, Some(size), cancel, &mut progress)?
    };
    let mut f = std::fs::File::open(video)?;
    if let Err(e) = std::io::copy(&mut f, &mut up) {
        up.abort();
        return if cancel.load(Ordering::Relaxed) { Ok(None) } else { Err(e.into()) };
    }
    let token = up.token().to_string();
    let v = match up.finish() {
        Ok(v) => v,
        Err(_) if cancel.load(Ordering::Relaxed) => return Ok(None),
        Err(e) => return Err(e),
    };
    let id = v["id"].as_str().ok_or_else(|| anyhow!("YouTube didn't return the video's id"))?.to_string();
    if let Some(thumb) = &details.thumbnail {
        report(0.98, "Setting the thumbnail…");
        if let Err(e) = set_thumbnail(&token, &id, thumb) {
            warnings.push(format!("The video is up, but YouTube didn't take the thumbnail: {e:#}. Custom thumbnails need a verified channel (youtube.com/verify); you can add it in YouTube Studio."));
        }
    }
    let wanted_public = matches!(details.visibility, Visibility::Public | Visibility::Unlisted | Visibility::Scheduled);
    let got = v["status"]["privacyStatus"].as_str().unwrap_or("");
    if wanted_public && got == "private" && details.visibility != Visibility::Scheduled {
        warnings.push("YouTube kept the video private. Videos uploaded through a Google Cloud project that hasn't passed YouTube's API audit stay private; change it in YouTube Studio if it lets you, or apply for the audit.".into());
    }
    report(1.0, "Done");
    Ok(Some(Published {
        id,
        title: v["snippet"]["title"].as_str().unwrap_or(&details.title).to_string(),
        status: v["status"]["uploadStatus"].as_str().unwrap_or("uploaded").to_string(),
        warnings,
    }))
}

fn set_thumbnail(token: &str, video_id: &str, path: &Path) -> Result<()> {
    let bytes = std::fs::read(path)?;
    google::agent()
        .post(&format!("{UPLOAD_API}/thumbnails/set?videoId={}&uploadType=media", enc(video_id)))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", crate::gdrive::mime_for(path))
        .send_bytes(&bytes)
        .map_err(google::api_error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MediaItem, MediaKind};

    fn ok_details() -> Details {
        Details { title: "Falling Deeper (Lyric Video)".into(), made_for_kids: Some(false), ..Default::default() }
    }

    #[test]
    fn validation() {
        let dir = std::env::temp_dir().join(format!("rc-yt-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = dir.join("v.mp4");
        std::fs::write(&video, b"x").unwrap();
        let now = 1_795_000_000;
        assert!(validate(&ok_details(), Some(&video), now).is_empty());
        assert_eq!(validate(&ok_details(), None, now).len(), 1);

        let mut d = ok_details();
        d.made_for_kids = None;
        assert!(validate(&d, Some(&video), now)[0].contains("made for kids"));
        d = ok_details();
        d.title = "x".repeat(101);
        assert!(validate(&d, Some(&video), now)[0].contains("101"));
        d = ok_details();
        d.description = "a <b> c".into();
        assert!(validate(&d, Some(&video), now)[0].contains("< or >"));
        d = ok_details();
        d.tags = (0..60).map(|i| format!("tag number {i}")).collect::<Vec<_>>().join(",");
        assert!(validate(&d, Some(&video), now)[0].contains("tags"));
        d = ok_details();
        d.visibility = Visibility::Scheduled;
        d.publish_at = "2020-01-01 10:00".into();
        assert!(validate(&d, Some(&video), now)[0].contains("15 minutes"));
        d.publish_at = "next week".into();
        assert!(validate(&d, Some(&video), now)[0].starts_with("Publish time"));
        d.publish_at = localtime::LocalTime::from_unix(now + 86400).to_input();
        assert!(validate(&d, Some(&video), now).is_empty());
        d.thumbnail = Some(dir.join("thumb.gif"));
        assert_eq!(validate(&d, Some(&video), now).len(), 2, "missing and not JPG/PNG");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tags_count_like_youtube() {
        let t = tag_list(" #lyrics, Falling Deeper ,lyrics, r&b ,, ");
        assert_eq!(t, vec!["lyrics", "Falling Deeper", "r&b"]);
        // 6 + (14 + 2 quotes) + 3 + 2 commas
        assert_eq!(tags_length(&t), 27);
    }

    #[test]
    fn products_in_the_details() {
        use crate::affiliate::{AffiliateSettings, Appearance, Product};
        let mut p = Project::default();
        let s = AffiliateSettings { amazon_tag: "aidanb-20".into(), ..Default::default() };
        let mut d = ok_details();
        d.description = "A love song.\n\n#AidanB".into();
        assert!(product_problems(&d, &p, &s).is_empty(), "no products, nothing to check");
        p.shop.products.push(Product { id: 50, name: "Coupes".into(), link: "https://www.amazon.com/dp/B000000002".into(), appearances: vec![Appearance::Span { start: 61.0, end: 65.0 }], paid: true, ..Default::default() });
        assert_eq!(product_problems(&d, &p, &s).len(), 2, "disclosure and paid box");
        assert_eq!(insert_products(&mut d, &p, &s), 0);
        assert!(d.paid_promotion);
        assert!(d.description.starts_with(crate::affiliate::AMAZON_DISCLOSURE));
        let e = product_problems(&d, &p, &s);
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(e[0].contains("without your tracking ID"));
        p.shop.products[0].link = "https://www.amazon.com/dp/B000000002?tag=aidanb-20".into();
        insert_products(&mut d, &p, &s);
        assert!(product_problems(&d, &p, &s).is_empty(), "{}", d.description);
        assert_eq!(d.description.matches("Featured in this video").count(), 1);
        assert!(d.description.contains("1:01 Coupes – https://www.amazon.com/dp/B000000002?tag=aidanb-20"));
        assert_eq!(resource(&d).unwrap()["paidProductPlacementDetails"]["hasPaidProductPlacement"], true);
        d.paid_promotion = false;
        assert!(resource(&d).unwrap().get("paidProductPlacementDetails").is_none());
    }

    #[test]
    fn resource_for_scheduled_upload() {
        let mut d = ok_details();
        d.tags = "a, b".into();
        d.category = "10".into();
        d.language = "en".into();
        d.synthetic = true;
        d.visibility = Visibility::Scheduled;
        d.publish_at = "2030-06-01 18:00".into();
        let r = resource(&d).unwrap();
        assert_eq!(r["snippet"]["tags"], json!(["a", "b"]));
        assert_eq!(r["snippet"]["defaultAudioLanguage"], "en");
        assert_eq!(r["status"]["privacyStatus"], "private");
        assert_eq!(r["status"]["containsSyntheticMedia"], true);
        assert_eq!(r["status"]["selfDeclaredMadeForKids"], false);
        let at = r["status"]["publishAt"].as_str().unwrap();
        assert_eq!(localtime::parse_rfc3339(at), Some(localtime::LocalTime::parse("2030-06-01 18:00").unwrap().to_unix()));
        d.visibility = Visibility::Unlisted;
        let r = resource(&d).unwrap();
        assert_eq!(r["status"]["privacyStatus"], "unlisted");
        assert!(r["status"].get("publishAt").is_none());
    }

    #[test]
    fn suggestion_from_project() {
        let mut p = Project::default();
        p.name = "Falling Deeper - lyric video".into();
        p.media.push(MediaItem {
            id: 1,
            path: PathBuf::from("C:/Videos/RustCut AI/Falling Deeper music video/music-video-x/shot-01.png"),
            name: "shot-01.png".into(),
            kind: MediaKind::Image,
            duration: 0.0,
            width: 1,
            height: 1,
            fps: 0.0,
            has_audio: false,
        });
        let keep = Details { made_for_kids: Some(false), visibility: Visibility::Unlisted, ..Default::default() };
        let d = suggest(&p, &keep);
        assert_eq!(d.title, "Falling Deeper - lyric video");
        assert!(d.synthetic, "AI stills > disclosure");
        assert_eq!(d.made_for_kids, Some(false));
        assert_eq!(d.visibility, Visibility::Unlisted);
        let tags = tag_list(&d.tags);
        assert!(tags.contains(&"Falling".to_string()) && tags.contains(&"lyric video".to_string()), "{tags:?}");
        assert_eq!(timestamp(65.0), "1:05");
        assert_eq!(timestamp(3723.0), "1:02:03");
    }

    #[test]
    fn reads_the_artist_and_song() {
        let (a, s, rest) = parse_heading("# AIDAN B. – \"Champagne Dreams\"").unwrap();
        assert_eq!((a.as_str(), s.as_str(), rest.as_str()), ("Aidan B.", "Champagne Dreams", ""));
        let (a, s, rest) = parse_heading("AIDAN B. – \"Champagne Dreams\". Sexy R&B / soul, 76 BPM. High above the city, he waits.").unwrap();
        assert_eq!((a.as_str(), s.as_str()), ("Aidan B.", "Champagne Dreams"));
        assert_eq!(genre_of(&rest), "Sexy R&B / soul");
        let (_, s, rest) = parse_heading("Aishyla – “Bond Money” (remix). Trap soul, 130 BPM.").unwrap();
        assert_eq!(s, "Bond Money");
        assert_eq!(genre_of(&rest), "Trap soul");
        assert!(parse_heading("LOOK: luxury nightlife").is_none());

        let dir = std::env::temp_dir().join(format!("rc-yt-facts-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("treatment.md"), "# AIDAN B. – \"Champagne Dreams\"\nSexy R&B / soul · 76 BPM · 3:25\n\n## Logline\nHigh above the city, Aidan B. has the condo.\nOne golden night out.\n\n## Concept\nx").unwrap();
        std::fs::write(dir.join("lyrics.txt"), "[Verse 1]\nI'm feeling alive\n\n[Chorus]\nChampagne dreams").unwrap();
        let f = song_facts(&[dir.clone()]);
        assert_eq!((f.artist.as_str(), f.song.as_str(), f.genre.as_str()), ("Aidan B.", "Champagne Dreams", "Sexy R&B / soul"));
        assert_eq!(f.story, "High above the city, Aidan B. has the condo. One golden night out.");
        assert_eq!(f.lyrics, vec!["I'm feeling alive", "Champagne dreams"]);

        let mut p = Project::default();
        p.name = "Champagne Dreams v2".into();
        let d = suggest_with(&p, &Details::default(), &[dir.clone()]);
        assert_eq!(d.title, "Aidan B. - Champagne Dreams (Official Music Video)");
        assert!(d.description.starts_with("\"Champagne Dreams\" by Aidan B. – the official music video.\n\nHigh above the city"), "{}", d.description);
        assert!(d.description.contains("I'm feeling alive"));
        assert_eq!(d.category, "10");
        assert!(tag_list(&d.tags).starts_with(&["Aidan B.".to_string(), "Champagne Dreams".to_string(), "Aidan B. Champagne Dreams".to_string()]), "{}", d.tags);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn generic_ai_text_is_corrected() {
        let mut d = Details {
            title: "Creative Showcase - Work in Progress | Original Project".into(),
            description: "Welcome to this creative showcase.".into(),
            tags: "creative showcase, work in progress".into(),
            artist: "Aidan B.".into(),
            song: "Champagne Dreams".into(),
            ..Default::default()
        };
        ensure_identity(&mut d, false);
        assert_eq!(d.title, "Aidan B. - Champagne Dreams (Official Music Video)");
        assert!(d.description.starts_with("\"Champagne Dreams\" by Aidan B."));
        assert!(d.tags.starts_with("Aidan B., Champagne Dreams, Aidan B. Champagne Dreams, creative showcase"));
        // A good AI title is kept.
        let mut ok = Details { title: "Aidan B. – Champagne Dreams (Official Video) | R&B".into(), description: "Champagne Dreams by Aidan B.".into(), artist: "Aidan B.".into(), song: "Champagne Dreams".into(), ..Default::default() };
        ensure_identity(&mut ok, false);
        assert_eq!(ok.title, "Aidan B. – Champagne Dreams (Official Video) | R&B");
    }

    /// Prints the free draft for a real project: `YT_PROJECT=<.rcproj> cargo test --lib youtube_suggest_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn youtube_suggest_live() {
        let path = std::env::var("YT_PROJECT").expect("YT_PROJECT=<.rcproj>");
        let p = Project::load(Path::new(&path)).unwrap();
        let dirs: Vec<PathBuf> = Path::new(&path).parent().map(|d| vec![d.to_path_buf()]).unwrap_or_default();
        let d = suggest_with(&p, &Details::default(), &dirs);
        eprintln!("ARTIST: {}  SONG: {}  GENRE: {}\nSTORY: {}", d.artist, d.song, d.genre, d.story);
        eprintln!("TITLE: {}
CATEGORY: {}  SYNTHETIC: {}  THUMB: {:?}
TAGS: {}
--- DESCRIPTION ---
{}", d.title, d.category, d.synthetic, d.thumbnail, d.tags, d.description);
    }

    /// REAL UPLOAD to the connected channel: `YT_VIDEO=<mp4> YT_DETAILS=<details.json>
    /// [YT_HOLD_HOURS=24] cargo test --lib youtube_upload_live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn youtube_upload_live() {
        let video = std::env::var("YT_VIDEO").expect("YT_VIDEO");
        let mut d: Details = serde_json::from_str(&std::fs::read_to_string(std::env::var("YT_DETAILS").expect("YT_DETAILS")).unwrap()).unwrap();
        if d.visibility == Visibility::Scheduled && d.publish_at.is_empty() {
            let hours: i64 = std::env::var("YT_HOLD_HOURS").ok().and_then(|h| h.parse().ok()).unwrap_or(24);
            d.publish_at = localtime::LocalTime::from_unix(localtime::now_unix() + hours * 3600 + 120).to_input();
        }
        eprintln!("publish at: {}", d.publish_at);
        let cancel = AtomicBool::new(false);
        let mut last = -1;
        let out = upload(Path::new(&video), &d, &cancel, &mut |p, s| {
            let n = (p * 10.0) as i32;
            if n != last {
                last = n;
                eprintln!("  {s}");
            }
        })
        .unwrap()
        .expect("not cancelled");
        eprintln!("VIDEO ID: {}\nWATCH: {}\nSTUDIO: {}\nSTATUS: {}\nWARNINGS: {:?}", out.id, out.watch_url(), out.studio_url(), out.status, out.warnings);
    }
}
