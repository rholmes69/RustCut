//! Break one timeline clip into a run of short shots (1–6 s each), the way realistic
//! AI scenes are built: a shot list with a shot type, a first-frame description and
//! one simple move per shot, written by a language model, then drawn, animated and
//! placed back to back over the original clip. Also writes the whole run as one
//! timecoded multi-shot prompt ("0-2s: Close up … 2-6s: Cut to …") for other tools.

use crate::ai::openrouter::Client;
use crate::ai::reshoot::Source;
use crate::ai::storyboard::{Shot, Storyboard};
use crate::ai::video_gen::{self, GenRequest, Generated, VideoModel};
use crate::media::ffmpeg::ProbeInfo;
use crate::model::{Aspect, Id, Project};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

pub const MIN_SHOT: f64 = 1.0;
pub const MAX_SHOT: f64 = 6.0;
/// Each shot is generated this much longer than it plays, so the model has room
/// to settle (a tip from the realism workflow); the cut uses the start.
pub const LEEWAY: f64 = 1.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlannedShot {
    /// Seconds this shot plays on the timeline (1–6).
    pub seconds: f64,
    /// Shot type, e.g. "Close up", "Side profile", "Over the shoulder".
    pub size: String,
    /// The first frame, as a real photograph.
    pub description: String,
    /// One camera move and one action.
    pub motion: String,
}

/// Splits `total` seconds into shots of about `target` seconds (1–6), every shot
/// between 1 and 6 s, lengths equal and adding up to `total` exactly.
pub fn split_lengths(total: f64, target: u32) -> Vec<f64> {
    let total = total.max(0.1);
    let target = (target.clamp(1, 6)) as f64;
    let mut n = ((total / target).round() as usize).max(1);
    n = n.max((total / MAX_SHOT).ceil() as usize);
    if total >= MIN_SHOT {
        n = n.min((total / MIN_SHOT).floor() as usize).max(1);
    }
    let each = (total / n as f64 * 100.0).floor() / 100.0;
    let mut v = vec![each; n];
    let last = total - each * (n - 1) as f64;
    v[n - 1] = (last * 1000.0).round() / 1000.0;
    v
}

/// Keeps every length in 1–6 s and makes the last shot take up the rest of the clip
/// (after the user edits the lengths). Returns false if the shots can't fit.
pub fn fit_to(shots: &mut [PlannedShot], total: f64) -> bool {
    let Some((last, rest)) = shots.split_last_mut() else { return false };
    for s in rest.iter_mut() {
        s.seconds = s.seconds.clamp(MIN_SHOT, MAX_SHOT);
    }
    let used: f64 = rest.iter().map(|s| s.seconds).sum();
    last.seconds = ((total - used) * 1000.0).round() / 1000.0;
    last.seconds >= MIN_SHOT.min(total) - 1e-6 && last.seconds <= MAX_SHOT + 1e-6
}

const SYSTEM: &str = "You are a film director breaking ONE moment of a music video into a run of consecutive shots for realistic AI video. \
You get the original shot's description and motion, the video's style, the cast names, and the exact length of every new shot. \
Return exactly one entry per length, in order. The shots play back to back as one continuous moment of the same scene.\n\
Rules for realism:\n\
- size: the shot type, first: Extreme close up, Close up, Medium close up, Medium shot, Cowboy shot, Full shot, Wide shot, Side profile, Front view, Over the shoulder, Framed from behind, Insert. Vary it; never the same type twice in a row.\n\
- description: the FIRST frame as a real photograph, in short plain literal sentences: who, what they are doing at that instant, where, the light source, lens (for example 85mm for faces, 35mm for rooms). Keep the wardrobe, setting, time of day, light and colour palette exactly as in the original shot. \
Add small imperfect real-world details (natural skin texture, loose strands of hair, creases, dust). Name a cast member exactly as given whenever they are in the shot, and never name them when they are not. \
Phones, monitors and signs are blank or a soft glow: no readable text, letters, UI or logos.\n\
- motion: ONE simple camera move and ONE action, sized to the length. 1-2 s: an insert or reaction, almost still (a locked-off frame or a tiny push-in; a glance, a hand, a breath). \
3-4 s: one clear action with a slow move. 5-6 s: one continuous move (a slow push-in, a short arc, a gentle track) with a small arc of action. \
Never stack moves, no whip pans or spins on faces, motion must be physically plausible. End every motion with: One continuous shot, no cuts.\n\
- Continuity: each shot ends in a state the next shot can cut from (match the action across the cut). Use the longest shot as the hero shot of the moment.";

pub fn messages(src_description: &str, src_motion: &str, style: &str, cast: &[String], lengths: &[f64]) -> Value {
    let list: Vec<String> = lengths.iter().enumerate().map(|(i, l)| format!("shot {}: {:.1} s", i + 1, l)).collect();
    let user = format!(
        "Original shot: {}\nOriginal motion: {}\nStyle of the video: {}\nCast (name them exactly): {}\nTotal length: {:.1} s\nNew shots ({}): {}",
        if src_description.trim().is_empty() { "(none: invent a fitting moment from the style)" } else { src_description.trim() },
        if src_motion.trim().is_empty() { "(none)" } else { src_motion.trim() },
        if style.trim().is_empty() { "(not given)" } else { style.trim() },
        if cast.is_empty() { "(none)".to_string() } else { cast.join(", ") },
        lengths.iter().sum::<f64>(),
        lengths.len(),
        list.join(", ")
    );
    json!([{ "role": "system", "content": SYSTEM }, { "role": "user", "content": user }])
}

pub fn schema() -> Value {
    json!({
        "type": "object",
        "properties": { "shots": { "type": "array", "items": {
            "type": "object",
            "properties": { "size": { "type": "string" }, "description": { "type": "string" }, "motion": { "type": "string" } },
            "required": ["size", "description", "motion"], "additionalProperties": false
        } } },
        "required": ["shots"], "additionalProperties": false
    })
}

/// Reads the model's shot list, one entry per length (extra entries are dropped).
pub fn parse(v: &Value, lengths: &[f64]) -> Result<Vec<PlannedShot>> {
    let arr = v["shots"].as_array().ok_or_else(|| anyhow!("the shot list came back empty"))?;
    if arr.len() < lengths.len() {
        bail!("asked for {} shots but got {}", lengths.len(), arr.len());
    }
    let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").trim().to_string();
    let shots: Vec<PlannedShot> = arr.iter().zip(lengths).map(|(x, &l)| PlannedShot { seconds: l, size: s(x, "size"), description: s(x, "description"), motion: s(x, "motion") }).collect();
    if shots.iter().any(|p| p.description.is_empty()) {
        bail!("a shot came back without a description");
    }
    Ok(shots)
}

/// Asks the language model for the shot list. Returns the shots and the cost.
pub fn plan(client: &Client, model: &str, src: &Source, description: &str, motion: &str, lengths: &[f64]) -> Result<(Vec<PlannedShot>, f64)> {
    let sb = src.storyboard.as_ref();
    let style = sb.map(|s| s.style.as_str()).unwrap_or("");
    let cast: Vec<String> = sb.map(|s| s.cast.iter().map(|c| c.name.clone()).collect()).unwrap_or_default();
    let (v, usage) = client.chat_json(model, messages(description, motion, style, &cast, lengths), "shot_breakdown", schema())?;
    Ok((parse(&v, lengths)?, usage.cost))
}

fn secs(t: f64) -> String {
    let r = (t * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 { format!("{}", r.round() as i64) } else { format!("{r:.1}") }
}

/// The scene prompt for one shot (shot type + first frame).
pub fn scene_text(s: &PlannedShot) -> String {
    if s.size.is_empty() { s.description.clone() } else { format!("{}. {}", s.size, s.description) }
}

/// The whole run as one timecoded multi-shot prompt, in the realism workflow's order:
/// opening line, reference map, beats with no gaps, locks, sound.
pub fn timecoded_prompt(shots: &[PlannedShot], cast: &[String]) -> String {
    let total: f64 = shots.iter().map(|s| s.seconds).sum();
    let mut p = format!("Generate a realistic video of this scene, {} s, cutting at the timestamps below. Keep the same people, wardrobe, setting and light in every shot.\n\n", secs(total));
    if !cast.is_empty() {
        let refs: Vec<String> = cast.iter().enumerate().map(|(i, n)| format!("Use @image{} as the reference for {n}.", i + 1)).collect();
        p += &refs.join(" ");
        p += "\n\n";
    }
    let mut t = 0.0;
    for (i, s) in shots.iter().enumerate() {
        let lead = if i == 0 { "" } else { "Cut to: " };
        p += &format!("{}-{}s: {lead}{} Camera: {}\n", secs(t), secs(t + s.seconds), scene_text(s), s.motion);
        t += s.seconds;
    }
    p += "\nKeep every phone and monitor screen blank. No text, no logos.\nNo Music.";
    p
}

// ── one continuous multi-shot clip ───────────────────────────────────────────

/// Image-to-video models that can make the whole run in one clip (`total` seconds).
pub fn multishot_models(models: &[VideoModel], total: f64) -> Vec<VideoModel> {
    models.iter().filter(|m| m.first_frame && m.generates() && m.durations.iter().any(|&d| d as f64 >= total - 0.01)).cloned().collect()
}

fn multishot_request(frame: &Path, prompt: &str, m: &VideoModel, total: f64, aspect: Aspect, res: &str) -> Result<GenRequest> {
    let (cw, ch) = aspect.size_for(1080);
    Ok(GenRequest {
        model: m.id.clone(),
        prompt: prompt.trim().to_string(),
        duration: m.pick_duration(total),
        resolution: m.resolution_for(res),
        aspect_ratio: m.pick_aspect(cw as f64, ch as f64),
        generate_audio: false,
        first_frame: Some((std::fs::read(frame)?, crate::ai::storyboard::mime_for(frame))),
        last_frame: None,
    })
}

/// `res` is the resolution preference ("" = default, "480p" = cheapest).
pub fn estimate_multishot(m: &VideoModel, total: f64, aspect: Aspect, res: &str) -> Option<f64> {
    let (cw, ch) = aspect.size_for(1080);
    video_gen::estimate_cost(m, m.pick_duration(total), &m.resolution_for(res), &m.pick_aspect(cw as f64, ch as f64), false, true).map(|(c, _)| c)
}

/// Generates the whole run as ONE clip from the multi-shot prompt, starting on the
/// first shot's still. `Ok(None)` if cancelled.
#[allow(clippy::too_many_arguments)]
pub fn generate_multishot(client: &Client, frame: &Path, prompt: &str, m: &VideoModel, total: f64, aspect: Aspect, res: &str, dir: &Path, cancel: &AtomicBool, report: &mut dyn FnMut(f32, &str)) -> Result<Option<Generated>> {
    if !m.first_frame {
        bail!("{} can't start from an image; pick an image-to-video model", m.id);
    }
    let req = multishot_request(frame, prompt, m, total, aspect, res)?;
    let out = video_gen::generate(client, &req, dir, "multishot-video", cancel, report)?;
    if let Some(g) = &out {
        crate::economics::link(&g.path, frame);
    }
    Ok(out)
}

/// A storyboard holding the planned shots, keeping the original's style, cast and lead.
/// Each shot asks for `seconds + LEEWAY` of video.
pub fn storyboard(project: &Project, src: &Source, shots: &[PlannedShot], no_lead: bool, dir: &Path) -> Storyboard {
    let mut sb = crate::ai::reshoot::one_shot(project, src, "x", "", 1.0, no_lead, dir);
    sb.shots = shots.iter().map(|s| Shot { description: scene_text(s), motion: s.motion.clone(), caption: String::new(), seconds: s.seconds + LEEWAY, frame: None, approved: false, video: None, no_lead }).collect();
    sb
}

/// Replaces `clip` with the generated shots, back to back on the same track from the
/// clip's start: each plays its planned length (or less if the footage is shorter),
/// and the last one ends exactly where the clip ended when the footage allows.
pub fn apply(project: &mut Project, clip: Id, parts: &[(PathBuf, ProbeInfo, f64)]) -> Result<Vec<Id>> {
    if parts.is_empty() {
        bail!("no shots to place");
    }
    let (ti, _) = project.locate(clip).ok_or_else(|| anyhow!("the clip was removed"))?;
    let old = project.remove_clip(clip).ok_or_else(|| anyhow!("the clip was removed"))?;
    let end = old.start + old.duration;
    let mut t = old.start;
    let mut ids = Vec::new();
    for (k, (path, info, len)) in parts.iter().enumerate() {
        let footage = info.duration.max(0.1);
        let media = project.add_media(info.clone().into_media_item(path.clone()));
        let mut c = project.new_media_clip(media, t).ok_or_else(|| anyhow!("could not use shot {}", k + 1))?;
        let want = if k + 1 == parts.len() { end - t } else { *len };
        c.start = t;
        c.source_in = 0.0;
        c.duration = want.min(footage).min(end - t).max(0.05);
        c.transform = old.transform.clone();
        c.filter = old.filter;
        c.adjust = old.adjust;
        c.opacity = old.opacity;
        c.volume = old.volume;
        if k == 0 {
            c.transition_in = old.transition_in.clone();
        }
        t = c.start + c.duration;
        ids.push(c.id);
        project.tracks[ti].clips.push(c);
        if t >= end - 1e-6 {
            break;
        }
    }
    project.sort_track(ti);
    if let Some(&first) = ids.first() {
        project.record_version(&old, first, "shot breakdown");
    }
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{MediaItem, MediaKind};

    #[test]
    fn splits_into_one_to_six_second_shots() {
        for total in [0.6, 1.0, 3.7, 7.4, 12.0, 25.3] {
            for target in 1..=6 {
                let v = split_lengths(total, target);
                let sum: f64 = v.iter().sum();
                assert!((sum - total.max(0.1)).abs() < 1e-6, "{total} s at {target}: sums to {sum}");
                for l in &v {
                    assert!(*l <= MAX_SHOT + 1e-6, "{total}/{target}: {l} too long");
                    if total >= 1.0 {
                        assert!(*l >= MIN_SHOT - 1e-6, "{total}/{target}: {l} too short");
                    }
                }
            }
        }
        assert_eq!(split_lengths(12.0, 3).len(), 4);
        assert_eq!(split_lengths(12.0, 6).len(), 2);
        assert_eq!(split_lengths(12.0, 1).len(), 12);
        assert_eq!(split_lengths(25.0, 6).len(), 5, "rounds to the nearest count but never over 6 s");
    }

    #[test]
    fn fitting_makes_the_last_shot_take_the_rest() {
        let mut v: Vec<PlannedShot> = [2.0, 9.0, 2.0].iter().map(|&s| PlannedShot { seconds: s, ..Default::default() }).collect();
        assert!(fit_to(&mut v, 10.0));
        assert_eq!((v[0].seconds, v[1].seconds, v[2].seconds), (2.0, 6.0, 2.0), "clamped to 6 s");
        assert!(!fit_to(&mut v, 20.0), "the last shot would be over 6 s");
    }

    #[test]
    fn parses_and_writes_the_timecoded_prompt() {
        let v = json!({ "shots": [
            { "size": "Close up", "description": "The wall clock ticks", "motion": "Locked off, tiny push-in. One continuous shot, no cuts." },
            { "size": "Side profile", "description": "Aishyla at the piano", "motion": "Slow push-in as she sings. One continuous shot, no cuts." },
            { "size": "extra", "description": "dropped", "motion": "" }
        ]});
        let shots = parse(&v, &[2.0, 4.5]).unwrap();
        assert_eq!(shots.len(), 2);
        assert_eq!(shots[1].seconds, 4.5);
        let p = timecoded_prompt(&shots, &["Aishyla".into()]);
        assert!(p.contains("0-2s: Close up. The wall clock ticks Camera: Locked off"), "{p}");
        assert!(p.contains("2-6.5s: Cut to: Side profile. Aishyla at the piano"), "{p}");
        assert!(p.contains("Use @image1 as the reference for Aishyla."));
        assert!(p.contains("6.5 s") && p.ends_with("No Music."));
        assert!(parse(&v, &[1.0, 1.0, 1.0, 1.0]).is_err(), "too few shots");
    }

    #[test]
    fn the_prompt_carries_the_lengths_and_cast() {
        let m = messages("Aishyla sings by the fire", "slow push-in", "warm candlelight", &["Aishyla".into()], &[2.0, 3.0]);
        let u = m[1]["content"].as_str().unwrap();
        assert!(u.contains("shot 1: 2.0 s, shot 2: 3.0 s") && u.contains("Cast (name them exactly): Aishyla") && u.contains("Total length: 5.0 s"));
    }

    #[test]
    fn multishot_needs_a_long_enough_image_to_video_model() {
        let models = video_gen::parse_models(&json!({ "data": [
            { "id": "bytedance/seedance-2.0-fast", "supported_durations": [4, 5, 6, 8, 10, 12, 15], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "supported_frame_images": ["first_frame"],
              "pricing_skus": { "duration_seconds_without_audio_720p": "0.12" } },
            { "id": "x-ai/grok-imagine-video-1.5-lite", "supported_durations": [4, 5], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "supported_frame_images": ["first_frame"],
              "pricing_skus": { "cents_per_video_output_second_720p": "4" } },
            { "id": "acme/text-only", "supported_durations": [30], "supported_resolutions": ["720p"],
              "supported_aspect_ratios": ["16:9"], "pricing_skus": { "duration_seconds_720p": "0.01" } }
        ]}));
        let ids: Vec<String> = multishot_models(&models, 11.2).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, vec!["bytedance/seedance-2.0-fast".to_string()], "long enough and starts from an image");
        assert_eq!(multishot_models(&models, 5.0).len(), 2);
        let seedance = models.iter().find(|m| m.id == "bytedance/seedance-2.0-fast").unwrap();
        assert_eq!(seedance.pick_duration(11.2), 12);
        let est = estimate_multishot(seedance, 11.2, Aspect::Landscape, "").unwrap();
        assert!((est - 1.44).abs() < 0.01, "12 s × 12¢, got {est}");
    }

    #[test]
    fn storyboard_asks_for_leeway() {
        let shots = vec![PlannedShot { seconds: 2.0, size: "Close up".into(), description: "a clock".into(), motion: "still".into() }];
        let sb = storyboard(&Project::default(), &Source::default(), &shots, true, Path::new("."));
        assert_eq!(sb.shots.len(), 1);
        assert_eq!(sb.shots[0].seconds, 3.0);
        assert_eq!(sb.shots[0].description, "Close up. a clock");
        assert!(sb.shots[0].no_lead);
    }

    #[test]
    fn places_the_shots_back_to_back_over_the_clip() {
        let mut p = Project::default();
        let v = p.add_media(MediaItem { id: 0, path: "old.mp4".into(), name: "old.mp4".into(), kind: MediaKind::Video, duration: 20.0, width: 1280, height: 720, fps: 24.0, has_audio: false });
        let mut ids = Vec::new();
        for d in [3.0, 7.4, 3.0] {
            let mut c = p.new_media_clip(v, 0.0).unwrap();
            c.duration = d;
            c.volume = 0.0;
            ids.push(c.id);
            p.append_to_main(c);
        }
        let info = |d: f64| ProbeInfo { kind: MediaKind::Video, duration: d, width: 1280, height: 720, fps: 24.0, has_audio: false };
        let parts = vec![(PathBuf::from("a.mp4"), info(3.0), 2.5), (PathBuf::from("b.mp4"), info(5.0), 2.5), (PathBuf::from("c.mp4"), info(4.0), 2.4)];
        let new = apply(&mut p, ids[1], &parts).unwrap();
        assert_eq!(new.len(), 3);
        let main = p.main_track();
        let clips = &p.tracks[main].clips;
        assert_eq!(clips.len(), 5, "one clip became three, the neighbours stay");
        assert!((clips[1].start - 3.0).abs() < 1e-9 && (clips[1].duration - 2.5).abs() < 1e-9);
        assert!((clips[2].start - 5.5).abs() < 1e-9);
        assert!((clips[3].start + clips[3].duration - 10.4).abs() < 1e-9, "the last shot ends where the clip ended");
        assert!((clips[4].start - 10.4).abs() < 1e-9, "the next clip didn't move");
        assert!(clips[1..4].iter().all(|c| c.volume == 0.0));
    }
}
