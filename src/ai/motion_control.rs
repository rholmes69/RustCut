//! Kling Motion Control (fal.ai): a character picture plus a video of someone moving
//! (a dance, a walk, a gesture) gives a video of that character doing the same moves.
//!
//! The reference video is cut to the chosen span and uploaded with the picture; the
//! prompt only sets the scene ("on a rooftop at night"), the motion comes from the video.

use crate::ai::lipsync;
use crate::media::ffmpeg::{self, ProbeInfo};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// (fal endpoint, label, USD per second of video). fal's list prices; the worked example
/// in fal's guide (10 s for 0.70 / 1.12 USD) bills the generated length, which is the
/// reference span's length.
pub const MODELS: &[(&str, &str, f64)] = &[
    ("fal-ai/kling-video/v2.6/standard/motion-control", "Kling 2.6 Standard — drafts", 0.07),
    ("fal-ai/kling-video/v2.6/pro/motion-control", "Kling 2.6 Pro — finals", 0.112),
    ("fal-ai/kling-video/v3/standard/motion-control", "Kling 3 Standard", 0.126),
    ("fal-ai/kling-video/v3/pro/motion-control", "Kling 3 Pro — best", 0.168),
];

/// Both the picture and the reference video must be at least this many pixels each way.
pub const MIN_SIDE: u32 = 340;
/// The picture's width ÷ height must be in this range.
pub const ASPECT_RANGE: (f64, f64) = (0.4, 2.5);
/// Spans shorter than this are likely to be refused (Kling's listed range starts at 3 s).
pub const MIN_SECONDS: f64 = 3.0;
/// The reference video is sent at most this tall/wide on its short side (smaller upload).
const SEND_SHORT_SIDE: u32 = 1080;

/// Short names accepted by the MCP tool and the live test.
pub fn model_id(name: &str) -> &'static str {
    let n = name.trim().to_ascii_lowercase();
    let pick = match n.as_str() {
        "" | "standard" | "draft" | "2.6" | "v2.6" | "v2.6-standard" => 0,
        "pro" | "final" | "v2.6-pro" => 1,
        "v3" | "v3-standard" | "3-standard" => 2,
        "best" | "v3-pro" | "3-pro" => 3,
        _ => MODELS.iter().position(|m| m.0 == n).unwrap_or(0),
    };
    MODELS[pick].0
}

pub fn usd_per_second(model: &str) -> f64 {
    MODELS.iter().find(|m| m.0 == model).map_or(MODELS[0].2, |m| m.2)
}

pub fn model_label(model: &str) -> &'static str {
    MODELS.iter().find(|m| m.0 == model).map_or("Kling motion control", |m| m.1)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Orientation {
    /// The character copies the dancer's body and facing: full dances, up to 30 s.
    #[default]
    Video,
    /// The character keeps the picture's pose and framing: camera moves, up to 10 s.
    Image,
}

impl Orientation {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "video" | "dancer" | "follow_video" => Some(Self::Video),
            "image" | "picture" | "follow_image" => Some(Self::Image),
            _ => None,
        }
    }

    pub fn api(self) -> &'static str {
        match self {
            Self::Video => "video",
            Self::Image => "image",
        }
    }

    pub fn max_seconds(self) -> f64 {
        match self {
            Self::Video => 30.0,
            Self::Image => 10.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Video => "Follow the dancer (up to 30 s)",
            Self::Image => "Follow the picture (up to 10 s)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Request {
    /// fal endpoint, from [`MODELS`].
    pub model: String,
    /// The character picture (PNG/JPG/WEBP).
    pub character: PathBuf,
    /// The video of someone moving.
    pub motion: PathBuf,
    /// The span of the motion video to use, in seconds of that file.
    pub start: f64,
    pub end: f64,
    pub orientation: Orientation,
    /// Scene-setting only (where, light, clothes); the moves come from the video.
    pub prompt: String,
    /// Keep the reference video's own sound in the result (off for music videos).
    pub keep_sound: bool,
}

impl Request {
    pub fn new(character: PathBuf, motion: PathBuf, start: f64, end: f64) -> Self {
        Request { model: MODELS[0].0.into(), character, motion, start, end, orientation: Orientation::Video, prompt: String::new(), keep_sound: false }
    }

    pub fn seconds(&self) -> f64 {
        (self.end - self.start).max(0.0)
    }

    pub fn estimate(&self) -> f64 {
        self.seconds() * usd_per_second(&self.model)
    }

    /// Problems that would waste a paid run (errors) and things worth a look (warnings).
    /// `picture` and `video` are the probed sizes, when known.
    pub fn check(&self, picture: Option<(u32, u32)>, video: Option<&ProbeInfo>) -> (Vec<String>, Vec<String>) {
        let (mut errors, mut warnings) = (Vec::new(), Vec::new());
        if !MODELS.iter().any(|m| m.0 == self.model) {
            errors.push(format!("unknown model {}", self.model));
        }
        if !self.character.is_file() {
            errors.push(format!("character picture not found: {}", self.character.display()));
        }
        if !self.motion.is_file() {
            errors.push(format!("motion video not found: {}", self.motion.display()));
        }
        if let Some((w, h)) = picture {
            if w < MIN_SIDE || h < MIN_SIDE {
                errors.push(format!("the picture is {w}×{h}; Kling needs at least {MIN_SIDE}×{MIN_SIDE}"));
            }
            let a = w as f64 / h.max(1) as f64;
            if a < ASPECT_RANGE.0 || a > ASPECT_RANGE.1 {
                errors.push(format!("the picture's shape ({a:.2} wide per 1 tall) must be between {} and {}", ASPECT_RANGE.0, ASPECT_RANGE.1));
            }
        }
        if let Some(v) = video.filter(|v| v.width > 0 && v.height > 0) {
            if v.width.min(v.height) < MIN_SIDE {
                errors.push(format!("the motion video is {}×{}; Kling needs at least {MIN_SIDE} px each way", v.width, v.height));
            }
            if v.duration > 0.0 && self.end > v.duration + 0.05 {
                errors.push(format!("the span ends at {:.1} s but the motion video is only {:.1} s long", self.end, v.duration));
            }
            if self.keep_sound && !v.has_audio {
                warnings.push("the motion video has no sound to keep".into());
            }
        }
        if self.start < 0.0 || self.end <= self.start {
            errors.push("choose a span: the end must come after the start".into());
        } else if self.seconds() > self.orientation.max_seconds() + 1e-6 {
            errors.push(format!("{:.1} s is too long for \"{}\": at most {:.0} s", self.seconds(), self.orientation.label(), self.orientation.max_seconds()));
        } else if self.seconds() < MIN_SECONDS {
            warnings.push(format!("{:.1} s is very short; Kling may refuse spans under {MIN_SECONDS:.0} s", self.seconds()));
        }
        if mentions_moves(&self.prompt) {
            warnings.push("the prompt describes moves; the moves come from the video, so describe the scene instead (place, light, outfit)".into());
        }
        (errors, warnings)
    }

    /// The fal request body, given the uploaded files' URLs.
    pub fn body(&self, image_url: &str, video_url: &str) -> Value {
        let mut body = json!({
            "image_url": image_url,
            "video_url": video_url,
            "character_orientation": self.orientation.api(),
            "keep_original_sound": self.keep_sound,
        });
        if !self.prompt.trim().is_empty() {
            body["prompt"] = json!(self.prompt.trim());
        }
        body
    }

    /// Cuts the span, uploads both files, runs Kling and downloads the result into
    /// `out_dir`. `Ok(None)` if cancelled.
    pub fn generate(&self, key: &str, out_dir: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(f32, &str)) -> Result<Option<PathBuf>> {
        let picture = image_size(&self.character).ok();
        let video = ffmpeg::probe(&self.motion).ok();
        let (errors, _) = self.check(picture, video.as_ref());
        if !errors.is_empty() {
            bail!("{}", errors.join("; "));
        }
        std::fs::create_dir_all(out_dir)?;
        let stem = format!("motion-{}", crate::ai::video_gen::slug(&format!("{} {}", self.character.file_stem().unwrap_or_default().to_string_lossy(), self.motion.file_stem().unwrap_or_default().to_string_lossy())));
        let span = out_dir.join(format!("{stem}-reference.mp4"));
        progress(0.02, "Cutting the motion video…");
        cut_reference(&self.motion, self.start, self.seconds(), self.keep_sound, &span)?;
        progress(0.05, "Uploading the picture and the motion…");
        let image_url = lipsync::upload(key, &self.character, image_mime(&self.character))?;
        let video_url = lipsync::upload(key, &span, "video/mp4")?;
        let _ = std::fs::remove_file(&span);
        let mut out = out_dir.join(format!("{stem}.mp4"));
        let mut k = 2;
        while out.exists() {
            out = out_dir.join(format!("{stem}-{k}.mp4"));
            k += 1;
        }
        let Some(path) = lipsync::fal_run(key, &self.model, self.body(&image_url, &video_url), &out, "Kling is copying the moves…", cancel, progress)? else {
            return Ok(None);
        };
        crate::economics::record(crate::economics::Spend {
            kind: "video",
            model: &self.model,
            usd: self.estimate(),
            units: self.seconds(),
            unit: "second",
            output: Some(&path),
            source: "estimate",
            note: "fal.ai Kling motion control, list price per second of the reference span",
        });
        Ok(Some(path))
    }
}

/// Words that describe movement rather than the scene (fal's guide: the most common mistake).
fn mentions_moves(prompt: &str) -> bool {
    // Verbs only: "a dance studio" or "the dance floor" names a place, not a move.
    const MOVES: &[&str] = &["dancing", "dances", "spin", "spins", "spinning", "jump", "jumps", "jumping", "twirl", "twirls", "twirling", "choreography", "choreographed"];
    let p = prompt.to_ascii_lowercase();
    p.split(|c: char| !c.is_ascii_alphabetic()).any(|w| MOVES.contains(&w))
}

pub fn image_mime(p: &Path) -> &'static str {
    match p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).as_deref() {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

/// Width and height of a picture.
pub fn image_size(p: &Path) -> Result<(u32, u32)> {
    let info = ffmpeg::probe(p)?;
    if info.width == 0 || info.height == 0 {
        bail!("{} isn't a picture ffmpeg can read", p.display());
    }
    Ok((info.width, info.height))
}

/// Cuts `len` seconds from `offset` of `src` to an H.264 MP4, scaled down so its short side
/// is at most 1080 px; the sound is kept only when asked.
pub fn cut_reference(src: &Path, offset: f64, len: f64, keep_sound: bool, out: &Path) -> Result<()> {
    let scale = format!("scale='if(lt(iw,ih),min(iw,{s}),-2)':'if(lt(iw,ih),-2,min(ih,{s}))'", s = SEND_SHORT_SIDE);
    let mut cmd = ffmpeg::command(&ffmpeg::ffmpeg_bin());
    cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-ss", &format!("{:.3}", offset.max(0.0)), "-t", &format!("{len:.3}"), "-i"])
        .arg(src)
        .args(["-vf", &scale, "-c:v", "libx264", "-preset", "veryfast", "-crf", "18", "-pix_fmt", "yuv420p"]);
    if keep_sound {
        cmd.args(["-c:a", "aac", "-b:a", "192k"]);
    } else {
        cmd.arg("-an");
    }
    if !cmd.arg(out).status()?.success() {
        bail!("could not cut the motion video");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(w: u32, h: u32, d: f64, audio: bool) -> ProbeInfo {
        ProbeInfo { kind: crate::model::MediaKind::Video, duration: d, width: w, height: h, fps: 30.0, has_audio: audio }
    }

    fn files() -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join("rustcut-motion-test");
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("her.png"), dir.join("dance.mp4"));
        std::fs::write(&a, b"x").unwrap();
        std::fs::write(&b, b"x").unwrap();
        (a, b)
    }

    #[test]
    fn models_names_and_prices() {
        assert_eq!(model_id(""), MODELS[0].0);
        assert_eq!(model_id("pro"), MODELS[1].0);
        assert_eq!(model_id("v3-pro"), MODELS[3].0);
        assert_eq!(model_id("fal-ai/kling-video/v3/standard/motion-control"), MODELS[2].0);
        let (a, b) = files();
        let mut r = Request::new(a, b, 2.0, 12.0);
        assert!((r.estimate() - 0.70).abs() < 1e-9, "10 s on 2.6 Standard is 70¢");
        r.model = model_id("pro").into();
        assert!((r.estimate() - 1.12).abs() < 1e-9);
    }

    #[test]
    fn checks_sizes_lengths_and_prompt() {
        let (a, b) = files();
        let ok = Request::new(a.clone(), b.clone(), 1.0, 9.0);
        assert_eq!(ok.check(Some((1024, 1024)), Some(&info(1920, 1080, 20.0, true))), (vec![], vec![]));

        let (e, _) = ok.check(Some((300, 1024)), Some(&info(1920, 320, 20.0, true)));
        assert!(e.iter().any(|x| x.contains("300×1024")), "{e:?}");
        assert!(e.iter().any(|x| x.contains("1920×320")), "{e:?}");
        let (e, _) = ok.check(Some((3000, 1000)), None);
        assert!(e.iter().any(|x| x.contains("shape")), "{e:?}");

        let mut long = Request::new(a.clone(), b.clone(), 0.0, 14.0);
        long.orientation = Orientation::Image;
        assert!(long.check(None, None).0.iter().any(|x| x.contains("at most 10 s")));
        long.orientation = Orientation::Video;
        assert!(long.check(None, None).0.is_empty());
        assert!(long.check(None, Some(&info(1280, 720, 8.0, false))).0.iter().any(|x| x.contains("only 8.0 s")));

        let mut short = Request::new(a.clone(), b.clone(), 0.0, 2.0);
        short.prompt = "She dances on a rooftop".into();
        short.keep_sound = true;
        let (e, w) = short.check(None, Some(&info(1280, 720, 8.0, false)));
        assert!(e.is_empty(), "{e:?}");
        assert!(w.iter().any(|x| x.contains("very short")) && w.iter().any(|x| x.contains("describe the scene")) && w.iter().any(|x| x.contains("no sound")), "{w:?}");

        let mut studio = Request::new(a.clone(), b.clone(), 0.0, 5.0);
        studio.prompt = "in a bright dance studio, polished dance floor".into();
        assert!(studio.check(None, None).1.is_empty(), "a dance studio is a place");

        let missing = Request::new("nope.png".into(), b, 0.0, 5.0);
        assert!(missing.check(None, None).0.iter().any(|x| x.contains("picture not found")));
        let backwards = Request::new(a.clone(), a, 5.0, 4.0);
        assert!(backwards.check(None, None).0.iter().any(|x| x.contains("end must come after")));
    }

    #[test]
    fn request_body() {
        let (a, b) = files();
        let mut r = Request::new(a, b, 0.0, 5.0);
        let body = r.body("https://img", "https://vid");
        assert_eq!(body, json!({ "image_url": "https://img", "video_url": "https://vid", "character_orientation": "video", "keep_original_sound": false }));
        r.prompt = "  on a rooftop at night, city lights behind her ".into();
        r.orientation = Orientation::Image;
        r.keep_sound = true;
        let body = r.body("u", "v");
        assert_eq!(body["prompt"], "on a rooftop at night, city lights behind her");
        assert_eq!(body["character_orientation"], "image");
        assert_eq!(body["keep_original_sound"], true);
        assert_eq!(Orientation::parse("Picture"), Some(Orientation::Image));
    }

    #[test]
    fn cuts_the_span_small_and_silent() {
        if !ffmpeg::is_available() {
            return;
        }
        let dir = std::env::temp_dir().join("rustcut-motion-cut");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.mp4");
        let ok = ffmpeg::command(&ffmpeg::ffmpeg_bin())
            .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=2560x1440:r=30:d=6", "-f", "lavfi", "-i", "sine=d=6", "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-shortest"])
            .arg(&src)
            .status()
            .unwrap()
            .success();
        assert!(ok);
        let out = dir.join("cut.mp4");
        cut_reference(&src, 1.0, 3.0, false, &out).unwrap();
        let i = ffmpeg::probe(&out).unwrap();
        assert_eq!((i.width, i.height), (1920, 1080));
        assert!((i.duration - 3.0).abs() < 0.15, "{}", i.duration);
        assert!(!i.has_audio);
        cut_reference(&src, 1.0, 3.0, true, &out).unwrap();
        assert!(ffmpeg::probe(&out).unwrap().has_audio);
    }

    /// PAID, manual: `MC_IMAGE=her.png MC_VIDEO=dance.mp4 [MC_START=0 MC_END=5 MC_MODEL=standard|pro|v3|v3-pro
    /// MC_ORIENT=video|image MC_PROMPT="on a rooftop at night" MC_SOUND=1 MC_OUT=folder MC_DRY=1]
    /// cargo test --release --offline --lib motion_control_live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn motion_control_live() {
        let (Ok(image), Ok(video)) = (std::env::var("MC_IMAGE"), std::env::var("MC_VIDEO")) else { return };
        let num = |k: &str, d: f64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
        let mut r = Request::new(image.into(), video.into(), num("MC_START", 0.0), num("MC_END", 5.0));
        r.model = model_id(&std::env::var("MC_MODEL").unwrap_or_default()).into();
        r.orientation = Orientation::parse(&std::env::var("MC_ORIENT").unwrap_or_default()).unwrap_or_default();
        r.prompt = std::env::var("MC_PROMPT").unwrap_or_default();
        r.keep_sound = std::env::var("MC_SOUND").is_ok();
        let (errors, warnings) = r.check(image_size(&r.character).ok(), ffmpeg::probe(&r.motion).ok().as_ref());
        println!("{} · {:.1} s · {} · estimate ${:.2}", model_label(&r.model), r.seconds(), r.orientation.label(), r.estimate());
        for w in &warnings {
            println!("warning: {w}");
        }
        assert!(errors.is_empty(), "{errors:?}");
        if std::env::var("MC_DRY").is_ok() {
            return;
        }
        let key = crate::ai::openrouter::AiSettings::load().fal_key().expect("fal key in RustCut settings");
        let out = PathBuf::from(std::env::var("MC_OUT").expect("MC_OUT folder"));
        let cancel = AtomicBool::new(false);
        let path = r.generate(&key, &out, &cancel, &mut |p, s| if (p * 100.0) as i32 % 20 == 0 { println!("  {s}") }).unwrap().unwrap();
        let info = ffmpeg::probe(&path).unwrap();
        println!("video: {} ({:.2} s, {}x{}, {} fps, audio {})", path.display(), info.duration, info.width, info.height, info.fps, info.has_audio);
    }
}
