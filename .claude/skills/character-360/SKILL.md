---
name: character-360
description: Make a 360 video character sheet in RustCut. Draw a three-panel face sheet and a three-panel headless outfit sheet (front, side, back), then turn each into a locked-off 360 turnaround video (face 10 s, outfit 12 s with real steps), and combine them into one side-by-side sheet video. These are the references that keep a character the same from every angle. Use when the user asks for a 360 character sheet, a turnaround video, a video character sheet or an outfit turnaround.
---

# 360 video character sheet

Based on Tao Prompts' "Consistent Characters" method: split the **face** from the **outfit**, make a three-panel sheet of each, then turn each sheet into a **360 turnaround video**. A video shows every angle, where a still can't. Outfits can be swapped without touching the face.

Proven on **Aishyla** (Mistletoe v2 look: sleek high ponytail, crimson velvet gown) for **1.60 USD**: 4 stills about 28¢, a 10 s face 360 for 60¢ and a 12 s outfit 360 for 72¢ (Wan 3.0, 720p, no audio). Folder: `Videos\RustCut AI\Aishyla 360 character sheet\`. Repeated on **Aidan B.** (burgundy velvet dinner jacket) for the same 1.60 USD, in `Videos\RustCut AI\Aidan B. 360 character sheet\`. His reference sheet wears denim, so the outfit prompts say "Not denim", and the face sheet is bare-shouldered with no clothing in frame.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Name> 360 character sheet"
K=.claude/skills/character-360/templates
```

## Rules (always)
- **Ask before spending.** Quote the stills (about 7¢ each), show them, then quote the videos (Wan 3.0 about 10¢/s at 720p) and wait for a yes.
- **Never print API keys.** Prefix paid runs with `env -u OPENROUTER_API_KEY`.
- Don't name celebrities. No readable text or logos.
- The face sheet is **collarbone up** with bare shoulders and only the top edge of a plain grey strapless bandeau. Don't add a top that could leak into later shots.

## 1. Gather (free)
- The character's reference photo or sheet. Copy it into `$D`.
- Their look for this sheet: hair, jewellery, makeup (from the project's `theme.txt` if there is one) and the outfit to show.

## 2. The two sheets (paid, about 14¢)
Copy `$K/face-sheet.txt` and `$K/outfit-sheet.txt` into `$D` and rewrite the character, hair, jewellery and outfit parts. Keep the structure:
- three equal columns: **FRONT, SIDE** (a full 90° profile, LEFT side to camera), **BACK**;
- identical scale and head height, room above the hair;
- a plain empty grey **barren outdoor** background under an overcast sky (not a studio: outdoor light gives real skin texture, the AI Video Realism tip), flat diffuse light, "shot on 35mm film";
- for the outfit, a **headless** figure: no head, no neck, empty background above the collarbones, "NOT cropped at the neck", with hands in the character's skin tone;
- spell out what is seen from each side (the back of a dress, how the hair falls).

```bash
cd /c/Users/sales/MyVideoEditor && for n in face outfit; do env -u OPENROUTER_API_KEY MV_DIR="$D" MV_STAGE=sheet MV_SHEET_NAME="<Name> $n" MV_SHEET_PROMPT=x MV_SHEET_REF="$D/<reference>.png" MV_SHEET_FULL_PROMPT="$(cat "$D/$n-sheet-prompt.txt")" CARGO_INCREMENTAL=0 cargo test --release --offline --lib pipeline_music_video -- --ignored --nocapture 2>&1 | grep -E "test result|panicked"; done
```
This writes `<name>-face-character-sheet.png` and `<name>-outfit-character-sheet.png`. Look at both. Gemini often crops the outfit at the chin instead of making it headless, and draws a three-quarter view instead of a profile. The start frame (step 3) fixes the first; the second is fine.

## 3. Single-view start frames (paid, about 14¢)
RustCut's image-to-video models start **from a first frame**. Starting on a three-panel image goes wrong, so draw one front view of each, 16:9, centred on the same grey outdoor background, using the sheet as the reference (`$K/face-start.txt`, `$K/outfit-start.txt`; set `MV_SHEET_REF` to the sheet). Face: collarbone up, head about 2/3 of the frame height. Outfit: full length, about 85% of the frame height, "NO head, NO neck, NO chin".

Show the user all four stills and get a yes for the videos.

## 4. The 360 videos (paid; Wan 3.0: face 10 s ≈ 60¢, outfit 12 s ≈ 72¢)
Through the MCP server:
1. `new_project {name: "<Name> 360 character sheet", aspect: "16:9"}`, `import_media` both start frames, `add_clip` the face at 0 (5 s) and the outfit at 5 (5 s), then `save_project` into `$D` (so the videos land in `$D/RustCut AI/`).
2. `generate_video {model: "alibaba/wan-3.0", duration: 10, resolution: "720p", aspect: "16:9", audio: false, place: "library", start_frame_time: 1, prompt: <face-360-video.txt filled in>}`.
3. The same with `duration: 12, start_frame_time: 6` and the outfit prompt.
4. Rename the outputs to `<name>-face-360.mp4` and `<name>-outfit-360.mp4` in `$D`.

What makes the turn work (keep it in the prompts):
- "The camera is locked off … does not move, orbit, pan or zoom": the **person** turns, never the camera.
- Face: one slow full circle in 10 s, turning to her right (left profile first), head level, no tilting or nodding.
- Outfit: **four quarter turns, two small steps each, with timestamps** (0-3, 3-6, 6-9, 9-12 s), "a planted foot never moves; never slide, glide or rotate", "not an object on a turntable".
- A "From the front / each side / behind" list of details, so the back is drawn and not invented.
- "One continuous shot, no cuts … stays exactly the same from every angle. Do not change, smooth or beautify her face. No music. No sound."

## 5. Check and combine (free)
```bash
cd "$D" && ffmpeg -hide_banner -loglevel error -y -i <name>-face-360.mp4 -vf "fps=1,scale=320:-2,tile=5x2:padding=3" -frames:v 1 face360.jpg
ffmpeg -hide_banner -loglevel error -y -i <name>-outfit-360.mp4 -vf "fps=1,scale=320:-2,tile=6x2:padding=3" -frames:v 1 outfit360.jpg
```
Check: a full circle with both profiles and the back, the same face throughout, the hair and back details right, the outfit headless the whole way round, feet not sliding, no cuts. If one drifts, re-run just that video (ask first).

The combined sheet (the face held 2 s at the end so both are 12 s):
```bash
ffmpeg -hide_banner -loglevel error -y -i <name>-face-360.mp4 -i <name>-outfit-360.mp4 -filter_complex "[0]crop=720:720:280:0,tpad=stop_mode=clone:stop_duration=2,setpts=PTS-STARTPTS[f];[1]crop=720:720:280:0[o];[f][o]hstack,pad=1480:740:10:10:color=0xd9d9d9,fps=30,format=yuv420p" -t 12 -c:v libx264 -crf 18 "<Name> - 360 character sheet (face + outfit).mp4"
```

## 6. Using it
- **Seedance on fal (`reference_shot`)** takes reference images, not videos: pass the face sheet and the outfit sheet (and, if needed, stills pulled from the 360s at the angle the shot needs: `ffmpeg -ss 5 -i <name>-face-360.mp4 -frames:v 1 back.png`).
- For a shot from behind or in profile, give the image model the 360 frame at that angle as the cast photo (`MV_CAST`, or `MV_LOOK` in the newshot stage).
- A new outfit = a new outfit sheet and outfit 360 only. Reuse the face 360.

Report: the files in `$D`, the contact sheets, the cost, and any angle that drifted.
