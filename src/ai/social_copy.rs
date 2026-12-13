//! Post copy and frame picking for social assets, with a free local engine (Ollama)
//! or a cloud one (OpenRouter).
//!
//! - `write_copy`: thumbnail headlines, a YouTube title / description / tags, and
//!   captions with hashtags for Instagram, TikTok, Facebook and X, cut to each
//!   platform's limits by `enforce_limits` (models don't count characters well).
//! - `pick_frames`: a vision model scores frames of the finished edit as thumbnail
//!   backgrounds (face, expression, sharpness, room for a headline).

use super::openrouter::{self, AiSettings, Client};
use crate::model::{Project, TrackKind};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Who does the thinking.
#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    /// Ollama on this computer: free, offline, private.
    Local { url: String, model: String },
    /// OpenRouter (about a cent a run).
    Cloud { model: String },
}

impl Engine {
    pub fn is_free(&self) -> bool {
        matches!(self, Engine::Local { .. })
    }

    pub fn label(&self) -> String {
        match self {
            Engine::Local { model, .. } => format!("Ollama {model} (free)"),
            Engine::Cloud { model } => format!("{model} (cloud)"),
        }
    }

    /// The configured engine for writing: "local" uses `local_model`, "cloud" `edit_model`.
    pub fn for_text(settings: &AiSettings, which: &str) -> Engine {
        if which == "cloud" {
            Engine::Cloud { model: settings.edit_model.clone() }
        } else {
            Engine::Local { url: settings.ollama_url.clone(), model: settings.local_model.clone() }
        }
    }

    /// The configured engine for looking at frames: a local vision model if one is
    /// installed (`None` if Ollama has none), or the cloud `vision_model`.
    pub fn for_vision(settings: &AiSettings, which: &str) -> Option<Engine> {
        if which == "cloud" {
            return Some(Engine::Cloud { model: settings.vision_model.clone() });
        }
        let url = &settings.ollama_url;
        let has_vision = |m: &str| super::copilot::ollama_has_vision(url, m);
        if has_vision(&settings.local_model) && !is_cloud_model(&settings.local_model) {
            return Some(Engine::Local { url: url.clone(), model: settings.local_model.clone() });
        }
        // Prefer a dedicated vision-language model (qwen3-vl), never an Ollama cloud one.
        let mut models: Vec<String> = super::local::Decider::models(url).ok()?.into_iter().filter(|m| !is_cloud_model(m)).collect();
        models.sort_by_key(|m| !m.to_lowercase().contains("vl"));
        let model = models.into_iter().find(|m| has_vision(m))?;
        Some(Engine::Local { url: url.clone(), model })
    }
}

/// Ollama models that run on Ollama's servers (`kimi-k2.5:cloud`, `gpt-oss:120b-cloud`).
pub fn is_cloud_model(m: &str) -> bool {
    m.ends_with(":cloud") || m.ends_with("-cloud")
}

/// What the copy is about.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Brief {
    pub project_name: String,
    pub duration_seconds: f64,
    pub lyrics: Vec<String>,
    pub notes: String,
    pub brand_name: String,
    pub handle: String,
    pub headline: String,
    pub draft_title: String,
}

impl Brief {
    pub fn from_project(project: &Project, notes: &str, brand_name: &str, handle: &str, headline: &str) -> Brief {
        let draft = crate::youtube::suggest(project, &crate::youtube::Details::default());
        let mut lyrics = crate::youtube::lyric_lines(project);
        lyrics.truncate(60);
        Brief {
            project_name: project.name.clone(),
            duration_seconds: project.duration().round(),
            lyrics,
            notes: notes.trim().to_string(),
            brand_name: brand_name.trim().to_string(),
            handle: handle.trim().to_string(),
            headline: headline.trim().to_string(),
            draft_title: draft.title,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct YouTubeCopy {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Caption {
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub hashtags: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Post {
    #[serde(default)]
    pub post: String,
}

/// Everything to paste when posting.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SocialCopy {
    /// Thumbnail headlines, 2–4 words each.
    #[serde(default)]
    pub headlines: Vec<String>,
    #[serde(default)]
    pub youtube: YouTubeCopy,
    #[serde(default)]
    pub instagram: Caption,
    #[serde(default)]
    pub tiktok: Caption,
    #[serde(default)]
    pub facebook: Post,
    #[serde(default)]
    pub x: Post,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
    /// USD (0 for Ollama).
    #[serde(default)]
    pub cost: f64,
}

// Platform limits (characters unless noted).
pub const YT_TITLE_MAX: usize = 100;
pub const YT_TITLE_IDEAL: usize = 60;
pub const YT_DESCRIPTION_MAX_BYTES: usize = 5000;
pub const YT_TAGS_MAX: usize = 500;
pub const IG_CAPTION_MAX: usize = 2200;
pub const IG_HASHTAGS_MAX: usize = 30;
pub const TIKTOK_CAPTION_MAX: usize = 4000;
pub const TIKTOK_HASHTAGS_MAX: usize = 5;
pub const FB_POST_MAX: usize = 5000;
pub const X_POST_MAX: usize = 280;
pub const HEADLINE_WORDS_MAX: usize = 4;

pub fn schema() -> Value {
    let caption = json!({ "type": "object", "properties": { "caption": { "type": "string" }, "hashtags": { "type": "array", "items": { "type": "string" } } }, "required": ["caption", "hashtags"], "additionalProperties": false });
    let post = json!({ "type": "object", "properties": { "post": { "type": "string" } }, "required": ["post"], "additionalProperties": false });
    json!({
        "type": "object",
        "properties": {
            "headlines": { "type": "array", "items": { "type": "string" } },
            "youtube": { "type": "object", "properties": {
                "title": { "type": "string" }, "description": { "type": "string" },
                "tags": { "type": "array", "items": { "type": "string" } }
            }, "required": ["title", "description", "tags"], "additionalProperties": false },
            "instagram": caption, "tiktok": caption, "facebook": post, "x": post
        },
        "required": ["headlines", "youtube", "instagram", "tiktok", "facebook", "x"],
        "additionalProperties": false
    })
}

pub const SYSTEM: &str = "You are a social media manager for a music artist or video creator. From the facts given, write the copy for posting one video. Return JSON only.\n\
- headlines: 5 thumbnail headlines, 2 to 4 words each, punchy, curiosity or emotion, no hashtags or emoji. If a headline is given in the facts, make it the first one.\n\
- youtube.title: under 60 characters, artist and song first when known, e.g. \"Artist - Song (Official Music Video)\". youtube.description: 2-3 short hook lines, then a call to subscribe. youtube.tags: 10-15 search phrases.\n\
- instagram.caption: 1-3 short lines with a call to action (link in bio, comment, share); instagram.hashtags: 5 relevant hashtags.\n\
- tiktok.caption: one short hook line; tiktok.hashtags: 3-5 hashtags.\n\
- facebook.post: 2-3 friendly lines with a call to watch.\n\
- x.post: under 240 characters including any hashtags.\n\
If the notes give a release or premiere date and time, say it in every caption and post (\"Premieres Fri Dec 18, 8 PM ET\"), not \"out now\".
Never invent facts (dates, links, labels, features) that aren't in the facts. Use the handle only if given. Keep it classy.";

/// The user message for `brief`.
pub fn facts(brief: &Brief) -> String {
    serde_json::to_string_pretty(brief).unwrap_or_default()
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max).collect();
    // Prefer to end on a word.
    match cut.rfind(char::is_whitespace) {
        Some(i) if i > max * 2 / 3 => cut[..i].trim_end().to_string(),
        _ => cut,
    }
}

/// "#Music Video!" → "#MusicVideo"; `None` if nothing is left.
pub fn normalize_hashtag(s: &str) -> Option<String> {
    let body: String = s.trim().trim_start_matches('#').chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
    (!body.is_empty()).then(|| format!("#{body}"))
}

fn clean_hashtags(tags: &[String], max: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // "#a #b" in one item is two hashtags; "R&B Music" is one.
    let parts: Vec<String> = tags
        .iter()
        .flat_map(|t| if t.contains('#') && t.trim().contains(char::is_whitespace) { t.split_whitespace().map(str::to_string).collect() } else { vec![t.clone()] })
        .collect();
    for t in parts {
        if let Some(h) = normalize_hashtag(&t) {
            if !out.iter().any(|o| o.eq_ignore_ascii_case(&h)) {
                out.push(h);
            }
        }
        if out.len() >= max {
            break;
        }
    }
    out
}

fn joined_len(caption: &str, tags: &[String]) -> usize {
    let t: usize = tags.iter().map(|t| t.chars().count() + 1).sum();
    caption.chars().count() + if tags.is_empty() { 0 } else { t + 1 }
}

/// Cuts everything to the platforms' limits and tidies it (hashtag form, duplicates,
/// headline length). Adds a warning for what was changed that the user should know.
pub fn enforce_limits(c: &mut SocialCopy) {
    // Headlines: trimmed, at most 4 words, unique, at most 5.
    let mut heads: Vec<String> = Vec::new();
    for h in &c.headlines {
        let words: Vec<&str> = h.split_whitespace().filter(|w| !w.starts_with('#')).collect();
        let h = words.iter().take(HEADLINE_WORDS_MAX).copied().collect::<Vec<_>>().join(" ").trim_matches(|ch: char| ch == '"' || ch == '\'').to_string();
        if !h.is_empty() && !heads.iter().any(|o| o.eq_ignore_ascii_case(&h)) {
            heads.push(h);
        }
    }
    heads.truncate(5);
    c.headlines = heads;

    // YouTube.
    let yt = &mut c.youtube;
    yt.title = truncate_chars(&yt.title.replace(['<', '>'], "").replace('\n', " "), YT_TITLE_MAX);
    if yt.title.chars().count() > YT_TITLE_IDEAL {
        c.warnings.push(format!("the YouTube title is {} characters; under {YT_TITLE_IDEAL} shows in full on phones", yt.title.chars().count()));
    }
    yt.description = yt.description.replace(['<', '>'], "");
    while yt.description.len() > YT_DESCRIPTION_MAX_BYTES {
        yt.description.pop();
    }
    let mut tags: Vec<String> = Vec::new();
    for t in &yt.tags {
        let t = t.trim().trim_start_matches('#').replace(['<', '>', ','], "");
        if !t.is_empty() && !tags.iter().any(|o: &String| o.eq_ignore_ascii_case(&t)) {
            tags.push(t);
        }
    }
    while !tags.is_empty() && tags.iter().map(|t| t.chars().count() + if t.contains(' ') { 2 } else { 0 }).sum::<usize>() + tags.len() - 1 > YT_TAGS_MAX {
        tags.pop();
    }
    yt.tags = tags;

    // Instagram and TikTok: hashtags in #form, capped, and the caption cut so the
    // caption plus its hashtags fit.
    for (cap, max_tags, max_len) in [(&mut c.instagram, IG_HASHTAGS_MAX, IG_CAPTION_MAX), (&mut c.tiktok, TIKTOK_HASHTAGS_MAX, TIKTOK_CAPTION_MAX)] {
        cap.hashtags = clean_hashtags(&cap.hashtags, max_tags);
        let tags_len = joined_len("", &cap.hashtags);
        cap.caption = truncate_chars(cap.caption.trim(), max_len.saturating_sub(tags_len));
    }
    c.facebook.post = truncate_chars(c.facebook.post.trim(), FB_POST_MAX);
    if c.x.post.chars().count() > X_POST_MAX {
        c.warnings.push(format!("the X post was {} characters; cut to {X_POST_MAX}", c.x.post.chars().count()));
        c.x.post = truncate_chars(c.x.post.trim(), X_POST_MAX);
    }
}

/// Parses a model's JSON answer into copy (missing parts stay empty) and enforces limits.
pub fn parse_copy(v: &Value) -> SocialCopy {
    let mut c: SocialCopy = serde_json::from_value(v.clone()).unwrap_or_default();
    c.warnings.clear();
    c.cost = 0.0;
    enforce_limits(&mut c);
    c
}

/// Writes the copy with `engine`.
pub fn write_copy(engine: &Engine, brief: &Brief) -> Result<SocialCopy> {
    let user = facts(brief);
    let (v, cost) = match engine {
        Engine::Local { url, model } => {
            let body = super::local::chat_body(model, SYSTEM, &user, &schema(), &[], 8192, 2048, 0.6);
            (super::local::chat_json(url, body, 900)?, 0.0)
        }
        Engine::Cloud { model } => {
            let client = Client::from_settings(&AiSettings::load())?;
            let messages = json!([{ "role": "system", "content": SYSTEM }, { "role": "user", "content": user }]);
            let (v, usage) = client.chat_json(model, messages, "social_copy", schema())?;
            (v, usage.cost)
        }
    };
    let mut c = parse_copy(&v);
    if !brief.headline.is_empty() && !c.headlines.iter().any(|h| h.eq_ignore_ascii_case(&brief.headline)) {
        c.headlines.insert(0, brief.headline.clone());
        c.headlines.truncate(5);
    }
    c.cost = cost;
    Ok(c)
}

/// Ready-to-paste text, one section per platform.
pub fn to_markdown(c: &SocialCopy) -> String {
    let tags = |t: &[String]| t.join(" ");
    let mut s = String::new();
    s.push_str("# Social copy\n\n## Thumbnail headlines\n");
    for h in &c.headlines {
        s.push_str(&format!("- {h}\n"));
    }
    s.push_str(&format!("\n## YouTube\n**Title:** {}\n\n**Description:**\n{}\n\n**Tags:** {}\n", c.youtube.title, c.youtube.description, c.youtube.tags.join(", ")));
    s.push_str(&format!("\n## Instagram\n{}\n\n{}\n", c.instagram.caption, tags(&c.instagram.hashtags)));
    s.push_str(&format!("\n## TikTok\n{}\n\n{}\n", c.tiktok.caption, tags(&c.tiktok.hashtags)));
    s.push_str(&format!("\n## Facebook\n{}\n", c.facebook.post));
    s.push_str(&format!("\n## X\n{}\n", c.x.post));
    if !c.warnings.is_empty() {
        s.push_str("\n## Notes\n");
        for w in &c.warnings {
            s.push_str(&format!("- {w}\n"));
        }
    }
    s
}

/// The text to paste for one platform ("youtube", "instagram", "tiktok", "facebook", "x").
pub fn platform_text(c: &SocialCopy, platform: &str) -> String {
    match platform.to_lowercase().as_str() {
        "youtube" => format!("{}\n\n{}\n\n{}", c.youtube.title, c.youtube.description, c.youtube.tags.join(", ")),
        "instagram" => format!("{}\n\n{}", c.instagram.caption, c.instagram.hashtags.join(" ")),
        "tiktok" => format!("{} {}", c.tiktok.caption, c.tiktok.hashtags.join(" ")),
        "facebook" => c.facebook.post.clone(),
        _ => c.x.post.clone(),
    }
}

/// Writes `copy.md` and `copy.json` into `dir`; returns the `.md` path.
pub fn save_copy(dir: &Path, c: &SocialCopy) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let md = dir.join("copy.md");
    std::fs::write(&md, to_markdown(c))?;
    std::fs::write(dir.join("copy.json"), serde_json::to_string_pretty(c)?)?;
    Ok(md)
}

// ── frame picking ────────────────────────────────────────────────────────────

/// A frame of the edit and how good a thumbnail background it makes (0–10).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FrameScore {
    pub t: f64,
    pub score: f64,
    pub reason: String,
}

/// Candidate times: the middle of each main-track clip, at most `max`, spread evenly.
pub fn candidates(project: &Project, max: usize) -> Vec<f64> {
    let main = project.tracks.iter().filter(|t| t.kind == TrackKind::Video).last();
    let mut times: Vec<f64> = main.map(|t| t.clips.iter().filter(|c| c.duration > 0.4).map(|c| c.start + c.duration / 2.0).collect()).unwrap_or_default();
    times.sort_by(f64::total_cmp);
    if times.is_empty() && project.duration() > 0.0 {
        let d = project.duration();
        times = (0..max.min(8)).map(|i| d * (i as f64 + 0.5) / max.min(8) as f64).collect();
    }
    if times.len() > max && max > 0 {
        let n = times.len();
        times = (0..max).map(|i| times[i * n / max]).collect();
    }
    times
}

const FRAME_PROMPT: &str = "These {n} images are frames from a music video, numbered 1 to {n} in order. Score each from 0 to 10 as the background of a YouTube or Instagram thumbnail: a sharp, well-lit, clearly visible face or subject; a strong expression or moment; striking colour; and some calmer space where a big headline can go. Motion blur, closed eyes, tiny or cut-off faces, and dark, muddy frames score low. Return JSON: frames = [{index, score, reason}] with a reason of at most 12 words.";

fn frames_schema() -> Value {
    json!({
        "type": "object",
        "properties": { "frames": { "type": "array", "items": { "type": "object", "properties": {
            "index": { "type": "integer" }, "score": { "type": "number" }, "reason": { "type": "string" }
        }, "required": ["index", "score", "reason"], "additionalProperties": false } } },
        "required": ["frames"], "additionalProperties": false
    })
}

/// Scores from one batch's answer (1-based indexes into `times`; scores out of 0–10,
/// or 0–100 normalised).
pub fn parse_scores(v: &Value, times: &[f64]) -> Vec<FrameScore> {
    let mut out = Vec::new();
    for f in v["frames"].as_array().into_iter().flatten() {
        let Some(i) = f["index"].as_u64().map(|i| i as usize).filter(|i| (1..=times.len()).contains(i)) else { continue };
        let mut score = f["score"].as_f64().unwrap_or(0.0);
        if score > 10.0 {
            score /= 10.0;
        }
        if out.iter().any(|o: &FrameScore| o.t == times[i - 1]) {
            continue;
        }
        out.push(FrameScore { t: times[i - 1], score: score.clamp(0.0, 10.0), reason: f["reason"].as_str().unwrap_or("").trim().to_string() });
    }
    out
}

/// The best `n`, highest score first (ties: earlier first).
pub fn top(mut scores: Vec<FrameScore>, n: usize) -> Vec<FrameScore> {
    scores.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.t.total_cmp(&b.t)));
    scores.truncate(n);
    scores
}

/// Renders candidate frames and has `engine` (a vision model) score them; returns the
/// best `n`. `None` engine: the candidates, unscored. Returns `Ok(None)` if cancelled.
pub fn pick_frames(project: &Project, engine: Option<&Engine>, n: usize, cancel: &AtomicBool, progress: &mut dyn FnMut(f32, &str)) -> Result<Option<(Vec<FrameScore>, f64)>> {
    let times = candidates(project, 24);
    if times.is_empty() {
        bail!("the timeline is empty");
    }
    let Some(engine) = engine else {
        return Ok(Some((times.iter().take(n.max(1) * 2).map(|&t| FrameScore { t, score: 0.0, reason: String::new() }).collect(), 0.0)));
    };
    let mut scores = Vec::new();
    let mut usd = 0.0;
    let batches: Vec<&[f64]> = times.chunks(6).collect();
    for (b, batch) in batches.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(None);
        }
        progress(b as f32 / batches.len() as f32, &format!("Looking at frames {}–{} of {}…", b * 6 + 1, b * 6 + batch.len(), times.len()));
        let mut jpegs = Vec::new();
        for &t in *batch {
            jpegs.push(crate::export::render_frame_jpeg(project, t, 384)?);
        }
        let text = FRAME_PROMPT.replace("{n}", &batch.len().to_string());
        let v = match engine {
            Engine::Local { url, model } => {
                let body = super::local::chat_body(model, "", &text, &frames_schema(), &jpegs, 8192, 1024, 0.1);
                super::local::chat_json(url, body, 900)?
            }
            Engine::Cloud { model } => {
                let client = Client::from_settings(&AiSettings::load())?;
                let mut parts = vec![json!({ "type": "text", "text": text })];
                parts.extend(jpegs.iter().map(|j| openrouter::jpeg_part(j)));
                let (v, usage) = client.chat_json(model, json!([{ "role": "user", "content": parts }]), "frames", frames_schema())?;
                usd += usage.cost;
                v
            }
        };
        scores.extend(parse_scores(&v, batch));
    }
    progress(1.0, "Done");
    Ok(Some((top(scores, n), usd)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(n: usize) -> String {
        "word ".repeat(n / 5 + 1).chars().take(n).collect()
    }

    #[test]
    fn limits_are_enforced() {
        let mut c = SocialCopy {
            headlines: vec!["Gold or red?".into(), "gold OR red?".into(), "She left him on read tonight again".into(), "#tag".into()],
            youtube: YouTubeCopy { title: long(140), description: "x".repeat(6000), tags: ["#Desire".to_string(), "desire".to_string()].into_iter().chain((0..80).map(|i| format!("music video tag {i}"))).collect() },
            instagram: Caption { caption: long(3000), hashtags: (0..40).map(|i| format!("tag{i}")).collect() },
            tiktok: Caption { caption: "Who wins?".into(), hashtags: vec!["#fyp".into(), "fyp".into(), "R&B Music".into(), "#newmusic".into(), "#a".into(), "#b".into(), "#c".into()] },
            facebook: Post { post: "Watch now".into() },
            x: Post { post: long(400) },
            ..Default::default()
        };
        enforce_limits(&mut c);
        assert_eq!(c.headlines, vec!["Gold or red?", "She left him on"]);
        assert!(c.youtube.title.chars().count() <= YT_TITLE_MAX);
        assert!(c.youtube.description.len() <= YT_DESCRIPTION_MAX_BYTES);
        let tag_len: usize = c.youtube.tags.iter().map(|t| t.chars().count() + if t.contains(' ') { 2 } else { 0 }).sum::<usize>() + c.youtube.tags.len() - 1;
        assert!(tag_len <= YT_TAGS_MAX);
        assert_eq!(c.youtube.tags.iter().filter(|t| t.eq_ignore_ascii_case("desire")).count(), 1);
        assert_eq!(c.instagram.hashtags.len(), IG_HASHTAGS_MAX);
        assert!(joined_len(&c.instagram.caption, &c.instagram.hashtags) <= IG_CAPTION_MAX);
        assert_eq!(c.tiktok.hashtags, vec!["#fyp", "#RBMusic", "#newmusic", "#a", "#b"]);
        assert!(c.x.post.chars().count() <= X_POST_MAX);
        assert!(c.warnings.iter().any(|w| w.contains("YouTube title")) && c.warnings.iter().any(|w| w.contains("X post")));
    }

    #[test]
    fn parses_a_model_answer() {
        let v = json!({
            "headlines": ["Gold or Red?", "Left on Seen"],
            "youtube": { "title": "Aidan B. - Desire (Official Music Video)", "description": "Two women. One choice.", "tags": ["aidan b", "desire"] },
            "instagram": { "caption": "Team gold or team red? 👇", "hashtags": ["#RnB", "NewMusic"] },
            "tiktok": { "caption": "Choose wisely", "hashtags": ["#fyp"] },
            "facebook": { "post": "Out now." },
            "x": { "post": "Desire is out now." }
        });
        let c = parse_copy(&v);
        assert_eq!(c.headlines.len(), 2);
        assert_eq!(c.instagram.hashtags, vec!["#RnB", "#NewMusic"]);
        assert!(c.warnings.is_empty());
        let md = to_markdown(&c);
        assert!(md.contains("## TikTok\nChoose wisely") && md.contains("**Tags:** aidan b, desire"));
        assert_eq!(platform_text(&c, "tiktok"), "Choose wisely #fyp");
        // Missing parts don't fail.
        assert_eq!(parse_copy(&json!({ "headlines": ["Hi"] })).youtube, YouTubeCopy::default());
    }

    #[test]
    fn scores_parse_and_rank() {
        let times = [1.0, 5.0, 9.0];
        let v = json!({ "frames": [
            { "index": 1, "score": 4, "reason": "blurry" },
            { "index": 2, "score": 85, "reason": "clear face, strong look" },
            { "index": 3, "score": 8.5, "reason": "neon colour" },
            { "index": 9, "score": 10, "reason": "no such frame" },
            { "index": 2, "score": 1, "reason": "duplicate" }
        ] });
        let s = parse_scores(&v, &times);
        assert_eq!(s.len(), 3);
        assert_eq!(s[1].score, 8.5);
        let best = top(s, 2);
        assert_eq!(best.iter().map(|f| f.t).collect::<Vec<_>>(), vec![5.0, 9.0]);
    }

    #[test]
    fn hashtags_normalise() {
        assert_eq!(normalize_hashtag(" #Music Video! "), Some("#MusicVideo".into()));
        assert_eq!(normalize_hashtag("#"), None);
        assert_eq!(clean_hashtags(&["#a #b".into(), "c".into()], 10), vec!["#a", "#b", "#c"]);
    }

    #[test]
    fn candidates_are_clip_middles_spread_evenly() {
        assert!(candidates(&Project::default(), 24).is_empty());
    }

    /// Writes real copy with a local model (free). Run with:
    /// `RUSTCUT_LOCAL_MODEL=qwen3:8b cargo test --lib social_copy_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn social_copy_live() {
        let model = std::env::var("RUSTCUT_LOCAL_MODEL").unwrap_or_else(|_| "qwen3:8b".into());
        let brief = Brief {
            project_name: "Aidan B. - Desire".into(),
            duration_seconds: 221.0,
            lyrics: vec!["I can't hide this desire".into(), "Gold or red, I have to choose".into()],
            notes: "R&B love triangle between Aishyla (gold dress) and Crystal (red dress). Premieres Friday Dec 18 at 8 PM ET.".into(),
            brand_name: "Aidan B.".into(),
            headline: "Gold or red?".into(),
            ..Default::default()
        };
        let engine = Engine::Local { url: super::super::local::DEFAULT_OLLAMA_URL.into(), model };
        let t = std::time::Instant::now();
        let c = write_copy(&engine, &brief).unwrap();
        println!("{:.0}s\n{}", t.elapsed().as_secs_f64(), to_markdown(&c));
        assert!(!c.headlines.is_empty() && !c.youtube.title.is_empty());
    }

    /// Scores frames of a real project with a local vision model (free, slow on CPU). Run with:
    /// `SOCIAL_PROJECT=<.rcproj> cargo test --lib pick_frames_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pick_frames_live() {
        let project = Project::load(Path::new(&std::env::var("SOCIAL_PROJECT").unwrap())).unwrap();
        let settings = AiSettings::default();
        let engine = Engine::for_vision(&settings, "local").expect("a vision model in Ollama");
        let t = std::time::Instant::now();
        let (best, _) = pick_frames(&project, Some(&engine), 4, &AtomicBool::new(false), &mut |p, m| println!("{:.0}% {m}", p * 100.0)).unwrap().unwrap();
        println!("{:.0}s with {}", t.elapsed().as_secs_f64(), engine.label());
        for f in &best {
            println!("{:7.2}s  {:.1}  {}", f.t, f.score, f.reason);
        }
        assert!(!best.is_empty());
    }
}
