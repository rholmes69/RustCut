//! Performance styles: named sets of lip-sync motion prompts, usually cleaned from a
//! director's analysis of a reference music video (see `/music-video-director`). Each
//! prompt is tagged with its song section, how big the movement is and the framing it
//! needs, so the right one can be picked for a clip. Built-in styles ship in
//! `assets/performance-styles/`; the user's own are JSON files in
//! `<config>/performance-styles/` (a file with a built-in's name replaces it).

use crate::ai::motion_suggest::{self, Signals};
use crate::model::{Id, Project};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const BUILTIN: &[&str] = &[include_str!("../../assets/performance-styles/heartfelt-soul.json")];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Framing {
    /// Chest-up or closer: no gestures above the chest or arms out wide.
    #[default]
    CloseUp,
    /// Waist up or wider: both hands in frame.
    Medium,
}

impl Framing {
    pub fn label(self) -> &'static str {
        match self {
            Framing::CloseUp => "close-up",
            Framing::Medium => "medium",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StylePrompt {
    pub title: String,
    /// verse, pre-chorus, chorus, bridge, intro, outro or any.
    #[serde(default = "any")]
    pub section: String,
    /// 1 small, 2 medium, 3 big movement.
    #[serde(default = "two")]
    pub intensity: u8,
    /// The tightest framing the prompt works in.
    #[serde(default)]
    pub framing: Framing,
    /// Body and face acting only (no mouth or camera lines): HeyGen's motion prompt.
    pub motion: String,
    /// The Seedance acting direction, with `<line 1>`, `<line 2>`, `<last line>` and
    /// `<held word>` filled from the lyrics under the clip.
    #[serde(default)]
    pub direction: String,
}

fn any() -> String {
    "any".into()
}

fn two() -> u8 {
    2
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    pub name: String,
    /// "female" or "male".
    #[serde(default = "female")]
    pub singer: String,
    #[serde(default)]
    pub description: String,
    /// The locked "What the new shot shows" block for close-ups (keyframes, reshoots).
    #[serde(default)]
    pub scene: String,
    /// The same scene as a medium shot, for the prompts that need hands in frame.
    #[serde(default)]
    pub scene_medium: String,
    pub prompts: Vec<StylePrompt>,
    /// The reference video the style was made from (a link).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// What the director saw, section by section with timestamps, to check against the video.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub analysis: String,
    /// Built into RustCut (not a user file).
    #[serde(skip)]
    pub builtin: bool,
}

fn female() -> String {
    "female".into()
}

impl Style {
    pub fn is_male(&self) -> bool {
        self.singer.eq_ignore_ascii_case("male")
    }

    /// The scene block for `framing` (falls back to the close-up one).
    pub fn scene_for(&self, framing: Framing) -> &str {
        if framing == Framing::Medium && !self.scene_medium.trim().is_empty() { &self.scene_medium } else { &self.scene }
    }
}

/// The folder for the user's own styles.
pub fn user_dir() -> PathBuf {
    crate::util::config_dir().join("performance-styles")
}

pub fn parse(json: &str) -> anyhow::Result<Style> {
    let s: Style = serde_json::from_str(json)?;
    if s.name.trim().is_empty() || s.prompts.is_empty() {
        anyhow::bail!("a style needs a name and at least one prompt");
    }
    Ok(s)
}

/// Built-in styles, then the user's (a user style with a built-in's name replaces it).
/// Files that don't parse are skipped and reported in the second value.
pub fn load_all() -> (Vec<Style>, Vec<String>) {
    let mut styles: Vec<Style> = BUILTIN.iter().filter_map(|j| parse(j).ok()).map(|mut s| { s.builtin = true; s }).collect();
    let mut errors = Vec::new();
    let mut files: Vec<PathBuf> = std::fs::read_dir(user_dir()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    for f in files {
        match std::fs::read_to_string(&f).map_err(anyhow::Error::from).and_then(|j| parse(&j)) {
            Ok(s) => {
                styles.retain(|x| !x.name.eq_ignore_ascii_case(&s.name));
                styles.push(s);
            }
            Err(e) => errors.push(format!("{}: {e}", f.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    (styles, errors)
}

/// Makes the user folder (with a README) so it can be opened; returns its path.
pub fn ensure_user_dir() -> std::io::Result<PathBuf> {
    let d = user_dir();
    std::fs::create_dir_all(&d)?;
    let readme = d.join("README.txt");
    if !readme.exists() {
        std::fs::write(
            &readme,
            "RustCut performance styles\r\n\r\nEach .json file here is one style: a named set of lip-sync motion prompts that shows up in the HeyGen lip-sync window's Genre list.\r\nCopy the built-in example from the RustCut source (assets/performance-styles/heartfelt-soul.json), or ask Claude's /music-video-director skill to write one from a reference video.\r\nFields: name, singer (female or male), description, scene, scene_medium, prompts[] with title, section, intensity (1-3), framing (close-up or medium), motion, direction.\r\n",
        )?;
    }
    Ok(d)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pick {
    pub prompt: usize,
    pub reason: String,
}

/// Maps the detected section to the style's section names.
fn wanted_section(section: Option<&str>) -> &'static [&'static str] {
    match section {
        Some("chorus") => &["chorus"],
        Some("bridge") => &["bridge", "chorus"],
        Some("verse") => &["verse", "pre-chorus"],
        Some("intro") | Some("outro") | Some("break") => &["intro", "outro", "verse"],
        _ => &[],
    }
}

/// The style's best prompt for these signals and this shot's framing: never a
/// medium-shot prompt (hands in frame) in a close-up; then the section, then how big
/// the movement is.
pub fn pick(style: &Style, s: &Signals, framing: Framing) -> Option<Pick> {
    let target = motion_suggest::target_intensity(s);
    let want = wanted_section(s.section.as_deref());
    let best = style
        .prompts
        .iter()
        .enumerate()
        .filter(|(_, p)| framing == Framing::Medium || p.framing == Framing::CloseUp)
        .min_by_key(|(i, p)| {
            let sec = p.section.to_lowercase();
            let rank = want.iter().position(|w| *w == sec).map_or(if sec == "any" { 1 } else { 3 }, |r| r.min(1) * 2);
            (rank, p.intensity.abs_diff(target), *i)
        })?;
    let p = best.1;
    let mut why = Vec::new();
    if let Some(sec) = &s.section {
        why.push(sec.clone());
    }
    why.push(format!("{} shot", framing.label()));
    let size = ["", "small", "medium", "big"][p.intensity.clamp(1, 3) as usize];
    Some(Pick { prompt: best.0, reason: format!("{} → {}: \"{}\" ({size} movement)", why.join(" · "), style.name, p.title) })
}

/// Fills `<line 1>`, `<line 2>`, `<last line>` and `<held word>` from the lyric lines
/// (" / "-separated, as `motion_suggest::signals` gives them). With no lyrics the
/// placeholders stay, for the user to fill in.
pub fn fill_direction(direction: &str, lyrics: &str) -> String {
    let lines: Vec<&str> = lyrics.split(" / ").map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return direction.to_string();
    }
    let first = lines[0];
    let second = lines.get(1).copied().unwrap_or(first);
    let last = *lines.last().unwrap_or(&first);
    // The held word: the last word of the longest line (where a belt usually lands).
    let longest = lines.iter().max_by_key(|l| l.len()).copied().unwrap_or(first);
    let held = longest.split_whitespace().last().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
    let mut out = direction.to_string();
    for (tag, text) in [("<line 1>", first), ("<line 2>", second), ("<last line>", last), ("<held word>", held)] {
        // Quoted already ("<line 1>") or bare (<line 1>): the lyric always ends up in quotes.
        out = out.replace(&format!("\"{tag}\""), &format!("\"{text}\"")).replace(tag, &format!("\"{text}\""));
    }
    out
}

/// The best prompt of `style` for `clip`, over the audio span `(a, b)`.
pub fn suggest(project: &Project, clip: Id, span: (f64, f64), style: &Style, framing: Framing) -> Option<(Pick, Signals)> {
    let s = motion_suggest::signals(project, clip, span);
    pick(style, &s, framing).map(|p| (p, s))
}

// ── New styles from a reference video ──────────────────────────────────────────

/// Watches YouTube links through OpenRouter (Gemini on AI Studio takes them directly).
pub const VIDEO_MODEL: &str = "~google/gemini-flash-latest";

/// The video id of a YouTube link (watch, youtu.be, shorts, embed, live, m.), if any.
pub fn youtube_id(url: &str) -> Option<String> {
    let u = url.trim();
    let rest = u.split_once("://").map_or(u, |(_, r)| r);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let host = host.trim_start_matches("www.").trim_start_matches("m.").trim_start_matches("music.");
    let id = match host {
        "youtu.be" => path.split(['?', '&', '#', '/']).next().map(str::to_string),
        "youtube.com" => {
            if let Some(q) = path.strip_prefix("watch").and_then(|p| p.split_once('?')).map(|(_, q)| q) {
                q.split('&').find_map(|kv| kv.strip_prefix("v=")).map(|v| v.split('#').next().unwrap_or(v).to_string())
            } else {
                ["shorts/", "embed/", "live/", "v/"].iter().find_map(|pre| path.strip_prefix(pre)).and_then(|p| p.split(['?', '&', '#', '/']).next()).map(str::to_string)
            }
        }
        _ => None,
    }?;
    (id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then_some(id)
}

/// The plain watch link for a YouTube video (no playlist or radio parameters).
pub fn watch_url(id: &str) -> String {
    format!("https://www.youtube.com/watch?v={id}")
}

/// Rough cost of watching a video of `minutes` (≈ 300 tokens a second) and writing the style.
pub fn estimate_usd(minutes: f64) -> f64 {
    let input = minutes.max(1.0) * 60.0 * 300.0 + 3_000.0;
    input * 1.5e-6 + 6_000.0 * 7.5e-6
}

fn director_prompt(singer: &str, look: &str, notes: &str) -> String {
    let who = if singer.eq_ignore_ascii_case("male") { "male" } else { "female" };
    let look = if look.trim().is_empty() {
        "the singer in the reference image, with exactly the same face, hairstyle, skin tone and signature jewellery as in the reference".to_string()
    } else {
        format!("this artist (keep every detail of the look word for word): {}", look.trim())
    };
    format!(
        "You are an R&B and soul music video director. Watch the attached music video and turn the lead singer's performance into a reusable performance style: lip-sync motion prompts that make a {who} virtual artist move and emote the same way.\n\
\n\
Report only what you actually see and hear. In `analysis`, map the sections you observe (intro, verse, pre-chorus, chorus, bridge, outro) with [MM:SS] start and end times, and for each say what the singer does: posture, head and neck, eyes and brows, hands, breathing, and how big the movement is. Mark anything you infer (for example vocal grit) as inferred.\n\
\n\
Then write exactly 10 prompts: 3 for verses, 4 for choruses, 3 for the bridge (if there is no bridge, use the pre-chorus or the outro and say so in `analysis`). Each prompt:\n\
- `title`: 2 to 5 words.\n\
- `section`: verse, pre-chorus, chorus, bridge, intro or outro.\n\
- `intensity`: 1 small, 2 medium, 3 big movement.\n\
- `framing`: close-up when every gesture stays at or below chest height; medium when a hand rises above the shoulders, the arms open wide or the body leans a lot.\n\
- `motion` (HeyGen motion prompt): body and face acting only, 2 or 3 beats in order, at most 350 characters, starting with a verb. Never mention the mouth, lips, vowels, teeth or singing mechanics (the audio drives the mouth), and never the camera. When the head moves, end with \"Face stays toward the camera.\" When a hand moves near the face, say it stays below the chin.\n\
- `direction` (Seedance acting direction): starts with \"Continuous single take, no cuts.\", ties each beat to the lyrics with the placeholders \"<line 1>\", \"<line 2>\", \"<last line>\" and, for a held note, \"<held word>\" (keep the placeholders exactly as written, each inside double quotes), includes \"Mouth fully visible\", and ends with one camera move and \"no zoom\".\n\
\n\
Avoid what breaks lip-sync and faces: the head thrown back, fast head shakes or trembles, rapid blinking, hair across the face, hands in front of the face or mouth, a microphone in front of the mouth, turning away from the camera. Tone these down to small, readable versions (\"lifts her chin slightly\", \"one slow blink\").\n\
\n\
`scene`: one locked \"What the new shot shows\" block for a chest-up three-quarter close-up of {look}, in a setting, wardrobe style, light, palette and lens that echo the reference video's look. If there is a microphone, it sits below the chin, out of the line of the mouth. End with \"photorealistic skin texture, no readable text or logos.\" `scene_medium`: the same scene as a waist-up medium shot with both hands and forearms in frame.\n\
`name`: a short descriptive style name (3 to 5 words) about the performance, for example \"Heartfelt soul belter\". `description`: one sentence.\n\
\n\
Rules for every field: never name the singer, the song, any real person, band, label or brand (no microphone or fashion brands); describe the style instead. No em dashes or en dashes; use commas and semicolons. Classy, no explicit content.{notes}",
        notes = if notes.trim().is_empty() { String::new() } else { format!("\n\nThe user adds: {}", notes.trim()) }
    )
}

fn style_schema() -> serde_json::Value {
    use serde_json::json;
    let text = json!({ "type": "string" });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["name", "singer", "description", "analysis", "scene", "scene_medium", "prompts"],
        "properties": {
            "name": text, "singer": { "type": "string", "enum": ["female", "male"] }, "description": text,
            "analysis": text, "scene": text, "scene_medium": text,
            "prompts": { "type": "array", "items": {
                "type": "object", "additionalProperties": false,
                "required": ["title", "section", "intensity", "framing", "motion", "direction"],
                "properties": {
                    "title": text,
                    "section": { "type": "string", "enum": ["verse", "pre-chorus", "chorus", "bridge", "intro", "outro"] },
                    "intensity": { "type": "integer" },
                    "framing": { "type": "string", "enum": ["close-up", "medium"] },
                    "motion": text, "direction": text,
                },
            }},
        },
    })
}

/// Tidies a style the model wrote: no dashes, intensity 1–3, singer as asked, the source link.
pub fn clean(mut s: Style, singer: &str, source: &str) -> Style {
    let fix = |t: &str| t.replace(" — ", ", ").replace(" – ", ", ").replace(['—', '–'], ", ").trim().to_string();
    s.name = fix(&s.name);
    s.description = fix(&s.description);
    s.scene = fix(&s.scene);
    s.scene_medium = fix(&s.scene_medium);
    for p in &mut s.prompts {
        p.title = fix(&p.title);
        p.motion = fix(&p.motion);
        p.direction = fix(&p.direction);
        p.intensity = p.intensity.clamp(1, 3);
    }
    if !singer.trim().is_empty() {
        s.singer = singer.trim().to_lowercase();
    }
    s.source = source.to_string();
    s.builtin = false;
    s
}

/// Watches the YouTube video at `url` and writes a new style. Returns it and the cost.
pub fn from_video(client: &crate::ai::openrouter::Client, model: &str, url: &str, singer: &str, look: &str, notes: &str) -> anyhow::Result<(Style, f64)> {
    use serde_json::json;
    let id = youtube_id(url).ok_or_else(|| anyhow::anyhow!("that doesn't look like a YouTube video link"))?;
    let link = watch_url(&id);
    let messages = json!([{ "role": "user", "content": [
        { "type": "text", "text": director_prompt(singer, look, notes) },
        { "type": "video_url", "video_url": { "url": link } },
    ]}]);
    let (v, usage) = client.chat_json(model, messages, "performance_style", style_schema())?;
    let style: Style = serde_json::from_value(v)?;
    if style.prompts.is_empty() {
        anyhow::bail!("the model wrote no prompts (it may not have been able to watch the video)");
    }
    Ok((clean(style, singer, &link), usage.cost))
}

/// A file name for a style: its name in lowercase with dashes.
pub fn slug(name: &str) -> String {
    let s: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    if s.is_empty() { "style".into() } else { s }
}

/// Saves `style` into the user folder without overwriting another file (`name-2.json`…).
/// A style with the same name as an existing one is renamed "<name> 2".
pub fn save_new(style: &mut Style) -> anyhow::Result<PathBuf> {
    let dir = ensure_user_dir()?;
    let (existing, _) = load_all();
    let base = style.name.clone();
    let mut n = 1;
    while existing.iter().any(|s| s.name.eq_ignore_ascii_case(&style.name)) {
        n += 1;
        style.name = format!("{base} {n}");
    }
    let mut path = dir.join(format!("{}.json", slug(&style.name)));
    let mut k = 1;
    while path.exists() {
        k += 1;
        path = dir.join(format!("{}-{k}.json", slug(&style.name)));
    }
    std::fs::write(&path, serde_json::to_string_pretty(style)?)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn builtin() -> Style {
        let mut s = parse(BUILTIN[0]).unwrap();
        s.builtin = true;
        s
    }

    fn sig(section: &str, energy: f32) -> Signals {
        Signals { bpm: Some(70.0), section: Some(section.into()), energy: Some(energy), lyrics: String::new() }
    }

    #[test]
    fn builtin_style_is_clean() {
        let s = builtin();
        assert_eq!(s.prompts.len(), 10);
        assert!(!s.is_male() && !s.scene.is_empty() && !s.scene_medium.is_empty());
        let all = format!("{} {} {}", s.scene, s.scene_medium, s.prompts.iter().map(|p| format!("{} {}", p.motion, p.direction)).collect::<Vec<_>>().join(" "));
        assert!(!all.contains('—') && !all.contains('–'), "no em or en dashes in prompts");
        assert!(!all.to_lowercase().contains("shure"), "no brand names");
        for p in &s.prompts {
            assert!((1..=3).contains(&p.intensity), "{}", p.title);
            assert!(["verse", "chorus", "bridge"].contains(&p.section.as_str()), "{}", p.title);
            assert!(p.motion.len() < 1200 && !p.direction.is_empty(), "{}", p.title);
            // HeyGen motion prompts leave the mouth to the audio.
            assert!(!p.motion.to_lowercase().contains("mouth"), "{}", p.title);
        }
    }

    #[test]
    fn close_ups_never_get_hand_prompts() {
        let s = builtin();
        for (sec, e) in [("verse", 0.4), ("chorus", 0.95), ("bridge", 0.9), ("outro", 0.3)] {
            let p = pick(&s, &sig(sec, e), Framing::CloseUp).unwrap();
            assert_eq!(s.prompts[p.prompt].framing, Framing::CloseUp, "{sec}");
        }
    }

    #[test]
    fn picks_by_section_and_size() {
        let s = builtin();
        let chorus = pick(&s, &sig("chorus", 0.95), Framing::CloseUp).unwrap();
        assert_eq!(s.prompts[chorus.prompt].title, "Sustained belt, eyes closed");
        assert!(chorus.reason.contains("chorus") && chorus.reason.contains("Heartfelt soul belter"));
        let verse = pick(&s, &sig("verse", 0.4), Framing::CloseUp).unwrap();
        assert_eq!(s.prompts[verse.prompt].section, "verse");
        assert_eq!(s.prompts[verse.prompt].intensity, 1);
        let bridge = pick(&s, &sig("bridge", 0.9), Framing::Medium).unwrap();
        assert_eq!(s.prompts[bridge.prompt].section, "bridge");
        // A close-up bridge falls back to a chorus close-up prompt.
        let cu = pick(&s, &sig("bridge", 0.9), Framing::CloseUp).unwrap();
        assert_eq!(s.prompts[cu.prompt].section, "chorus");
    }

    #[test]
    fn fills_the_lyric_placeholders() {
        let d = "On \"<line 1>\" a; on \"<held word>\" b; on \"<line 2>\" c; on \"<last line>\" d.";
        let f = fill_direction(d, "I was lost / Then you came and saved me, heaven sent / Thank you");
        assert_eq!(f, "On \"I was lost\" a; on \"sent\" b; on \"Then you came and saved me, heaven sent\" c; on \"Thank you\" d.");
        assert_eq!(fill_direction(d, ""), d);
        // Bare placeholders get quotes too.
        assert_eq!(fill_direction("She nods on <line 1>, then on <last line>.", "I was lost / Thank you"), "She nods on \"I was lost\", then on \"Thank you\".");
    }

    #[test]
    fn youtube_links() {
        let id = "POkQXeTv7-4";
        for u in [
            "https://www.youtube.com/watch?v=POkQXeTv7-4&list=RDPOkQXeTv7-4&start_radio=1",
            "youtube.com/watch?feature=share&v=POkQXeTv7-4",
            "https://youtu.be/POkQXeTv7-4?si=abc",
            "https://m.youtube.com/shorts/POkQXeTv7-4",
            "https://www.youtube.com/embed/POkQXeTv7-4",
        ] {
            assert_eq!(youtube_id(u).as_deref(), Some(id), "{u}");
        }
        assert_eq!(youtube_id("https://vimeo.com/123"), None);
        assert_eq!(youtube_id("https://www.youtube.com/watch?v=short"), None);
        assert_eq!(watch_url(id), "https://www.youtube.com/watch?v=POkQXeTv7-4");
        let e = estimate_usd(4.0);
        assert!(e > 0.08 && e < 0.25, "{e}");
    }

    #[test]
    fn model_styles_are_cleaned() {
        let mut s = builtin();
        s.name = "Smooth — groove".into();
        s.prompts[0].intensity = 9;
        s.prompts[1].motion = "Sways – then nods".into();
        let c = clean(s, "male", "https://www.youtube.com/watch?v=POkQXeTv7-4");
        assert_eq!(c.name, "Smooth, groove");
        assert_eq!(c.prompts[0].intensity, 3);
        assert_eq!(c.prompts[1].motion, "Sways, then nods");
        assert!(c.is_male() && !c.builtin && c.source.ends_with("POkQXeTv7-4"));
        assert_eq!(slug("Heartfelt soul belter 2!"), "heartfelt-soul-belter-2");
        let p = director_prompt("female", "", "");
        assert!(p.contains("never name the singer") && p.contains("<held word>") && p.contains("exactly 10 prompts"));
        // The schema and the struct agree (a schema-shaped reply parses).
        let reply = serde_json::json!({"name":"n","singer":"female","description":"d","analysis":"a","scene":"s","scene_medium":"m",
            "prompts":[{"title":"t","section":"verse","intensity":2,"framing":"medium","motion":"m","direction":"d"}]});
        let st: Style = serde_json::from_value(reply).unwrap();
        assert_eq!(st.prompts[0].framing, Framing::Medium);
        assert!(style_schema()["properties"]["prompts"]["items"]["required"].as_array().unwrap().len() == 6);
    }

    #[test]
    fn user_style_parses_with_defaults() {
        let s = parse(r#"{"name":"Mine","singer":"male","prompts":[{"title":"t","motion":"m"}]}"#).unwrap();
        assert!(s.is_male());
        assert_eq!((s.prompts[0].section.as_str(), s.prompts[0].intensity, s.prompts[0].framing), ("any", 2, Framing::CloseUp));
        assert!(parse(r#"{"name":"","prompts":[]}"#).is_err());
    }

    /// Paid (≈ 15¢): `PS_URL=<YouTube link> [PS_SINGER=female|male] [PS_LOOK=…] [PS_NOTES=…]`
    /// watches the video, saves the new style to the user folder and prints it.
    #[test]
    #[ignore]
    fn style_from_video_live() {
        let Ok(url) = std::env::var("PS_URL") else { return };
        let settings = crate::ai::openrouter::AiSettings::load();
        let client = crate::ai::openrouter::Client::new(settings.api_key().expect("no OpenRouter key"));
        let singer = std::env::var("PS_SINGER").unwrap_or_else(|_| "female".into());
        let (mut style, cost) = from_video(&client, VIDEO_MODEL, &url, &singer, &std::env::var("PS_LOOK").unwrap_or_default(), &std::env::var("PS_NOTES").unwrap_or_default()).unwrap();
        let path = save_new(&mut style).unwrap();
        println!("style {:?} · {} prompts · cost ${cost:.4} · {}", style.name, style.prompts.len(), path.display());
    }
}
