//! Reshoot one clip on the timeline from a prompt: draw a new still (keeping the
//! storyboard's style and cast, and optionally the current shot's look), animate it,
//! and swap it in for just that cut — other uses of the same storyboard shot stay.

use crate::ai::image_gen;
use crate::ai::openrouter::Client;
use crate::ai::storyboard::{self, Shot, Storyboard};
use crate::ai::video_gen::{self, Generated, VideoModel};
use crate::media::ffmpeg::ProbeInfo;
use crate::model::{Id, MediaKind, Project};
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// Where the clip came from, for pre-filling the prompt.
#[derive(Clone, Debug, Default)]
pub struct Source {
    pub storyboard: Option<Storyboard>,
    /// The storyboard shot this clip is a cut of.
    pub shot: Option<usize>,
    /// The clip is a lip-sync performance (its lip-sync should be redone after a reshoot).
    pub performance: bool,
}

impl Source {
    pub fn description(&self) -> String {
        self.shot_ref().map(|s| s.description.clone()).unwrap_or_default()
    }
    pub fn motion(&self) -> String {
        self.shot_ref().map(|s| s.motion.clone()).unwrap_or_default()
    }
    pub fn no_lead(&self) -> bool {
        self.shot_ref().is_some_and(|s| s.no_lead)
    }
    fn shot_ref(&self) -> Option<&Shot> {
        self.storyboard.as_ref().zip(self.shot).and_then(|(sb, i)| sb.shots.get(i))
    }
}

/// The storyboard shot number in a file name like `shot-16-video.mp4` or
/// `performance-shot-16-video-mp4-1.mp4`.
pub fn shot_number(name: &str) -> Option<usize> {
    let lower = name.to_lowercase();
    let at = lower.find("shot-")? + 5;
    let digits: String = lower[at..].chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok().filter(|&n| n >= 1)
}

/// The clip's media first, then the media it replaced (lip-sync takes, reshoots,
/// rollbacks), oldest first — a lip-sync take's prompts are its original shot's.
fn media_history(project: &Project, clip: Id, current: Id) -> Vec<Id> {
    let mut ids = vec![current];
    let older = project.takes.get(&clip).into_iter().flatten().copied().chain(project.versions.get(&clip).into_iter().flatten().map(|v| v.media));
    for m in older {
        if !ids.contains(&m) && project.media(m).is_some() {
            ids.push(m);
        }
    }
    ids
}

pub fn find_source(project: &Project, clip: Id) -> Source {
    let Some(media) = project.clip(clip).and_then(|c| c.media_id()).and_then(|m| project.media(m)) else { return Source::default() };
    let name = media.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let performance = name.starts_with("performance-") || media.path.components().any(|c| c.as_os_str() == "lipsync");
    let load = |d: &Path| d.join("storyboard.json").is_file().then(|| Storyboard::load(&d.join("storyboard.json")).ok()).flatten();
    // Every storyboard folder in the project (for exact video matches and the style fallback).
    let mut dirs: Vec<PathBuf> = Vec::new();
    for p in project.media.iter().map(|m| &m.path) {
        if let Some(d) = p.parent() {
            if d.join("storyboard.json").is_file() && !dirs.iter().any(|x| x == d) {
                dirs.push(d.to_path_buf());
            }
        }
    }
    for id in media_history(project, clip, media.id) {
        let Some(path) = project.media(id).map(|m| m.path.clone()) else { continue };
        // Its own folder: a planned storyboard, or a new shot's one-shot storyboard.
        // The number in the file name only counts here — every new shot is `shot-01-video.mp4`,
        // so in another folder's storyboard it would point at the wrong shot.
        if let Some(sb) = path.parent().and_then(load) {
            let own = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if let Some(i) = sb.shots.iter().position(|s| s.video.as_deref() == Some(path.as_path())).or_else(|| shot_number(&own).filter(|&n| n <= sb.shots.len()).map(|n| n - 1)) {
                return Source { storyboard: Some(sb), shot: Some(i), performance };
            }
        }
        for d in &dirs {
            let Some(sb) = load(d) else { continue };
            if let Some(i) = sb.shots.iter().position(|s| s.video.as_deref() == Some(path.as_path())) {
                return Source { storyboard: Some(sb), shot: Some(i), performance };
            }
        }
    }
    // Unknown shot: keep a storyboard for the style and cast, but don't guess the prompts.
    let fallback = media.path.parent().and_then(load).or_else(|| dirs.iter().filter_map(|d| load(d)).max_by_key(|sb| sb.shots.len()));
    Source { storyboard: fallback, shot: None, performance }
}

/// A one-shot storyboard for the reshoot (keeps the original's style, cast and lead).
pub fn one_shot(project: &Project, src: &Source, description: &str, motion: &str, seconds: f64, no_lead: bool, dir: &Path) -> Storyboard {
    let shot = Shot { description: description.trim().to_string(), motion: motion.trim().to_string(), caption: String::new(), seconds, frame: None, approved: false, video: None, no_lead };
    match &src.storyboard {
        Some(sb) => {
            let mut sb = sb.clone();
            sb.shots = vec![shot];
            sb.slots.clear();
            sb.song_clip = None;
            sb.spent = 0.0;
            sb.dir = dir.to_path_buf();
            sb
        }
        None => Storyboard {
            brief: String::new(),
            aspect: project.aspect,
            title: "Reshoot".into(),
            style: String::new(),
            script: String::new(),
            music: String::new(),
            shots: vec![shot],
            dir: dir.to_path_buf(),
            spent: 0.0,
            slots: Vec::new(),
            song_clip: None,
            fresh_analysis: None,
            character: None,
            cast: Vec::new(),
            resolution: String::new(),
        },
    }
}

// ── writing the prompts from a short idea ───────────────────────────────────

const PROMPT_SYSTEM: &str = "You write the two prompts for ONE realistic AI music-video shot: the scene prompt (the first frame, for an image model) and the motion prompt (for an image-to-video model). \
You get the user's short idea for the new shot, the shot's length, the video's style, the cast names, and the shot it replaces.\n\
- description: the FIRST frame as a real photograph, in short plain literal sentences: the shot type first (Close up, Medium shot, Wide shot…), who, what they are doing at that instant, where, the light source and the lens (85mm for faces, 35mm for rooms). \
Follow the user's idea; keep anything it doesn't change (wardrobe, setting, time of day, light, palette) from the replaced shot and the style. Add small real-world details (natural skin texture, loose strands of hair, creases). \
Name a cast member exactly as given whenever they are in the shot, and never name one who isn't. Phones, monitors and signs are blank or a soft glow: no readable text, letters or logos. End with: No readable text or logos.\n\
- motion: ONE simple camera move and ONE action that fit the length (1-2 s: almost still; 3-4 s: one clear action with a slow move; 5 s or more: one continuous move with a small arc of action). \
Physically plausible, no whip pans or spins on faces. If a named person is in the shot, add: Their face, skin tone and features stay exactly the same throughout. End with: One continuous shot, no cuts.\n\
- cast_in_shot: true when any named cast member appears in the shot.\n\
Never name real celebrities or brands. Keep it classy, non-explicit.";

/// The chat messages for [`write_prompts`].
pub fn prompt_messages(idea: &str, seconds: f64, style: &str, cast: &[String], old_description: &str, old_motion: &str) -> serde_json::Value {
    let user = format!(
        "Idea for the new shot: {}\nLength: {:.1} s\nStyle of the video: {}\nCast (name them exactly): {}\nThe shot it replaces: {}\nIts motion: {}",
        idea.trim(),
        seconds,
        if style.trim().is_empty() { "(not given)" } else { style.trim() },
        if cast.is_empty() { "(none)".to_string() } else { cast.join(", ") },
        if old_description.trim().is_empty() { "(none)" } else { old_description.trim() },
        if old_motion.trim().is_empty() { "(none)" } else { old_motion.trim() },
    );
    serde_json::json!([{ "role": "system", "content": PROMPT_SYSTEM }, { "role": "user", "content": user }])
}

pub fn prompt_schema() -> serde_json::Value {
    serde_json::json!({
        "type": "object",
        "properties": {
            "description": { "type": "string" },
            "motion": { "type": "string" },
            "cast_in_shot": { "type": "boolean" }
        },
        "required": ["description", "motion", "cast_in_shot"],
        "additionalProperties": false
    })
}

/// New scene and motion prompts for the reshoot.
#[derive(Clone, Debug, PartialEq)]
pub struct Prompts {
    pub description: String,
    pub motion: String,
    pub cast_in_shot: bool,
    pub cost: f64,
}

/// Reads the model's reply.
pub fn parse_prompts(v: &serde_json::Value, cost: f64) -> Result<Prompts> {
    let s = |k: &str| v[k].as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
    let (description, motion) = (s("description"), s("motion"));
    if description.is_empty() || motion.is_empty() {
        bail!("the prompts came back empty");
    }
    Ok(Prompts { description, motion, cast_in_shot: v["cast_in_shot"].as_bool().unwrap_or(true), cost })
}

/// Writes the scene and motion prompts from the user's short `idea` with the editor model
/// (≈ 1¢), keeping the storyboard's style and cast and what the old shot looked like.
pub fn write_prompts(client: &Client, model: &str, src: &Source, idea: &str, seconds: f64, old_description: &str, old_motion: &str) -> Result<Prompts> {
    if idea.trim().is_empty() {
        bail!("describe the scene first");
    }
    let sb = src.storyboard.as_ref();
    let style = sb.map(|s| s.style.as_str()).unwrap_or("");
    let cast: Vec<String> = sb.map(|s| s.cast.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let (v, usage) = client.chat_json(model, prompt_messages(idea, seconds, style, &cast, old_description, old_motion), "reshoot_prompts", prompt_schema())?;
    parse_prompts(&v, usage.cost)
}

/// A fresh folder for this reshoot, outside any storyboard folder (so re-assembling
/// the storyboard never removes it).
pub fn work_dir(project_path: Option<&Path>, clip: Id) -> PathBuf {
    let root = video_gen::output_dir(project_path).join("reshoots");
    let mut n = 1;
    loop {
        let d = root.join(format!("clip-{clip}-{n}"));
        if !d.exists() {
            return d;
        }
        n += 1;
    }
}

/// The current shot's middle frame, used as a look reference.
pub fn current_look(project: &Project, clip: Id, dir: &Path) -> Result<PathBuf> {
    let c = project.clip(clip).ok_or_else(|| anyhow!("the clip was removed"))?;
    let m = c.media_id().and_then(|m| project.media(m)).ok_or_else(|| anyhow!("no media"))?;
    if m.kind == MediaKind::Image {
        return Ok(m.path.clone());
    }
    std::fs::create_dir_all(dir)?;
    let jpg = video_gen::frame_jpeg(&m.path, c.source_in + c.duration * c.speed * 0.5, 1280)?;
    let out = dir.join("current-look.jpg");
    std::fs::write(&out, jpg)?;
    Ok(out)
}

/// Draws (or redraws) the reshoot still. Returns its path and cost.
pub fn draw(client: &Client, sb: &mut Storyboard, model: &str, look: Option<&Path>) -> Result<(PathBuf, f64)> {
    if sb.shots[0].description.is_empty() {
        bail!("describe what the new shot should show");
    }
    std::fs::create_dir_all(&sb.dir)?;
    let models = image_gen::list_models(client).unwrap_or_default();
    let cost = storyboard::generate_frame(client, sb, 0, model, &models, look)?;
    let frame = sb.shots[0].frame.clone().ok_or_else(|| anyhow!("no image came back"))?;
    Ok((frame, cost))
}

/// An accessory (sunglasses, a chain, a hat…) from a photo, put on a character in the
/// reshoot: either edited into the current frame (the scene stays as it is) or drawn
/// into a new still from the shot's prompt.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Accessory {
    /// The photo of the accessory.
    pub image: PathBuf,
    /// Who wears it, as named in the shot ("Aishyla"); empty = the main character.
    pub wearer: String,
    /// What it is and where it goes ("rimless gradient sunglasses on her face").
    pub what: String,
    /// Edit the current frame instead of redrawing the scene from the prompt.
    pub edit_current: bool,
}

impl Accessory {
    fn who(&self) -> String {
        let w = self.wearer.trim();
        if w.is_empty() { "the main character".into() } else { w.to_string() }
    }

    fn thing(&self) -> String {
        let t = self.what.trim();
        if t.is_empty() { "accessory".into() } else { t.to_string() }
    }

    /// The prompt for editing the current frame (reference 1) with the accessory (reference 2).
    pub fn edit_prompt(&self) -> String {
        let (who, thing) = (self.who(), self.thing());
        format!(
            "Edit the first reference image, a frame from a music video: {who} now wears the {thing} shown in the second reference image. \
             Copy it exactly: its shape, frame, colour, lens tint, material, finish and size, fitted naturally to {who} with correct perspective, reflections and shadows that match the scene's lighting. \
             Keep everything else exactly the same: {who}'s face, features, expression, skin tone, hair and pose, the wardrobe, any other people, the setting, lighting, colours, framing and camera angle. \
             Do not copy any logo, brand mark, monogram or text from the second image; the {thing} has none. \
             Photorealistic, the same aspect ratio as the first image, no added text."
        )
    }

    /// The note for the accessory reference when redrawing from the prompt ("Reference image N …").
    pub fn redraw_note(&self) -> String {
        format!(
            "shows the {thing} {who} wears in this shot: copy its shape, frame, colour, lens tint, material and size exactly and fit it naturally; no logo, brand mark or text on it; ignore anything else in that image.",
            thing = self.thing(),
            who = self.who()
        )
    }

    /// Added to the motion prompt so the video model keeps the accessory on.
    pub fn motion_note(&self) -> String {
        format!("{} keeps wearing the {} throughout; it stays exactly the same and does not slip, change or disappear.", self.who(), self.thing())
    }
}

/// The cast member to put the accessory on: the first one named in the description,
/// else the first in the cast; empty without a cast.
pub fn default_wearer(src: &Source, description: &str) -> String {
    let Some(sb) = &src.storyboard else { return String::new() };
    let lower = description.to_lowercase();
    sb.cast
        .iter()
        .find(|c| c.name.split_whitespace().next().is_some_and(|w| lower.contains(&w.to_lowercase())))
        .or_else(|| sb.cast.first())
        .map(|c| c.name.clone())
        .unwrap_or_default()
}

/// Draws the reshoot still with `acc`: an edit of `current` (the shot's frame), or a
/// redraw from the shot's prompt with the accessory photo as an extra reference.
pub fn draw_accessory(client: &Client, sb: &mut Storyboard, model: &str, current: Option<&Path>, acc: &Accessory) -> Result<(PathBuf, f64)> {
    if !acc.image.is_file() {
        bail!("choose a photo of the accessory first");
    }
    std::fs::create_dir_all(&sb.dir)?;
    let models = image_gen::list_models(client).unwrap_or_default();
    let cost = if acc.edit_current {
        let current = current.ok_or_else(|| anyhow!("couldn't grab the current frame of this clip"))?;
        let m = models.iter().find(|m| m.id == model);
        if m.is_some_and(|m| !m.reference_input) {
            bail!("{model} can't edit images; pick an image model that can (e.g. Gemini) in AI settings");
        }
        let (cw, ch) = sb.aspect.size_for(1080);
        let read = |p: &Path| -> Result<(Vec<u8>, &'static str)> { Ok((std::fs::read(p)?, storyboard::mime_for(p))) };
        let req = image_gen::ImageRequest {
            model: model.to_string(),
            prompt: acc.edit_prompt(),
            aspect_ratio: m.and_then(|m| m.pick_aspect(cw as f64, ch as f64)),
            resolution: m.and_then(image_gen::ImageModel::pick_resolution),
            transparent: false,
            references: vec![read(current)?, read(&acc.image)?],
        };
        storyboard::finish_frame(client, sb, 0, &req)?
    } else {
        if sb.shots[0].description.is_empty() {
            bail!("describe what the new shot should show");
        }
        storyboard::generate_frame_with(client, sb, 0, model, &models, current, &[(acc.image.clone(), acc.redraw_note())])?
    };
    let frame = sb.shots[0].frame.clone().ok_or_else(|| anyhow!("no image came back"))?;
    Ok((frame, cost))
}

/// Animates the drawn still. `Ok(None)` if cancelled.
pub fn animate(client: &Client, sb: &Storyboard, m: &VideoModel, cancel: &AtomicBool, report: &mut dyn FnMut(f32, &str)) -> Result<Option<Generated>> {
    storyboard::animate_shot(client, sb, 0, m, false, cancel, report)
}

pub fn estimate_animation(sb: &Storyboard, m: &VideoModel) -> Option<f64> {
    storyboard::estimate_video_cost(sb, &[0], m, false).map(|(c, _)| c)
}

/// The provider's refusal (or failure) of the job, if that is why animating failed.
pub fn refusal(e: &anyhow::Error) -> Option<&video_gen::JobFailed> {
    e.downcast_ref()
}

fn vendor(id: &str) -> &str {
    id.split('/').next().unwrap_or(id)
}

/// A model to retry with after the `tried` ones refused the still: the cheapest
/// image-to-video model, preferring other vendors (their content filters differ).
pub fn next_model<'a>(sb: &Storyboard, models: &'a [VideoModel], tried: &[String]) -> Option<&'a VideoModel> {
    models
        .iter()
        .filter(|m| m.first_frame && m.generates() && !tried.contains(&m.id))
        .filter_map(|m| {
            let same_vendor = tried.iter().any(|t| vendor(t) == vendor(&m.id));
            estimate_animation(sb, m).map(|c| (m, same_vendor, c))
        })
        .min_by(|a, b| (a.1, a.2).partial_cmp(&(b.1, b.2)).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(m, ..)| m)
}

/// Swaps the new footage in for `clip`: same place, length (or shorter if the
/// generated clip is), look and volume.
pub fn apply(project: &mut Project, clip: Id, path: &Path, info: ProbeInfo) -> Result<Id> {
    let (ti, _) = project.locate(clip).ok_or_else(|| anyhow!("the clip was removed"))?;
    let old = project.remove_clip(clip).ok_or_else(|| anyhow!("the clip was removed"))?;
    let len = info.duration.max(0.1);
    let media = project.add_media(info.into_media_item(path.to_path_buf()));
    let mut c = project.new_media_clip(media, old.start).ok_or_else(|| anyhow!("could not use the new footage"))?;
    c.start = old.start;
    c.source_in = 0.0;
    c.duration = old.duration.min(len);
    c.transform = old.transform;
    c.filter = old.filter;
    c.adjust = old.adjust;
    c.opacity = old.opacity;
    c.transition_in = old.transition_in;
    c.volume = old.volume;
    let id = c.id;
    project.tracks[ti].clips.push(c);
    project.sort_track(ti);
    project.record_version(&old, id, "reshoot");
    Ok(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MediaItem;

    #[test]
    fn accessory_prompts_name_the_wearer_and_ban_logos() {
        let a = Accessory { image: "glasses.png".into(), wearer: "Aishyla".into(), what: "rimless gradient sunglasses".into(), edit_current: true };
        let e = a.edit_prompt();
        assert!(e.contains("Aishyla now wears the rimless gradient sunglasses shown in the second reference image"));
        assert!(e.contains("Keep everything else exactly the same") && e.contains("logo"));
        assert!(a.redraw_note().starts_with("shows the rimless gradient sunglasses Aishyla wears"));
        assert!(a.motion_note().starts_with("Aishyla keeps wearing the rimless gradient sunglasses"));
        let blank = Accessory::default();
        assert!(blank.edit_prompt().contains("the main character now wears the accessory"));
    }

    #[test]
    fn default_wearer_is_the_cast_member_in_the_shot() {
        let cast = vec![
            storyboard::CastMember { name: "Aidan B.".into(), photo: "a.png".into() },
            storyboard::CastMember { name: "Aishyla".into(), photo: "b.png".into() },
        ];
        let p = Project::default();
        let mut sb = one_shot(&p, &Source::default(), "x", "y", 4.0, false, Path::new("."));
        sb.cast = cast;
        let src = Source { storyboard: Some(sb), shot: Some(0), performance: false };
        assert_eq!(default_wearer(&src, "Close-up of Aishyla by the pool"), "Aishyla");
        assert_eq!(default_wearer(&src, "A wide shot of the skyline"), "Aidan B.");
        assert_eq!(default_wearer(&Source::default(), "Aishyla"), "");
    }

    #[test]
    fn prompt_writer_gets_the_idea_style_and_cast() {
        let m = prompt_messages("he pulls off the VR headset, startled", 6.0, "35mm, moody night", &["Aidan B.".into()], "Aidan B. asleep on a couch", "slow push-in");
        let user = m[1]["content"].as_str().unwrap();
        assert!(user.contains("Idea for the new shot: he pulls off the VR headset, startled"));
        assert!(user.contains("Length: 6.0 s") && user.contains("Cast (name them exactly): Aidan B."));
        assert!(user.contains("The shot it replaces: Aidan B. asleep on a couch") && user.contains("Its motion: slow push-in"));
        assert!(m[0]["content"].as_str().unwrap().contains("One continuous shot, no cuts"));
        let none = prompt_messages("a lightning strike", 2.0, "", &[], "", "");
        assert!(none[1]["content"].as_str().unwrap().contains("Cast (name them exactly): (none)"));

        let p = parse_prompts(&serde_json::json!({"description": " Close up.  Aidan B. wakes. ", "motion": "Push-in. One continuous shot, no cuts.", "cast_in_shot": true}), 0.004).unwrap();
        assert_eq!(p.description, "Close up. Aidan B. wakes.");
        assert!(p.cast_in_shot && (p.cost - 0.004).abs() < 1e-9);
        assert!(parse_prompts(&serde_json::json!({"description": "", "motion": "x", "cast_in_shot": false}), 0.0).is_err());
    }

    #[test]
    fn reads_shot_numbers_from_file_names() {
        assert_eq!(shot_number("shot-16-video.mp4"), Some(16));
        assert_eq!(shot_number("performance-shot-16-video-mp4-1.mp4"), Some(16));
        assert_eq!(shot_number("shot-03.png"), Some(3));
        assert_eq!(shot_number("broll.mp4"), None);
    }

    #[test]
    fn finds_the_storyboard_shot_and_prefills() {
        let dir = std::env::temp_dir().join(format!("rc-reshoot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = dir.join("shot-02-video.mp4");
        let mut p = Project::default();
        let mut sb = one_shot(&p, &Source::default(), "Aishyla on the rooftop", "slow crane up", 4.0, false, &dir);
        sb.shots.push(Shot { description: "Rain street, Aishyla sings".into(), motion: "orbit".into(), caption: String::new(), seconds: 4.0, frame: None, approved: true, video: Some(video.clone()), no_lead: false });
        sb.style = "moody neon".into();
        sb.save().unwrap();
        let m = p.add_media(MediaItem { id: 0, path: video, name: "shot-02-video.mp4".into(), kind: MediaKind::Video, duration: 6.0, width: 1280, height: 720, fps: 24.0, has_audio: false });
        let c = p.new_media_clip(m, 0.0).unwrap();
        let id = c.id;
        p.append_to_main(c);
        let src = find_source(&p, id);
        assert_eq!(src.shot, Some(1));
        assert_eq!(src.description(), "Rain street, Aishyla sings");
        assert!(!src.performance);
        let one = one_shot(&p, &src, "Close-up, she sings in the rain", "push-in", 3.7, false, &dir.join("r1"));
        assert_eq!(one.shots.len(), 1);
        assert_eq!(one.style, "moody neon", "keeps the storyboard's look");
        assert!(one.slots.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_shots_and_their_lipsync_takes_get_their_own_prompts() {
        let root = std::env::temp_dir().join(format!("rc-reshoot-new-{}", std::process::id()));
        let (main_dir, new_dir, bare_dir, lips_dir) = (root.join("music-video-x"), root.join("new shots").join("steel-door"), root.join("new shots").join("no-board"), root.join("lipsync"));
        for d in [&main_dir, &new_dir, &bare_dir, &lips_dir] {
            std::fs::create_dir_all(d).unwrap();
        }
        let shot = |d: &str, v: Option<PathBuf>| Shot { description: d.into(), motion: "m".into(), caption: String::new(), seconds: 4.0, frame: None, approved: true, video: v, no_lead: false };
        let mut p = Project::default();
        let mut main = one_shot(&p, &Source::default(), "x", "y", 4.0, false, &main_dir);
        main.shots = vec![shot("Glass tower at midnight", Some(main_dir.join("shot-01-video.mp4"))), shot("Lobby", Some(main_dir.join("shot-02-video.mp4")))];
        main.save().unwrap();
        let mut one = one_shot(&p, &Source::default(), "x", "y", 4.0, false, &new_dir);
        one.shots = vec![shot("Open steel door of the interrogation room", None)];
        one.save().unwrap();
        let mut add = |path: PathBuf| p.add_media(MediaItem { id: 0, name: path.file_name().unwrap().to_string_lossy().into(), path, kind: MediaKind::Video, duration: 4.0, width: 1280, height: 720, fps: 24.0, has_audio: false });
        let tower = add(main_dir.join("shot-01-video.mp4"));
        let door = add(new_dir.join("shot-01-video.mp4"));
        let bare = add(bare_dir.join("shot-01-video.mp4"));
        let take = add(lips_dir.join("lipsync-shot-01-video-mp4-9.mp4"));
        let mut clip = |m: Id| {
            let c = p.new_media_clip(m, 0.0).unwrap();
            let id = c.id;
            p.append_to_main(c);
            id
        };
        let (c_tower, c_door, c_bare, c_take, c_loose) = (clip(tower), clip(door), clip(bare), clip(take), clip(take));
        p.record_take(c_take, c_take, Some(door), take);

        assert_eq!(find_source(&p, c_tower).description(), "Glass tower at midnight");
        assert_eq!(find_source(&p, c_door).description(), "Open steel door of the interrogation room", "a new shot's own storyboard");
        let src = find_source(&p, c_take);
        assert_eq!(src.description(), "Open steel door of the interrogation room", "a lip-sync take follows its original");
        assert!(src.performance);
        let bare_src = find_source(&p, c_bare);
        assert_eq!((bare_src.shot, bare_src.description()), (None, String::new()), "no guess from another folder's shot 1");
        assert_eq!(bare_src.storyboard.map(|s| s.shots.len()), Some(2), "keeps the main storyboard for style and cast");
        assert_eq!(find_source(&p, c_loose).description(), "", "a take with no history isn't guessed either");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn retries_with_another_vendor_first() {
        let models = video_gen::parse_models(&serde_json::json!({ "data": [
            { "id": "google/veo-3.1-lite", "supported_durations": [4, 6, 8], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "supported_frame_images": ["first_frame"],
              "pricing_skus": { "duration_seconds_without_audio_720p": "0.03" } },
            { "id": "google/veo-3.1", "supported_durations": [4, 6, 8], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "supported_frame_images": ["first_frame"],
              "pricing_skus": { "duration_seconds_without_audio_720p": "0.04" } },
            { "id": "x-ai/grok-imagine-video-1.5-lite", "supported_durations": [4, 5], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "supported_frame_images": ["first_frame"],
              "pricing_skus": { "cents_per_video_output_second_720p": "4" } },
            { "id": "alibaba/wan-2.6", "supported_durations": [5, 10], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "supported_frame_images": ["first_frame"],
              "pricing_skus": { "image_to_video_duration_seconds_720p": "0.10" } },
            { "id": "acme/text-only", "supported_durations": [4], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "pricing_skus": { "duration_seconds_720p": "0.01" } }
        ]}));
        let sb = one_shot(&Project::default(), &Source::default(), "beach walk", "", 4.0, false, Path::new("."));
        let pick = |tried: &[&str]| next_model(&sb, &models, &tried.iter().map(|s| s.to_string()).collect::<Vec<_>>()).map(|m| m.id.clone());
        assert_eq!(pick(&[]).as_deref(), Some("google/veo-3.1-lite"), "cheapest image-to-video model");
        assert_eq!(pick(&["google/veo-3.1-lite"]).as_deref(), Some("x-ai/grok-imagine-video-1.5-lite"), "skips Google's other model");
        assert_eq!(pick(&["google/veo-3.1-lite", "x-ai/grok-imagine-video-1.5-lite", "alibaba/wan-2.6"]).as_deref(), Some("google/veo-3.1"));
        assert_eq!(pick(&["google/veo-3.1-lite", "google/veo-3.1", "x-ai/grok-imagine-video-1.5-lite", "alibaba/wan-2.6"]), None);
    }

    #[test]
    fn recognises_refusals() {
        let refused: anyhow::Error = video_gen::JobFailed { model: "google/veo-3.1-lite".into(), state: "failed".into(), reason: "violates usage guidelines".into() }.into();
        let refused = refused.context("animating");
        assert_eq!(refusal(&refused).map(|f| f.model.as_str()), Some("google/veo-3.1-lite"));
        assert!(format!("{refused:#}").contains("try another model"));
        assert!(refusal(&anyhow!("network down")).is_none());
    }

    #[test]
    fn swaps_only_that_clip() {
        let mut p = Project::default();
        let v = p.add_media(MediaItem { id: 0, path: "shot-16-video.mp4".into(), name: "shot-16-video.mp4".into(), kind: MediaKind::Video, duration: 6.0, width: 1280, height: 720, fps: 24.0, has_audio: false });
        let mut ids = Vec::new();
        for _ in 0..3 {
            let mut c = p.new_media_clip(v, 0.0).unwrap();
            c.duration = 3.7;
            c.volume = 0.0;
            ids.push(c.id);
            p.append_to_main(c);
        }
        let info = ProbeInfo { kind: MediaKind::Video, duration: 5.0, width: 1280, height: 720, fps: 24.0, has_audio: false };
        let new = apply(&mut p, ids[1], Path::new("reshoot.mp4"), info).unwrap();
        let main = p.main_track();
        let clips = &p.tracks[main].clips;
        assert_eq!(clips.len(), 3);
        assert_eq!(clips[1].id, new);
        assert!((clips[1].start - 3.7).abs() < 1e-9 && (clips[1].duration - 3.7).abs() < 1e-9);
        assert_eq!(clips[1].volume, 0.0);
        assert_eq!(clips[0].media_id(), Some(v), "other cuts of the shot are untouched");
        assert_eq!(clips[2].media_id(), Some(v));
    }

    /// Paid (≈ 7¢): `ACC_FRAME=<current frame> ACC_IMAGE=<accessory photo> ACC_OUT=<dir>
    /// [ACC_WEARER] [ACC_WHAT] [ACC_REDRAW=<description>]` draws the still with the accessory.
    #[test]
    #[ignore]
    fn accessory_live() {
        let (Ok(frame), Ok(image), Ok(out)) = (std::env::var("ACC_FRAME"), std::env::var("ACC_IMAGE"), std::env::var("ACC_OUT")) else { return };
        let settings = crate::ai::openrouter::AiSettings::load();
        let client = Client::new(settings.api_key().expect("no OpenRouter key"));
        let redraw = std::env::var("ACC_REDRAW").ok();
        let acc = Accessory {
            image: image.into(),
            wearer: std::env::var("ACC_WEARER").unwrap_or_default(),
            what: std::env::var("ACC_WHAT").unwrap_or_default(),
            edit_current: redraw.is_none(),
        };
        let mut sb = one_shot(&Project::default(), &Source::default(), redraw.as_deref().unwrap_or("x"), "", 4.0, false, Path::new(&out));
        let (path, cost) = draw_accessory(&client, &mut sb, &settings.image_model, Some(Path::new(&frame)), &acc).unwrap();
        println!("model {} · still {} · cost ${cost:.4}", settings.image_model, path.display());
    }
}

