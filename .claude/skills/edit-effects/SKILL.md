---
name: edit-effects
description: Apply editing effects to a RustCut music video after animation, such as slow motion, speed ramps, reverse, freeze frame, light flash, strobe, match cut and match motion, seamless and whip transitions, crash zoom, camera roll, double exposure, echo print (ghost trails), step-print and low-frame-rate stutter, mirror and kaleidoscope. Covers which RustCut tool or app menu does each, FFmpeg recipes for the effects RustCut doesn't have yet, beat timing, and where each effect suits a song. Use when the user asks for an effect or edit technique by name, or wants a moment to hit harder on the beat.
---

# Edit effects for music videos

Effects applied to shots that are already animated, on the RustCut timeline. Most are free and quick. **Use them sparingly:** one signature effect per section reads as style; on every cut it reads as noise. Time them to the beat: the beat grid is `project["music"][<song clip id>]` (see `/transitions` step 1), and one beat is 60 / BPM seconds.

## Rules (always)
- **RustCut must be closed** for MCP edits that save the project. Back up first: `cp "$P" "$D/<Title>.before-effects.rcproj"`.
- After `save_project`, restore any dropped top-level keys (the node one-liner in `/transitions` step 4.6).
- **Don't move clips with `update_clip` to fix timing;** a hair of overlap pushes a clip onto another track. Edit exact boundaries in the `.rcproj` with node (lesson from Underneath the Mistletoe), or follow `/transitions` step 4.2 to the letter.
- **Lip-synced takes:** no speed changes, reverse, stutter or shake, which break the mouth sync.
- Check with `render_frame` at the effect, and export a short preview of that part before the full export.

## What does each effect, and how

| Effect | What it does | How in RustCut | Suits |
|---|---|---|---|
| **Slow motion** | Plays slower so small moments feel big | `update_clip {clip_id, speed: 0.5, duration, track_index}` (pass `duration` and `track_index`, or the clip jumps track). Animate the shot at 2× the needed length first | Hair and snow falling, a turn, a kiss |
| **Speed ramp** | Speed changes inside one shot | **App:** right-click the shot → 🎢 Speed ramp → *Hero* (normal, slow moment, normal), *Bullet* (fast into extreme slow and back), *Montage* (fast–slow–fast), *Flash In*, *Flash Out*. Keeps the clip's length, so beats stay in sync; the ramped clip is silent | Hero moments; Bullet on the kiss (pairs with a bullet-time move from `/camera-moves`) |
| **Reverse** | Runs backwards: snow rises, water jumps back up | **App:** right-click → ⏪ Reverse clip | A memory rewinding, a surreal beat |
| **Freeze frame** | Holds one moment while the song goes on | **App:** right-click at the playhead → 🧊 Freeze frame (2 s) | The last frame, "remember this", a beat stop |
| **Light flash** | A burst of white light, often hiding a cut | `set_transition {clip_id, kind: "dip_white", duration: 1 beat}` on the incoming shot | A drop, a camera-flash beat, into a memory |
| **Strobe** | Fast flicker that chops movement into flashes | `beat_effect {clip_ids, effect: "flicker", every: "beat", amount: 0.4}` | A club scene, panic, a heartbeat; never on long stretches |
| **Zoom punch** | A zoom kick on each downbeat | `beat_effect {clip_ids, effect: "pulse", every: "bar", amount: 0.3}` | Fireworks, the hook (used on the Mistletoe fireworks shot) |
| **Crash zoom** | A sudden fast zoom in on the beat | `set_keyframes {clip_id, property: "scale", keyframes: [{t: beat, value: 1}, {t: beat+0.15, value: 1.6}]}`, or `apply_motion_preset punch_in` | Comedy, shock, a hard hook |
| **Camera roll** | The frame rotates, so the horizon tilts | `set_keyframes` on `rotation` (0 → 15° over a bar, or a full 360° spin into a cut) | Dizzy, in love, drunk |
| **Match cut** | A cut between two shots with the same shape, movement or idea | Plan it in the storyboard: draw shot B to echo shot A (the round chandelier, then the round moon; her hand opening, then a firework bursting). Hard cut on the beat | Linking two scenes or times |
| **Match motion** | A movement started in one shot continues in the next | Plan the stills: A ends mid-gesture (a hand swinging right), B starts with the same gesture in a new place. Cut mid-motion on the beat | Travelling through places in one gesture |
| **Seamless transition** | A cut hidden behind a dark object or fast movement crossing the lens | Animate shot A ending with something crossing the lens ("a dark pillar passes close to the camera") and shot B starting from it; cut in the dark frame | Making two places feel like one take |
| **Whip transition** | A fast blurred whip with the cut hidden in the blur | `set_keyframes` on the last 0.2 s of A and the first 0.2 s of B: `x` slides 0 → 0.6 (A) and −0.6 → 0 (B), with `blur` 0 → 40 → 0. Or animate both shots with a whip-pan motion prompt (`/camera-moves`) and cut in the blur | Energy between scenes |
| **Double exposure** | Two images in one frame: a memory over the present | Put the second shot on the track above with `update_clip {opacity: 0.4}`, plus `fade_in`/`fade_out` of a beat or two. Works best with a dark or plain background in one of the two | Memories, longing, a face filled with snow or city lights |

## FFmpeg recipes (effects RustCut doesn't have yet)
Render a new file from the shot's source, then swap it in: `import_media`, then `replace_media {clip_id, with_media_id, scope: "clip"}`, then `render_frame` to check. Keep the original. Work in the project folder, not the storyboard folder.
```bash
S="<shot>.mp4"; O="<shot> - <effect>.mp4"
# Echo print / ghost trails: fading copies follow moving things
ffmpeg -i "$S" -vf "tmix=frames=8:weights='8 7 6 5 4 3 2 1'" -an "$O"
# Step-print: smeared stutter (repeat every frame twice, then blend)
ffmpeg -i "$S" -vf "setpts=2*PTS,tmix=frames=3,fps=24" -an "$O"
# Low frame rate: choppy, stop-motion feel (8 fps held, played at 24; try fps=12 for subtler)
ffmpeg -i "$S" -vf "fps=8,fps=24" -an "$O"
# Mirror: left half reflected onto the right
ffmpeg -i "$S" -vf "crop=iw/2:ih:0:0,split[a][b];[b]hflip[c];[a][c]hstack" -an "$O"
# Kaleidoscope (4-way mirror)
ffmpeg -i "$S" -vf "crop=iw/2:ih/2:0:0,split[a][b];[b]hflip[c];[a][c]hstack,split[d][e];[e]vflip[f];[d][f]vstack" -an "$O"
```
Step-print doubles the length: trim it back on the timeline, or start from a half-length cut. Mirror and kaleidoscope change the picture's symmetry, so use them on b-roll and abstract shots, not on faces.

## Where to use them (an R&B or pop video)
| Section | Effects |
|---|---|
| Intro | Freeze frame or light flash on the first beat; a slow wandering shot |
| Verses | Almost none: a slow-motion moment at most |
| Chorus / hook | Zoom punch on downbeats, a light flash into the hook, one crash zoom |
| Instrumental / solo | Echo print or double exposure on a performer; slow motion |
| Bridge | Double exposure (memory over present), reverse for a rewind |
| Climax | Speed ramp (Hero or Bullet) on the key moment |
| Outro | Slow motion, then a freeze frame or dip to the end card |

Report what was applied (effect, clip, time), the backup name, and the frame check.
