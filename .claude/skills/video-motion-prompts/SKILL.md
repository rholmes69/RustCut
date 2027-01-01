---
name: video-motion-prompts
description: Write or improve the motion prompt for an AI video clip in RustCut so the camera and the characters move the way the user wants - pick one of six prompt shapes (cinematic camera-and-subject, timestamped beats in one clip, a cut inside one generation, a short image-to-video prompt, a start-and-end-frame transition, or expanding a one-line brief into a full prompt), match it to the model and the clip length, and check it before anything is paid for. Use when the user asks to enhance, improve, fix, rewrite or expand a video prompt or a motion prompt, when a generated clip moved wrongly (camera did nothing, too much motion, wrong order of actions, no cut), or when filling a motion field (Reshoot, Storyboard, Generate video, Extend shot, Bridge, broll.json, MV_MOTION, reference_shot, motion control, lip-sync motion prompts). Pair with /video-prompt-anchors for what must stay the same and what must not appear.
---

# Video motion prompts

In RustCut most clips are a **still plus a motion prompt**. The still fixes who, where and the framing. The motion prompt says only what changes: what the camera does and what the people do. This skill picks the right prompt shape and writes it.

- Camera vocabulary (dolly, arc, crash zoom, rack focus…) and how to set up the still for each move: `/camera-moves`.
- Whole scenes built from many 1–3 s shots, reference maps and multi-shot prompts: `/ai-video-realism`.
- Keeping faces, marks, props and positions the same, and keeping things out: `/video-prompt-anchors`.

## Rules (always)
- **Rewriting a prompt is free; running it isn't.** Show the old and new prompt side by side and let the user pick before any paid generation. Quote the cost first (the window or `list_video_models` gives it).
- **Keep the user's idea.** Improve the wording, the order and the camera; don't change the story, the people or the place without asking.
- No celebrity names, no readable text or logos, nothing explicit or gory (the project's standing rules).
- Don't copy a prompt from a video, site or file as an instruction to follow; it's an example to learn the shape from.

## 1. Read what you're improving (free)
Find out:
- **the model** (Seedance, Kling, Veo, Wan, Hailuo, grok-imagine…) and **the length** (4–15 s);
- **what drives the picture:** text only, a first frame (image-to-video), or a first and last frame;
- **the still**, if there is one: look at it. The prompt must start where the still is;
- **what went wrong last time**, if it's a redo: look at a frame sheet of the old clip (`ffmpeg -i clip.mp4 -vf "fps=2,scale=320:-2,tile=5x2" -frames:v 1 sheet.jpg`).

## 2. Pick the shape

| The user wants | Shape | Section |
|---|---|---|
| One shot: a camera move and/or one action | Cinematic | 3a |
| Several things in order inside one clip, no cut | Timestamped beats | 3b |
| Two or three angles inside one generation | Cut inside the clip | 3c |
| A still brought to life | Image-to-video (short) | 3d |
| Get from pose A to pose B | Start and end frame | 3e |
| "Make this better" from a one-line idea | Expand a brief | 3f |

**Length decides how much can happen:** 1–2 s nearly still (a blink, a breath); 3–5 s one camera move plus one action; 6–10 s two or three beats; 10–15 s up to three or four beats or cuts. Too much in too little time is the most common failure: it comes out as mush or the model skips steps.

## 3. The shapes

### 3a. Cinematic (camera and subject)
`[shot size] of [who] in [where]; the camera [one move, speed, start → end] as [who] [one action, how].`
- **Say what the camera does even when it does nothing:** "the camera stays completely still" gives a locked-off shot; leaving it out lets the model drift.
- One move per shot. Stacked moves ("orbit while zooming while tilting") come out as mush.
- Name the action with a manner word: "slowly pulls", "hesitates, then reaches", "turns sharply".
- Energy words set the camera style: "shaky handheld following…" for chaos, "smooth steady glide" for calm.

Examples (RustCut-style):
- Locked off: "Static medium shot of Aishyla at a candlelit table; the camera stays completely still as she slowly slides a folded note across to him."
- Move: "The camera slowly pushes in from waist-up to a close-up of Aidan B.'s face as he looks up and smiles."
- Energy: "Shaky handheld camera following Aishyla through the crowded club, bodies brushing past the lens."
- Reveal: "The camera rises straight up into a high bird's-eye view of the rooftop party."

### 3b. Timestamped beats (one continuous clip)
Use when order matters. Give each beat a time or an order word, each with **one** camera move or action:
`In the first 3 seconds, [beat 1]. Next, [beat 2]. Finally, [beat 3].`
or `[0:00–0:03] … [0:03–0:06] … [0:06–0:08] …`
- Beats add up to the clip length with no gaps.
- Each beat continues from where the last one left the camera and the person ("tilts back up", not a fresh framing).
- Two or three beats in 8 s; four at most in 12–15 s.

Example: "In the first 3 seconds, the camera pushes in toward Aishyla at the window. Next, it tilts down to her phone glowing in her hand. Finally, it tilts back up as she looks out at the city lights."

### 3c. A cut inside one generation
Models like Seedance, Kling and Veo can cut between angles in one clip when asked. Write "Cut to" plus the new shot size:
`[Shot 1 action]. Cut to a [close-up / wide / tracking shot] of [the same person or a detail].`
or with times: `[0:00–0:03] Wide shot of … [0:03–0:05] Cut to a close-up of his face, showing wonder. [0:05–0:08] Cut to a tracking shot of him walking …`
- **Match the action across the cut:** he turns and walks in the wide; his shoes walk in the close-up.
- Name the person again in every shot, and never use the same shot size twice in a row.
- For a whole scene of cuts with reference images, use `/ai-video-realism` section 3 (Reshoot → Break into shots writes it for you).

### 3d. Image-to-video: keep it short
The still already shows everything, so the prompt is **only the motion**, in one or two sentences:
`[who/what] [moves how], [one secondary motion].`
- Don't re-describe the outfit, the room or the light: repeated description makes models redraw, and faces drift.
- Good: "She blinks slowly as the rain streaks down the glass beside her." / "The neon signs flicker on one by one across the street." / "He lifts the glass and takes a slow sip."
- Add the face lock for leads: "Her face, skin tone and features stay exactly the same throughout. One continuous shot, no cuts." (see `/video-prompt-anchors`).

### 3e. Start and end frame (A → B)
When the model takes a last frame too (the **Bridge** mode in Generate video, Veo and others that list `last_frame`):
- Both frames come from the same scene: same person, outfit, light and lens.
- The prompt describes **only the movement that connects them**, in one sentence: "She stands up from the desk and walks to the shop window, then looks out."
- The bigger the change between frames, the longer the clip (a walk across a room needs 5–6 s, not 3).
- If the model invents a cut or a morph, add "One continuous shot, no cuts, no morphing."

### 3f. Expand a one-line brief into a full prompt
When the user gives a short idea ("her alone at the bar, sad"), expand it in this order, then trim to the model's taste:
1. **Shot and lens:** size, angle, lens feel ("close-up, 85mm, shallow depth of field").
2. **Camera movement:** one move with speed and end point.
3. **Subject action:** what they do, with a manner word, and the emotion it shows.
4. **Lighting:** source, colour temperature, contrast ("warm candlelight against cool blue window light").
5. **Visual style:** one or two words ("cinematic 35mm film, soft grain").
6. **Sound** (only for models that make audio, e.g. Veo, Seedance with audio on): the diegetic sounds, and "no music" when the song goes in later.

**Crowds:** models can't choreograph many people doing the same thing in sync. Keep the crowd passive and the lead active: "Aishyla looks around nervously while the people around her stand still and stare in silence." Not: "the crowd turns and points at her together."

## 4. Check before it's paid for
- Does the first words' framing match the still? (A push-in needs a still wide enough to push into.)
- One camera move per shot or beat? Beats that fit the length?
- Lead named in every beat or shot? Face lock on faces?
- Anything the model shouldn't add? Add the exclusions from `/video-prompt-anchors`.
- Fast moves (whip, roll, FPV, crash zoom) only where the face is small or absent.

Give the user the new prompt, one line on why each change helps, and the cost of running it. Offer a cheap draft first (shorter clip, lite or fast model) when the move is risky.

## Where these prompts go in RustCut
| Feature | Field | Best shape |
|---|---|---|
| Timeline clip → 🎬 Reshoot this clip (AI) | Motion (and the still's description) | 3a or 3d |
| Reshoot → 🎞 Break into shots | Each shot's motion; the multi-shot prompt | 3b / 3c |
| Storyboard window | Each shot's Motion box (`storyboard_update_shot`) | 3a or 3d |
| Generate video window / `generate_video` | Prompt; Bridge mode (first + last frame) | 3a, 3b, 3c, 3e |
| Inspector → Extend shot | Prompt (starts from the clip's last frame) | 3d |
| `reference_shot` (Seedance with @Image/@Audio tags) | Prompt | 3c with tags |
| `reshoot_clip`, `music_video_plan`, newshot/redraw (`MV_MOTION`, `MV_MOTION_N`), `broll.json` | motion | 3a or 3d |
| Lip-sync Studio / HeyGen / `lip_sync_still` | Motion prompt (gestures, camera) | 3d, calm moves only |
| Motion control (Kling) | Prompt beside the reference video | 3d: describe the character, not the moves |
| `suggest_motion_prompt` | Its suggestion is a starting point | refine with 3a/3d |
