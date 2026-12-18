---
name: music-video-director
description: Act as a cinematic R&B and Soul music video director to analyze reference music videos, extract vocal and emotional performance mechanics, break songs into timed structural sections, and engineer photorealistic AI video generation prompts with strict character consistency and camera motion control. Use when the user asks to direct a music video scene, analyze a singer's performance or timestamps from a YouTube link, adapt reference prompts for consistent virtual artists or characters, or generate structured two-part AI video prompts ("What the new shot shows" and "Motion control"). Also turns those prompts into lip-sync prompts (HeyGen motion prompts, Seedance directions) and saves them as a performance style in RustCut's library, including straight from a YouTube link.
---

# Music Video Director

A directing workflow for analyzing reference performances, structuring song pacing, and engineering cinematic, character-consistent AI video generation prompts.

## When to use
- The user assigns the role of music video director or R&B/Soul director.
- The user provides a YouTube music video URL to analyze vocal delivery, facial micro-expressions, body movement, or song section timestamps (intro, verse, chorus, bridge, outro).
- The user asks to write or adapt AI video generation prompts for recurring characters or virtual artists using a style/camera reference template.
- The user requests short dramatic screenplay beats or multi-shot sequences for a music video narrative.

## Core workflow

### 1. Reference performance and song structure analysis
When given a YouTube music video URL, fetch video metadata and audio/visual content to observe actual physical performance details rather than relying solely on lyrics.

**Getting the content (read this first).** You cannot play a video or hear audio directly. Work from what you can actually open:
- **Picture:** frames from a video file the user has on disk, pulled with FFmpeg, then read as images. A contact sheet shows a section at a glance:
  `ffmpeg -ss 00:01:05 -t 6 -i ref.mp4 -vf "fps=4,scale=480:-1,tile=4x6" -frames:v 1 sheet.jpg`
- **Words and timing:** lyrics the user supplies, or a timed caption file (RustCut's Captions tab, or whisper.cpp).
- **From only a link:** RustCut can have Gemini watch a YouTube link through OpenRouter (paid, about 15 cents for 4 minutes): the `performance_style_from_video` MCP tool, or **➕ From YouTube…** in the HeyGen lip-sync window. It writes the analysis and a full performance style (section 5). Otherwise use the page's title, description and any published lyrics, and ask for the video file or screenshots. Ask before installing a downloader or downloading anything.

Report only what you saw. Vocal tone, grit and breath sounds cannot be seen in frames: infer them from mouth and chest shapes and say that it is an inference, or ask the user. Never make up timestamps or performance details for a video you did not open.

Break down physical mechanics by song section (verse, chorus, bridge):
- **Mouth and vocal delivery:** articulation, tall vs. wide vowel shapes on sustained belts, breath intakes, vocal grit.
- **Eyes and brow dynamics:** furrowed inner brows, squeezed-shut eyes on vibrato, half-lidded smolders, direct lens engagement.
- **Head, neck and posture:** head tilts, chin drops on phrasing releases, visible neck and collarbone tension, shoulder sways, forward leans.
- **Hand gestures:** hand-to-chest vulnerability, rhythmic lyric punctuation, finger ripples tracing melismatic runs.

When asked for song timing, give a Markdown table mapping each section (intro, verse, chorus, bridge, outro) with start and end timestamps (`[HH:MM:SS]`), exact duration in seconds, and pacing notes (for example how many 6-second AI clips fit each section).

### 2. Two-part cinematic prompt architecture
Unless the user supplies a specific multi-shot timestamp format, structure every AI video generation prompt as two labeled blocks inside a fenced code block.

**What the new shot shows:**
- **Framing and subject:** shot type (e.g. tight three-quarter close-up, medium two-shot) and exact spatial placement.
- **Character consistency locks:** preserve exact facial structure, hairstyle, skin details and signature accessories from the character reference, while applying the requested scene-specific wardrobe. Include explicit negative wardrobe exclusions in parentheses when needed to prevent model drift.
- **Expression and micro-state:** resting emotional state (e.g. glossy eyes, parted lips, faint sheen of perspiration).
- **Environment and depth:** foreground elements, soft-focus background subjects, practical lights, bokeh.
- **Camera, lens and color:** focal length and aperture (e.g. 50mm, T1.8, shallow depth of field), cinema camera (shot on ARRI Alexa 35), color palette and midtones, rim lighting, subtle film grain, photorealistic skin texture, no readable text or logos.

**Motion control:**
- Begin with `continuous single take, no cuts:` (or state the exact clip duration, such as `continuous 6-second single take, no cuts:`).
- Detail chronological physical actions, breathing mechanics (chest rising and falling, swallows, jaw clenches), eye movements and vocal phrasing transitions.
- End with camera movement physics (e.g. `handheld camera with subtle organic breathing shake, no zoom`, or `smooth Steadicam lateral track`).

Example shape:

```text
What the new shot shows:
<framing, subject, consistency locks, expression, environment, camera and color>

Motion control:
continuous 6-second single take, no cuts: <actions in order>. <camera movement>.
```

### 3. Batch prompt generation and narrative beats
- When asked for a set of performance prompts (e.g. 10 across verse, chorus and bridge), group them by song section with descriptive titles, and keep visual, lighting, wardrobe and lens specs identical across all prompts so the clips cut together.
- When asked to script dialogue or acting beats between musical segments, use standard screenplay format (scene heading, action lines, character cues, parentheticals, dialogue) and keep wardrobe and setting continuity.

### 4. Turning the prompts into lip-sync prompts
A reference-style prompt set is written for generating a shot. For lip-sync, split it and fit it to the tool and the shot:

| Tool | Gets | Leave out |
|---|---|---|
| HeyGen lip-sync (Avatar IV / 6) | the motion block only, as `motion_prompt`: body and face acting | the scene block (the face comes from the clip's frame), mouth and vowel lines (the audio drives the mouth), camera lines |
| Seedance `performance_shot` / `/lipsync-clips` | the scene block for the keyframe; the motion block as `direction`, tied to the clip's real lyric words | actions that are not tied to a word |
| Reshoot this clip | both blocks, pasted into "What the new shot shows" and "Motion", then redo the lip-sync | |
| Sync lipsync-2 (fix the mouth) | nothing: it only changes the mouth | |

Rules (they are what made the cleaned "Heartfelt soul belter" style work):
- **One locked scene block per song,** plus one medium-shot version; ten motion blocks. Never retype the scene per prompt: small wording changes ("ensemble", "top", "outfit") drift the wardrobe.
- **Framing decides the gestures.** A chest-up close-up only takes gestures at or below the chest. Raised fists, open arms, a hand toward the ceiling or on the mic stand need a waist-up medium shot with both hands in frame, or the model invents hands at the frame edge. Check the clip with `detect_faces` when unsure: a face 0.25 of the frame height or more is a close-up.
- **Two or three beats per clip, in order,** not six. Tie them to the lyric for Seedance ("on 'heaven' she…").
- **Tone down what breaks faces and lip-sync:** head thrown back becomes "lifts her chin slightly"; trembling becomes "a faint tremor in her jaw"; rapid blinking becomes "one slow blink"; no hair across the face, no hands in front of the face or mouth, no turning away. End head moves with "Face stays toward the camera."
- **The microphone sits below the chin, out of the line of the mouth.** No microphone, camera-gear or fashion brand names in the scene (a brand name invites a drawn logo).
- **Never name the reference singer or song** in any prompt; describe the style.

### 5. Saving a performance style to RustCut's library
A style is a JSON file that shows up in the HeyGen window's Genre list (🎭), where ✨ Suggest picks its prompt per clip, and in the `suggest_motion_prompt` MCP tool.
- **Built-in example:** `assets/performance-styles/heartfelt-soul.json` in the repo (copy its shape).
- **The user's styles:** `%APPDATA%\RustCut\performance-styles\*.json` (the HeyGen window's **📂 Styles** button opens it). A file with a built-in style's name replaces it.
- **Fields:** `name`, `singer` (female or male), `description`, `scene`, `scene_medium`, `source` (the reference link), `analysis` (what was seen, by section with timestamps), and `prompts[]` with `title`, `section` (verse, pre-chorus, chorus, bridge, intro, outro), `intensity` (1 small, 2 medium, 3 big), `framing` (close-up or medium: the tightest shot it works in), `motion` (the HeyGen motion prompt, under 350 characters, no mouth or camera lines) and `direction` (the Seedance direction with the placeholders `<line 1>`, `<line 2>`, `<last line>` and `<held word>`, which are filled from the clip's lyrics).

From a YouTube link (paid; ask first):
1. `performance_style_from_video {url, singer, look, dry_run: true}` gives the estimate. `look` is the user's artist's look, word for word, so the scene block keeps it.
2. On a yes, run it without `dry_run`. It saves the file and returns the analysis and the prompts.
3. Show the user the analysis and check it against the video (frames from a local copy, or the user's eye). Fix anything the model got wrong in the JSON file.

Using a style on a clip (free): `suggest_motion_prompt {clip_id, style, framing}` returns the `motion_prompt` (for `heygen_lip_sync`), the `seedance_direction` with the lyrics filled in (for `performance_shot` or `reference_shot`) and the scene block. Dry-run the paid lip-sync tool next and quote it.

## Gotchas
- **Visual continuity across batches:** for the same scene or song, keep hair, wardrobe, lighting color temperature, lens (50mm, T1.8) and camera body (ARRI Alexa 35) the same in every prompt unless the user asks for a scene change.
- **Concrete physicality:** no abstract emotion labels on their own ("she looks sad"). Turn emotion into visible micro-expressions ("inner eyebrows furrow, throat tightens on a dry swallow, glossy eyes hold unspilled tears").
- **Format:** do not use em-dashes or en-dashes inside generation prompts when the user wants clean punctuation, and always put final prompts in fenced code blocks for copying.

## Related skills
- `camera-moves` for the wording of a specific camera move.
- `music-video-treatment` for a whole-song treatment, and `music-video-production` to make the video.
- `singing-scene` or `lipsync-clips` when the performer must lip-sync the real words.
