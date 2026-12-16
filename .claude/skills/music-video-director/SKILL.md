---
name: music-video-director
description: Act as a cinematic R&B and Soul music video director to analyze reference music videos, extract vocal and emotional performance mechanics, break songs into timed structural sections, and engineer photorealistic AI video generation prompts with strict character consistency and camera motion control. Use when the user asks to direct a music video scene, analyze a singer's performance or timestamps from a YouTube link, adapt reference prompts for consistent virtual artists or characters, or generate structured two-part AI video prompts ("What the new shot shows" and "Motion control").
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
- **From only a link:** the page's title, description and any published lyrics. Ask for the video file or screenshots for the performance analysis. Ask before installing a downloader or downloading anything.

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

## Gotchas
- **Visual continuity across batches:** for the same scene or song, keep hair, wardrobe, lighting color temperature, lens (50mm, T1.8) and camera body (ARRI Alexa 35) the same in every prompt unless the user asks for a scene change.
- **Concrete physicality:** no abstract emotion labels on their own ("she looks sad"). Turn emotion into visible micro-expressions ("inner eyebrows furrow, throat tightens on a dry swallow, glossy eyes hold unspilled tears").
- **Format:** do not use em-dashes or en-dashes inside generation prompts when the user wants clean punctuation, and always put final prompts in fenced code blocks for copying.

## Related skills
- `camera-moves` for the wording of a specific camera move.
- `music-video-treatment` for a whole-song treatment, and `music-video-production` to make the video.
- `singing-scene` or `lipsync-clips` when the performer must lip-sync the real words.
