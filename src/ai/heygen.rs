//! HeyGen lip-sync (https://developers.heygen.com, v3 API): one still of the singer
//! plus the song under a clip become a lip-synced video, placed back over the clip.
//!
//! - Avatar IV: `POST /v3/videos` with `type: "image"` (720p / 1080p, expressiveness
//!   low / medium / high), status at `GET /v3/videos/{id}`.
//! - Avatar 6 and Avatar 6 Turbo: the Model API, `POST /v3/models/avatars` (1080p / 2K,
//!   motion expressiveness default / less, a 2×-price fast tier), status at
//!   `GET /v3/models/videos/{id}`.
//!
//! Both take an uploaded image and audio asset (`POST /v3/assets`, multipart `file`).
//! The key comes from `HEYGEN_API_KEY`, else RustCut's AI settings; it is never logged.
//! HeyGen bills a prepaid USD wallet: the real cost is the wallet's balance before minus
//! after (`GET /v3/users/me`), recorded in the cost report; prices below only estimate.

use crate::clip_export::{self, AudioSpan, FrameMode};
use crate::media::ffmpeg::{self, ProbeInfo};
use crate::model::{Id, Project};
use anyhow::{anyhow, bail, Context, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub const KEY_ENV: &str = "HEYGEN_API_KEY";
const BASE: &str = "https://api.heygen.com";
/// Longest wait for a render before giving up (the render may still finish at HeyGen).
const MAX_WAIT: Duration = Duration::from_secs(40 * 60);

pub fn env_key() -> Option<String> {
    std::env::var(KEY_ENV)
        .ok()
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Engine {
    #[default]
    AvatarIv,
    Avatar6,
    Avatar6Turbo,
}

impl Engine {
    pub const ALL: [Engine; 3] = [Engine::AvatarIv, Engine::Avatar6, Engine::Avatar6Turbo];

    pub fn label(self) -> &'static str {
        match self {
            Engine::AvatarIv => "Avatar IV",
            Engine::Avatar6 => "Avatar 6",
            Engine::Avatar6Turbo => "Avatar 6 Turbo",
        }
    }

    /// The API's name for it (`engine.type` for Avatar IV, `model` for Avatar 6).
    pub fn id(self) -> &'static str {
        match self {
            Engine::AvatarIv => "avatar_iv",
            Engine::Avatar6 => "heygen-avatar-6",
            Engine::Avatar6Turbo => "heygen-avatar-6-turbo",
        }
    }

    pub fn parse(s: &str) -> Option<Engine> {
        let s = s.trim().to_ascii_lowercase().replace([' ', '_'], "-");
        Engine::ALL
            .into_iter()
            .find(|e| {
                e.id().replace('_', "-") == s
                    || e.label().to_ascii_lowercase().replace(' ', "-") == s
            })
            .or(match s.as_str() {
                "iv" | "avatar-4" | "avatar4" => Some(Engine::AvatarIv),
                "6" | "avatar6" => Some(Engine::Avatar6),
                "6-turbo" | "turbo" => Some(Engine::Avatar6Turbo),
                _ => None,
            })
    }

    pub fn is_avatar6(self) -> bool {
        self != Engine::AvatarIv
    }

    pub fn resolutions(self) -> &'static [&'static str] {
        if self.is_avatar6() {
            &["1080p", "2k"]
        } else {
            &["720p", "1080p"]
        }
    }

    pub fn expressiveness(self) -> &'static [&'static str] {
        if self.is_avatar6() {
            &["default", "less"]
        } else {
            &["low", "medium", "high"]
        }
    }

    /// Estimated USD per second of video (HeyGen's published API rates where found;
    /// the wallet difference is what gets recorded).
    pub fn usd_per_second(self, fast: bool) -> f64 {
        let base = match self {
            Engine::AvatarIv => 0.05,
            Engine::Avatar6 => 0.0667,
            Engine::Avatar6Turbo => 0.0667,
        };
        if fast && self.is_avatar6() {
            base * 2.0
        } else {
            base
        }
    }
}

/// A genre and its five ready-made motion prompts.
pub type PromptSet = (&'static str, [&'static str; 5]);

/// The prompt list for a female (`male == false`) or male R&B singer.
pub fn motion_prompts(male: bool) -> &'static [PromptSet] {
    if male { MALE_MOTION_PROMPTS } else { MOTION_PROMPTS }
}

/// Ready-made motion prompts for a female R&B singer, five per genre: realistic,
/// small performance movements that keep the mouth visible for the lip-sync.
pub const MOTION_PROMPTS: &[PromptSet] = &[
    ("Ballad", [
        "Sings with feeling, eyes closing on the long notes, then opening softly toward the camera",
        "Slow, steady breaths between lines, brows lifting with emotion, a slight head tilt on the high notes",
        "Hand resting over her heart on the chorus, chin rising gently as her voice swells",
        "Holds a still, vulnerable gaze into the lens, lips trembling slightly on the quiet lines",
        "Sways very slowly side to side, shoulders relaxed, eyes glistening, a small smile at the end of a phrase",
    ]),
    ("Slow jam", [
        "Sultry, unhurried delivery, a slow knowing smile, eyelids half-lowered between lines",
        "Rolls her shoulders slowly to the groove, head dipping on the beat, eyes locked on the camera",
        "Runs her fingertips lightly along her collarbone, then lets the hand fall as she sings",
        "Leans in slightly toward the lens on the hook, a soft playful glance away, then back",
        "Gentle hip sway with relaxed arms, lips curling into a smile on the ad-libs",
    ]),
    ("Neo-soul", [
        "Nods softly to the backbeat, eyes closed, fingers snapping lightly at her side",
        "Free, loose head movement on the runs, an easy smile, one hand tracing the melody in the air",
        "Laid-back posture, shoulders bouncing gently in the pocket, a warm look into the lens",
        "Hums between lines with closed eyes, then opens them with a relaxed, confident smile",
        "Touches her earring as she sings, a slow sway, natural blinks, calm and soulful",
    ]),
    ("Up-tempo", [
        "Confident, energetic delivery, head bobbing on every beat, a bright smile between lines",
        "Shoulder shimmies on the hook, quick playful glances to the camera, hair moving naturally",
        "Points toward the lens on the chorus, then a short spin of the wrist, upbeat and joyful",
        "Steps side to side with the rhythm, arms loose, laughing lightly between phrases",
        "Snaps her head toward the camera on the downbeat, eyebrows raised, sassy and fun",
    ]),
    ("Gospel / power", [
        "Builds from a calm verse to a powerful belt, chin lifting and eyes closing on the big note",
        "Raises one open hand slowly on the climax, face full of emotion, strong steady posture",
        "Deep breath before the high note, shoulders rising, then a full-voiced belt with brows drawn together",
        "Shakes her head gently during the runs, eyes squeezed shut, overcome with feeling",
        "Steps forward slightly on the final chorus, both hands open at her sides, voice soaring",
    ]),
];

/// The same five genres for a male R&B singer.
pub const MALE_MOTION_PROMPTS: &[PromptSet] = &[
    ("Ballad", [
        "Sings with feeling, eyes closing on the long notes, jaw relaxed, then a steady look back into the camera",
        "Brows drawn together with longing, a slow shake of the head on the hurt lines, voice soft and sincere",
        "Fist resting lightly against his chest on the chorus, chin rising as his voice swells",
        "Still and vulnerable, eyes glossy, a slow exhale between lines, looking straight into the lens",
        "Slowly rubs his thumb across his palm as he sings, shoulders low, a faint regretful smile",
    ]),
    ("Slow jam", [
        "Smooth, unhurried delivery, a slow confident smile, eyelids half-lowered, head tilted slightly",
        "Leans back with relaxed shoulders, nodding slowly to the groove, eyes locked on the camera",
        "Strokes his jaw lightly with his fingers between lines, then lets the hand drop as he sings",
        "Leans toward the lens on the hook, bites his lower lip briefly on a pause, then a knowing smile",
        "Gentle sway with one hand in his pocket, a soft laugh and smile on the ad-libs",
    ]),
    ("Neo-soul", [
        "Nods to the backbeat with eyes closed, fingers tapping the rhythm against his leg",
        "Loose head movement on the runs, an easy grin, one hand gliding through the air with the melody",
        "Laid-back posture, shoulders bouncing in the pocket, a warm unhurried look into the lens",
        "Hums with eyes closed, then opens them with a calm, confident half-smile",
        "Adjusts the cuff of his sleeve as he sings, a slow sway, natural blinks, cool and soulful",
    ]),
    ("Up-tempo", [
        "Confident, energetic delivery, head bobbing on every beat, a big smile between lines",
        "Shoulder bounces and a quick two-step on the hook, playful glances to the camera",
        "Points toward the lens on the chorus, then brushes off his shoulder, upbeat and cocky",
        "Steps side to side with the rhythm, arms loose, laughing between phrases",
        "Snaps his head toward the camera on the downbeat, eyebrows raised, smooth and fun",
    ]),
    ("Gospel / power", [
        "Builds from a calm verse to a powerful belt, chin lifting, veins in his neck showing on the big note",
        "Raises one open hand slowly on the climax, face full of emotion, feet planted, strong posture",
        "Deep breath before the high note, chest rising, then a full-voiced belt with eyes squeezed shut",
        "Shakes his head slowly through the runs, hand over his heart, overcome with feeling",
        "Steps forward on the final chorus, both arms opening wide at his sides, voice soaring",
    ]),
];

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub engine: Engine,
    pub resolution: String,
    /// Avatar IV: low / medium / high. Avatar 6: default / less.
    pub expressiveness: String,
    /// Gestures, expression, posture and camera (optional).
    pub motion_prompt: String,
    /// Avatar 6 only: the fast service tier (2× the price).
    pub fast: bool,
}

impl Options {
    pub fn new(engine: Engine) -> Self {
        Self {
            engine,
            resolution: "1080p".into(),
            expressiveness: engine.expressiveness()[if engine.is_avatar6() { 0 } else { 1 }].into(),
            motion_prompt: String::new(),
            fast: false,
        }
    }

    /// Keeps resolution and expressiveness valid for the engine (after switching engines).
    pub fn normalize(&mut self) {
        if !self
            .engine
            .resolutions()
            .contains(&self.resolution.as_str())
        {
            self.resolution = "1080p".into();
        }
        if !self
            .engine
            .expressiveness()
            .contains(&self.expressiveness.as_str())
        {
            self.expressiveness = Options::new(self.engine).expressiveness;
        }
    }

    pub fn estimate(&self, seconds: f64) -> f64 {
        seconds * self.engine.usd_per_second(self.fast)
    }
}

/// Avatar 6 reads at most this many characters of the motion prompt.
pub const AVATAR6_PROMPT_CHARS: usize = 1200;

/// The starting motion prompt for a shot: its scene prompt, then its motion prompt (the
/// ones its reshoot or storyboard shot was made from), so a lip-sync begins from what the
/// shot already shows and the user adjusts it from there. Empty when the shot has neither.
///
/// HeyGen only sees the face image, so a cast name means nothing to it: each `cast` name
/// becomes "the person", and the storyboard's own tags ("Present timeline.", "Lip sync.")
/// are dropped, leaving a prompt about the action alone.
pub fn prompt_from_shot(scene: &str, motion: &str, cast: &[&str]) -> String {
    let clean = |t: &str| clean_shot_text(t, cast);
    match (clean(scene).as_str(), clean(motion).as_str()) {
        ("", m) => m.to_string(),
        (s, "") => s.to_string(),
        (s, m) => format!("{s}\n\n{m}"),
    }
}

fn clean_shot_text(text: &str, cast: &[&str]) -> String {
    let mut names: Vec<&str> = cast.iter().map(|n| n.trim()).filter(|n| !n.is_empty()).collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let mut t = text.trim().to_string();
    for name in names {
        let mut out = String::with_capacity(t.len());
        let mut rest = t.as_str();
        while let Some(i) = rest.find(name) {
            out.push_str(&rest[..i]);
            rest = &rest[i + name.len()..];
            out.push_str("the person");
            // "…singing to Aidan B. The kitchen…": the name's full stop also ended the sentence.
            let next = rest.trim_start_matches(' ').chars().next();
            if name.ends_with('.') && !next.is_some_and(|c| c.is_lowercase() || c == ',') {
                out.push('.');
            }
        }
        out.push_str(rest);
        t = out;
    }
    // Capitalise it where it starts a sentence.
    if let Some(rest) = t.strip_prefix("the person") {
        t = format!("The person{rest}");
    }
    t = t.replace(". the person", ". The person").replace("\nthe person", "\nThe person");
    // Drop the storyboard's tags: "Present timeline." / "Flashback timeline." / "Lip sync."
    let tag = |s: &str| {
        let l = s.trim().trim_end_matches('.').to_ascii_lowercase();
        l == "lip sync" || l == "lip-sync" || (l.ends_with(" timeline") && l.split_whitespace().count() <= 3)
    };
    let mut kept = Vec::new();
    for sentence in t.split_inclusive(". ") {
        if !tag(sentence) {
            kept.push(sentence);
        }
    }
    let t = kept.concat();
    let t = t.trim();
    match t.rsplit_once(". ") {
        Some((head, last)) if tag(last) => format!("{head}."),
        _ if tag(t) => String::new(),
        _ => t.to_string(),
    }
}

/// The create request: (path, body).
pub fn create_request(
    opts: &Options,
    image_asset: &str,
    audio_asset: &str,
    title: &str,
) -> (&'static str, Value) {
    let prompt = opts.motion_prompt.trim();
    if opts.engine.is_avatar6() {
        let mut body = json!({
            "model": opts.engine.id(),
            "reference_images": [{ "type": "asset_id", "asset_id": image_asset }],
            "audio": { "type": "asset_id", "asset_id": audio_asset },
            "resolution": opts.resolution,
            "service_tier": if opts.fast { "fast" } else { "default" },
            "motion_expressiveness": opts.expressiveness,
        });
        if !prompt.is_empty() {
            body["motion_prompt"] = json!(prompt.chars().take(AVATAR6_PROMPT_CHARS).collect::<String>());
        }
        ("/v3/models/avatars", body)
    } else {
        let mut body = json!({
            "type": "image",
            "image": { "type": "asset_id", "asset_id": image_asset },
            "audio_asset_id": audio_asset,
            "engine": { "type": "avatar_iv" },
            "resolution": opts.resolution,
            "aspect_ratio": "auto",
            "expressiveness": opts.expressiveness,
            "title": title,
        });
        if !prompt.is_empty() {
            body["motion_prompt"] = json!(prompt);
        }
        ("/v3/videos", body)
    }
}

pub fn status_path(engine: Engine, video_id: &str) -> String {
    if engine.is_avatar6() {
        format!("/v3/models/videos/{video_id}")
    } else {
        format!("/v3/videos/{video_id}")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Working(String),
    Done { url: String },
    Failed(String),
}

/// Reads a status reply (both APIs wrap it in `data`).
pub fn parse_status(v: &Value) -> Status {
    let d = v.get("data").unwrap_or(v);
    let status = d["status"].as_str().unwrap_or("").to_ascii_lowercase();
    match status.as_str() {
        "completed" => match d["video_url"].as_str().filter(|u| !u.is_empty()) {
            Some(url) => Status::Done {
                url: url.to_string(),
            },
            None => Status::Working("finishing".into()),
        },
        "failed" | "cancelled" | "canceled" => {
            let code = d["failure_code"].as_str().unwrap_or(status.as_str());
            let msg = d["failure_message"].as_str().unwrap_or("");
            let hint = match code {
                "moderation_rejected" | "content_policy_violation" => {
                    format!(" — {}", moderation_hint(msg))
                }
                _ => String::new(),
            };
            Status::Failed(format!(
                "{code}{}{msg}{hint}",
                if msg.is_empty() { "" } else { ": " }
            ))
        }
        other => Status::Working(if other.is_empty() {
            "pending".into()
        } else {
            other.to_string()
        }),
    }
}

/// What to do about a moderation rejection. HeyGen's most common reason for an AI-drawn
/// singer is a face that looks like a celebrity or public figure; Avatar IV names the reason
/// when the face is sent, Avatar 6 often only says the input was rejected.
pub fn moderation_hint(msg: &str) -> &'static str {
    let m = msg.to_ascii_lowercase();
    if m.contains("celebrity") || m.contains("public figure") {
        "HeyGen thinks this face looks like a celebrity or public figure. Redraw the still from the character's face sheet so it matches them closely, or use another lip-sync method for this shot."
    } else {
        "HeyGen's moderation turned the input down. The usual cause is a face it thinks looks like a celebrity or public figure (Avatar IV names the reason when it is), otherwise the audio or the prompt."
    }
}

/// A readable message from an error reply (`{"error": {"code", "message"}}`).
pub fn error_message(status: u16, body: &str) -> String {
    let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let e = &v["error"];
    let code = e["code"].as_str().unwrap_or("");
    let msg = e["message"]
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| body.chars().take(300).collect());
    let hint = match code {
        "unauthorized" => "Check the HeyGen API key in AI → HeyGen lip-sync.",
        "insufficient_credit" | "usage_limit_reached" => {
            "Your HeyGen API wallet is empty or at its limit: top it up at app.heygen.com (API)."
        }
        "rate_limit_exceeded" => "Too many requests: wait a minute and try again.",
        "content_policy_violation" => moderation_hint(&msg),
        "invalid_parameter" if msg.to_ascii_lowercase().contains("face") => {
            "HeyGen needs a clearly visible face: use a closer frame."
        }
        _ => "",
    };
    let mut s = format!(
        "HeyGen {status}{}{}: {msg}",
        if code.is_empty() { "" } else { " " },
        code
    );
    if !hint.is_empty() {
        s += &format!(" — {hint}");
    }
    s
}

fn api_err(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, resp) => {
            anyhow!(error_message(code, &resp.into_string().unwrap_or_default()))
        }
        other => anyhow!("could not reach HeyGen: {other}"),
    }
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(300))
        .build()
}

/// A multipart/form-data body with one `file` part: (content type, body).
pub fn multipart(file_name: &str, mime: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let boundary = format!(
        "----rustcut{:016x}",
        bytes.len() as u64 ^ 0x9e37_79b9_7f4a_7c15
    );
    let safe = file_name.replace(['"', '\r', '\n'], "_");
    let mut body = Vec::with_capacity(bytes.len() + 256);
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{safe}\"\r\nContent-Type: {mime}\r\n\r\n").as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn mime_of(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("wav") => "audio/wav",
        _ => "audio/mpeg",
    }
}

/// Uploads a file as a HeyGen asset; returns its `asset_id`.
pub fn upload(key: &str, path: &Path) -> Result<String> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    if bytes.len() > 32 * 1024 * 1024 {
        bail!(
            "{} is too large for HeyGen ({} MB; the limit is 32 MB)",
            path.display(),
            bytes.len() / 1_000_000
        );
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "upload".into());
    let (ctype, body) = multipart(&name, mime_of(path), &bytes);
    let v: Value = agent()
        .post(&format!("{BASE}/v3/assets"))
        .set("x-api-key", key)
        .set("Content-Type", &ctype)
        .send_bytes(&body)
        .map_err(api_err)?
        .into_json()?;
    v["data"]["asset_id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("HeyGen did not return an asset id for {name}"))
}

/// The API wallet: remaining USD (`None` when the account isn't billed from a wallet).
#[derive(Clone, Debug, PartialEq)]
pub struct Balance {
    pub billing: String,
    pub usd: Option<f64>,
}

pub fn parse_balance(v: &Value) -> Balance {
    let d = v.get("data").unwrap_or(v);
    let billing = d["billing_type"].as_str().unwrap_or("").to_string();
    let usd = d["wallet"]["remaining_balance"].as_f64();
    Balance { billing, usd }
}

pub fn balance(key: &str) -> Result<Balance> {
    let v: Value = agent()
        .get(&format!("{BASE}/v3/users/me"))
        .set("x-api-key", key)
        .call()
        .map_err(api_err)?
        .into_json()?;
    Ok(parse_balance(&v))
}

/// The still and the audio for a clip, ready to upload.
#[derive(Clone, Debug)]
pub struct Inputs {
    pub image: PathBuf,
    pub audio: PathBuf,
    pub span: AudioSpan,
}

/// The audio under the clip (at least `min_seconds`, from the clip's start) and the
/// face image: `image` if given, else a clean frame of the clip at `frame_time`, scaled to
/// at most 1920 px wide (HeyGen takes inputs under 2K).
pub fn prepare(
    project: &Project,
    clip: Id,
    image: Option<&Path>,
    frame_time: f64,
    min_seconds: f64,
    dir: &Path,
) -> Result<Inputs> {
    std::fs::create_dir_all(dir)?;
    let audio = dir.join("heygen-audio.mp3");
    let span = clip_export::export_audio(project, clip, min_seconds, &audio)?;
    let still = match image {
        Some(p) => p.to_path_buf(),
        None => {
            let raw = dir.join("heygen-frame.png");
            clip_export::export_frame(project, clip, frame_time, FrameMode::Clean, &raw)?;
            raw
        }
    };
    let out = dir.join("heygen-face.jpg");
    let ok = ffmpeg::command(&ffmpeg::ffmpeg_bin())
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&still)
        .args([
            "-vf",
            "scale='min(1920,iw)':-2",
            "-frames:v",
            "1",
            "-q:v",
            "2",
        ])
        .arg(&out)
        .status()?
        .success();
    if !ok || !out.is_file() {
        bail!("could not prepare the face image from {}", still.display());
    }
    Ok(Inputs {
        image: out,
        audio,
        span,
    })
}

/// A finished render.
#[derive(Clone, Debug)]
pub struct Rendered {
    pub path: PathBuf,
    pub info: ProbeInfo,
    /// What the wallet went down by, when it could be read before and after.
    pub charged: Option<f64>,
    pub estimate: f64,
}

fn download(url: &str, out: &Path) -> Result<()> {
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout(Duration::from_secs(900))
        .build()
        .get(url)
        .call()
        .map_err(api_err)?;
    let mut f =
        std::fs::File::create(out).with_context(|| format!("creating {}", out.display()))?;
    std::io::copy(&mut resp.into_reader(), &mut f)?;
    Ok(())
}

/// Uploads, renders, waits and downloads into `out`. `Ok(None)` if cancelled (a render
/// already started at HeyGen keeps running and is still billed).
pub fn run(
    key: &str,
    inputs: &Inputs,
    opts: &Options,
    title: &str,
    out: &Path,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(f32, &str),
) -> Result<Option<Rendered>> {
    let estimate = opts.estimate(inputs.span.seconds);
    let before = balance(key).ok().and_then(|b| b.usd);
    progress(0.03, "Uploading the face…");
    let image = upload(key, &inputs.image)?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    progress(0.08, "Uploading the audio…");
    let audio = upload(key, &inputs.audio)?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let (path, body) = create_request(opts, &image, &audio, title);
    let idem = format!(
        "rustcut-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    );
    progress(0.12, &format!("Starting {}…", opts.engine.label()));
    let v: Value = agent()
        .post(&format!("{BASE}{path}"))
        .set("x-api-key", key)
        .set("Idempotency-Key", &idem)
        .send_json(body)
        .map_err(api_err)?
        .into_json()?;
    let video_id = v["data"]["video_id"]
        .as_str()
        .ok_or_else(|| anyhow!("HeyGen did not return a video id"))?
        .to_string();
    let started = Instant::now();
    // Renders take roughly a minute or more per 10 s of audio; show a slow, honest bar.
    let expect = (inputs.span.seconds * 9.0).max(60.0);
    let url = loop {
        for _ in 0..10 {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let waited = started.elapsed().as_secs_f64();
        if waited > MAX_WAIT.as_secs_f64() {
            bail!(
                "HeyGen is still rendering after {} min (video {video_id}); check app.heygen.com",
                MAX_WAIT.as_secs() / 60
            );
        }
        let s: Value = match agent()
            .get(&format!("{BASE}{}", status_path(opts.engine, &video_id)))
            .set("x-api-key", key)
            .call()
        {
            Ok(r) => r.into_json()?,
            // A blip while polling shouldn't lose a paid render.
            Err(ureq::Error::Transport(_)) => continue,
            Err(e) => return Err(api_err(e)),
        };
        match parse_status(&s) {
            Status::Done { url } => break url,
            Status::Failed(m) => bail!("HeyGen could not make the video: {m}"),
            Status::Working(st) => {
                let p = 0.15 + 0.75 * (waited / expect).min(0.97) as f32;
                progress(
                    p,
                    &format!(
                        "{} is rendering ({st}, {:.0} s)…",
                        opts.engine.label(),
                        waited
                    ),
                );
            }
        }
    };
    progress(0.93, "Downloading the video…");
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir)?;
    }
    download(&url, out)?;
    let info = ffmpeg::probe(out).context("the downloaded video could not be read")?;
    let after = balance(key).ok().and_then(|b| b.usd);
    let charged = match (before, after) {
        (Some(b), Some(a)) if b - a > 0.0 => Some(b - a),
        _ => None,
    };
    crate::economics::record(crate::economics::Spend {
        kind: "lipsync",
        model: &format!("heygen/{}", opts.engine.id()),
        usd: charged.unwrap_or(estimate),
        units: inputs.span.seconds,
        unit: "seconds",
        output: Some(out),
        source: if charged.is_some() {
            "live"
        } else {
            "estimate"
        },
        note: &format!("{} {}", opts.resolution, opts.expressiveness),
    });
    Ok(Some(Rendered {
        path: out.to_path_buf(),
        info,
        charged,
        estimate,
    }))
}

/// A free output path in `dir` for a clip's HeyGen take.
pub fn output_path(dir: &Path, stem: &str) -> PathBuf {
    let slug = crate::ai::video_gen::slug(stem);
    let mut out = dir.join(format!("heygen-{slug}.mp4"));
    let mut n = 2;
    while out.exists() {
        out = dir.join(format!("heygen-{slug}-{n}.mp4"));
        n += 1;
    }
    out
}

/// Puts the render over the clip: the clip's span is replaced (or covered on the track
/// above), the result starts `lead_in` seconds into the file so it lines up, and it is muted
/// (the song keeps playing from the timeline). Recorded as a take of the clip.
pub fn apply(
    project: &mut Project,
    clip: Id,
    r: &Rendered,
    span: &AudioSpan,
    placement: crate::ai::lipsync::Placement,
) -> Result<Id> {
    let c = project
        .clip(clip)
        .cloned()
        .ok_or_else(|| anyhow!("the clip was removed"))?;
    let plan = crate::ai::lipsync::Plan {
        video_clip: clip,
        voice_clip: clip,
        start: c.start,
        end: c.end(),
        face: None,
        quality: Default::default(),
        fill: Default::default(),
    };
    let id = crate::ai::lipsync::apply_with(project, &plan, &r.path, r.info.clone(), placement)?;
    if let Some(n) = project.clip_mut(id) {
        n.source_in = span.lead_in.max(0.0);
        n.duration = (c.duration).min((r.info.duration - n.source_in).max(0.1));
        n.speed = 1.0;
        n.volume = 0.0;
    }
    Ok(id)
}

#[cfg(test)]
mod tests {
    #[test]
    fn prompt_from_shot_joins_scene_then_motion() {
        let p = |a, b| super::prompt_from_shot(a, b, &[]);
        assert_eq!(p("  Close-up of her in the car. ", " Slow push-in. "), "Close-up of her in the car.\n\nSlow push-in.");
        assert_eq!(p("Close-up of her.", "  "), "Close-up of her.");
        assert_eq!(p("", "Slow push-in."), "Slow push-in.");
        assert_eq!(p(" ", ""), "");
    }

    #[test]
    fn moderation_hints() {
        use super::{error_message, moderation_hint, parse_status, Status};
        assert!(moderation_hint("Celebrity or public figure face detected").contains("celebrity or public figure. Redraw"));
        assert!(moderation_hint("The input was rejected").contains("usual cause is a face"));
        let e = error_message(400, r#"{"error":{"code":"content_policy_violation","message":"Celebrity or public figure face detected"}}"#);
        assert!(e.contains("Celebrity or public figure face detected") && e.contains("Redraw the still"), "{e}");
        let v = serde_json::json!({"data":{"status":"failed","failure_code":"moderation_rejected","failure_message":"The input was rejected by content moderation."}});
        match parse_status(&v) {
            Status::Failed(m) => assert!(m.contains("celebrity or public figure") && !m.contains("name in the prompt"), "{m}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn prompt_from_shot_drops_names_and_tags() {
        let cast = ["Aidan B.", "Aishyla", "Mr. H"];
        let got = super::prompt_from_shot(
            "Present timeline. The warm kitchen. Aidan B. in his silk shirt leans on the island, singing to Aishyla. Lip sync.",
            "A steady push-in toward Aidan B. as he sings. Mr. H plays sax behind, then smiles at Aidan B.",
            &cast,
        );
        assert_eq!(
            got,
            "The warm kitchen. The person in his silk shirt leans on the island, singing to the person.\n\nA steady push-in toward the person as he sings. The person plays sax behind, then smiles at the person."
        );
        assert!(!got.contains("Aidan") && !got.contains("timeline") && !got.contains("Lip sync"));
    }

    #[test]
    fn motion_prompts_five_genres_of_five() {
        assert_eq!(super::MOTION_PROMPTS.len(), 5);
        assert_eq!(super::MALE_MOTION_PROMPTS.len(), 5);
        for (_, prompts) in super::MOTION_PROMPTS.iter().chain(super::MALE_MOTION_PROMPTS) {
            for p in prompts {
                assert!(!p.is_empty() && p.len() < 1200);
            }
        }
    }

    use super::*;

    #[test]
    fn avatar_iv_request() {
        let mut o = Options::new(Engine::AvatarIv);
        o.motion_prompt = "  sways gently  ".into();
        let (path, b) = create_request(&o, "img1", "aud1", "Post 1m01");
        assert_eq!(path, "/v3/videos");
        assert_eq!(b["type"], "image");
        assert_eq!(
            b["image"],
            json!({ "type": "asset_id", "asset_id": "img1" })
        );
        assert_eq!(b["audio_asset_id"], "aud1");
        assert_eq!(b["engine"]["type"], "avatar_iv");
        assert_eq!(b["resolution"], "1080p");
        assert_eq!(b["aspect_ratio"], "auto");
        assert_eq!(b["expressiveness"], "medium");
        assert_eq!(b["motion_prompt"], "sways gently");
        assert!(b.get("script").is_none());
    }

    #[test]
    fn avatar6_request() {
        let mut o = Options::new(Engine::Avatar6Turbo);
        o.resolution = "2k".into();
        o.fast = true;
        let (path, b) = create_request(&o, "img", "aud", "t");
        assert_eq!(path, "/v3/models/avatars");
        assert_eq!(b["model"], "heygen-avatar-6-turbo");
        assert_eq!(b["reference_images"][0]["asset_id"], "img");
        assert_eq!(b["audio"], json!({ "type": "asset_id", "asset_id": "aud" }));
        assert_eq!(b["resolution"], "2k");
        assert_eq!(b["service_tier"], "fast");
        assert_eq!(b["motion_expressiveness"], "default");
        assert!(b.get("motion_prompt").is_none() && b.get("expressiveness").is_none());
        assert_eq!(status_path(o.engine, "v1"), "/v3/models/videos/v1");
        assert_eq!(status_path(Engine::AvatarIv, "v1"), "/v3/videos/v1");
    }

    #[test]
    fn switching_engines_keeps_options_valid() {
        let mut o = Options::new(Engine::AvatarIv);
        o.resolution = "720p".into();
        o.engine = Engine::Avatar6;
        o.normalize();
        assert_eq!(
            (o.resolution.as_str(), o.expressiveness.as_str()),
            ("1080p", "default")
        );
        assert!((o.estimate(10.0) - 0.667).abs() < 1e-9);
        o.fast = true;
        assert!((o.estimate(10.0) - 1.334).abs() < 1e-9);
        assert_eq!(Engine::parse("avatar_iv"), Some(Engine::AvatarIv));
        assert_eq!(Engine::parse("Avatar 6 Turbo"), Some(Engine::Avatar6Turbo));
        assert_eq!(Engine::parse("heygen-avatar-6"), Some(Engine::Avatar6));
        assert_eq!(Engine::parse("nope"), None);
    }

    #[test]
    fn statuses() {
        assert_eq!(
            parse_status(&json!({ "data": { "status": "pending" } })),
            Status::Working("pending".into())
        );
        assert_eq!(
            parse_status(&json!({ "data": { "status": "waiting" } })),
            Status::Working("waiting".into())
        );
        assert_eq!(
            parse_status(
                &json!({ "data": { "status": "completed", "video_url": "https://x/v.mp4" } })
            ),
            Status::Done {
                url: "https://x/v.mp4".into()
            }
        );
        let Status::Failed(m) = parse_status(
            &json!({ "data": { "status": "failed", "failure_code": "moderation_rejected", "failure_message": "nope" } }),
        ) else {
            panic!()
        };
        assert!(m.starts_with("moderation_rejected: nope") && m.contains("moderation"));
        assert!(matches!(
            parse_status(&json!({ "data": { "status": "cancelled" } })),
            Status::Failed(_)
        ));
    }

    #[test]
    fn errors_and_balance() {
        let m = error_message(
            402,
            r#"{"error":{"code":"insufficient_credit","message":"Not enough credit","request_id":"r"}}"#,
        );
        assert!(
            m.contains("402 insufficient_credit: Not enough credit") && m.contains("top it up")
        );
        assert!(error_message(500, "oops").contains("HeyGen 500: oops"));
        let b = parse_balance(
            &json!({ "data": { "billing_type": "wallet", "wallet": { "remaining_balance": 12.5 } } }),
        );
        assert_eq!(
            b,
            Balance {
                billing: "wallet".into(),
                usd: Some(12.5)
            }
        );
        assert_eq!(
            parse_balance(&json!({ "data": { "billing_type": "subscription" } })).usd,
            None
        );
    }

    #[test]
    fn multipart_body() {
        let (ct, body) = multipart("a\"b.png", "image/png", b"PNGDATA");
        let boundary = ct.strip_prefix("multipart/form-data; boundary=").unwrap();
        let s = String::from_utf8(body).unwrap();
        assert!(s.starts_with(&format!("--{boundary}\r\n")));
        assert!(s.contains(
            "name=\"file\"; filename=\"a_b.png\"\r\nContent-Type: image/png\r\n\r\nPNGDATA\r\n"
        ));
        assert!(s.ends_with(&format!("--{boundary}--\r\n")));
    }

    /// The render goes over the clip, starting `lead_in` into the file, muted.
    #[test]
    fn apply_lines_up_with_the_clip() {
        use crate::model::{MediaItem, MediaKind};
        let mut p = Project::default();
        let m = p.add_media(MediaItem {
            id: 0,
            name: "v".into(),
            path: "v.mp4".into(),
            kind: MediaKind::Video,
            duration: 20.0,
            width: 640,
            height: 360,
            fps: 24.0,
            has_audio: false,
        });
        let mut c = p.new_media_clip(m, 4.0).unwrap();
        c.duration = 5.0;
        let id = c.id;
        p.place_clip(c, None);
        let info = ProbeInfo {
            kind: MediaKind::Video,
            duration: 10.0,
            width: 1920,
            height: 1080,
            fps: 25.0,
            has_audio: true,
        };
        let r = Rendered {
            path: "heygen.mp4".into(),
            info,
            charged: None,
            estimate: 0.5,
        };
        let span = AudioSpan {
            start: 2.0,
            seconds: 10.0,
            lead_in: 2.0,
        };
        let new = apply(
            &mut p,
            id,
            &r,
            &span,
            crate::ai::lipsync::Placement::Replace,
        )
        .unwrap();
        let n = p.clip(new).unwrap();
        assert_eq!(
            (n.start, n.duration, n.source_in, n.volume),
            (4.0, 5.0, 2.0, 0.0)
        );
        assert!(p.clip(id).is_none());
        assert_eq!(p.takes.get(&new).map(|t| t.len()), Some(2));
    }
}
