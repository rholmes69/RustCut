---
name: motion-control
description: Make a RustCut character (e.g. Aishyla or Aidan B.) do the moves in a reference video - a dance, a walk, a turn, a gesture - with Kling Motion Control on fal.ai. Picks the character picture and the reference span, writes a scene-only prompt, quotes the cost, drafts on Kling 2.6 Standard and finishes on Pro, then checks the result frame by frame and places it. Use when the user asks for dancing, choreography, "make her dance like this video", motion transfer, motion control or copying moves onto a character.
---

# Motion control: copy moves onto a character

Kling Motion Control takes **a picture of the character** and **a video of someone moving**, and makes a video of that character doing exactly those moves. The prompt only sets the scene; the moves come from the video.

In RustCut:
- **App:** AI menu → 🕺 Motion control (Kling)…, or right-click a clip → 🕺 Motion control (Kling)…. A video clip becomes the motion reference; a still becomes the character.
- **MCP:** the `motion_control` tool. Always call it with `dry_run: true` first.
- **Code:** `src/ai/motion_control.rs`.

## Rules (always)
- **Ask before spending.** Run the dry run, quote the cost, and wait for a yes. Prices are per second of the span:

  | Model | Price | Use for |
  |---|---|---|
  | `standard` (Kling 2.6) | 7¢/s | drafts |
  | `pro` (Kling 2.6 Pro) | 11.2¢/s | finals |
  | `v3` | 12.6¢/s | |
  | `v3-pro` | 16.8¢/s | best |

  A 10 s draft costs 70¢; the same 10 s on Pro costs 1.12 USD.
- **Never print the fal.ai key.** It comes from RustCut's settings (`fal_key`) or `FAL_KEY`.
- **Reference videos must be ones the user filmed or has the rights to.** Don't download dance clips from other artists' videos, TikTok or YouTube.
- **The character picture should be AI-drawn:** a 360 face or outfit sheet frame, or a storyboard still. Don't send real-person photos.
- No celebrity names in the prompt. Keep it classy.
- **Placing a result changes the project:** check RustCut is closed (`tasklist | grep -i rustcut.exe`), back up first (`<Title>.before-motion.rcproj`), and restore dropped keys after `save_project` (the node one-liner in `/transitions`).

## 1. Choose the two inputs (free)
**The character picture:**
- Whole body in view for full dances; upper body is fine for gestures.
- Nothing covering the body. The character should fill more than 5% of the picture.
- At least 340×340 px. Width ÷ height between 0.4 and 2.5.
- Dress the character in the scene's outfit. The picture sets the face, outfit and look.
- Good sources:
  - the 360 outfit sheet's start frame (the body without a head, so it needs pairing with the face) or a storyboard still of the lead in the right outfit;
  - a frame of a shot (`character_time`).
- To pull a full-length frame from a 360 video: `ffmpeg -ss 0.5 -i <name>-outfit-360.mp4 -frames:v 1 front.png`. That frame has no head, though, so prefer a storyboard still that shows the face.

**The motion video:**
- One person, the whole body (or upper body) in view, nothing in front of them, good light, realistic footage.
- At least 340 px each way.
- **Span:** at most 30 s when following the dancer, 10 s when following the picture. 3 s or more, or Kling may refuse it.
- Cut to the part with the moves you want (`start`/`end` in seconds of the file).

**Mode:**
- **Follow the dancer** (`orientation: "video"`): the body and facing come from the dancer. Best for full dances and turns.
- **Follow the picture** (`"image"`): keeps the picture's pose and framing. Best when the camera moves, or for small gestures.

## 2. Write the prompt (scene only)
Describe **where, the light and the outfit**, never the moves. Describing moves is the most common mistake. Good examples:
- "on a rain-wet rooftop at night, city lights behind her, warm rim light, emerald satin gown"
- "in a candlelit penthouse with floor-to-ceiling windows, slow haze"

Leave out "dancing", "spins", "jumps" and so on; the tool warns about these.

## 3. Dry run and quote
```
motion_control { character: "<picture>", motion: "<video>", start: 4.0, end: 14.0, orientation: "video", model: "standard", prompt: "<scene>", dry_run: true }
```
Report:
- the seconds, the model and the cost;
- any warnings: a span under 3 s, move words in the prompt, a picture that's too small or the wrong shape;
- that it will be a draft on Standard, with Pro for the keeper.

## 4. Generate (paid, after a yes)
- Use the same call without `dry_run`. Add `at: <timeline time>` to place it, or `replace_clip_id` to swap it into a cut (the old footage is kept as a version). Without either, it goes to the media library only.
- The file lands in `<project>/RustCut AI/motion control/`.
- The reference's own sound is dropped unless `keep_sound: true`. For a music video, keep it off, so only the song plays.

## 5. Check (free)
```bash
ffmpeg -hide_banner -loglevel error -y -i "<result>.mp4" -vf "fps=2,scale=320:-2,tile=6x2:padding=2" -frames:v 1 check.jpg
```
Look for:
- the moves matching the reference;
- the same face and outfit throughout;
- hands and feet that aren't melted;
- no extra limbs;
- no text.

**If the face drifts:** redo on Pro, or use a closer picture. **If the body breaks:** use a cleaner reference (less occlusion, better light) or a shorter span.

**Beat timing:** place the result so a strong move lands on a beat (`/transitions` lists the beat grid). The video's timing follows the reference, so pick the reference span to fit the bar.

## 6. Report
Report:
- the file and its length;
- where it was placed, and the backup;
- the cost;
- the frame check.

Offer a Pro re-run of a good draft, or a lip-sync pass (`/lip-sync`) if the character should also sing in the shot.
