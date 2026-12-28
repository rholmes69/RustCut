---
name: micro-drama-shoot
description: Shoot an approved micro-drama episode in RustCut - speak each scene's dialogue with the characters' ElevenLabs voices, make each 15-second scene with Seedance 2.0 (character sheets, location and approved storyboard stills as tagged references, the dialogue track as @Audio1 so the right mouth moves), check faces and lip-sync, retake within the budget, add sound, assemble the scenes on a 9:16 or 16:9 timeline with captions and the "follow for part 2" end card, and export. Use after /micro-drama-scenes when the user wants to generate, shoot, render, assemble or export a micro-drama or mini drama episode. This is the expensive stage (about 3.63 USD per scene on Fast): always quote and ask first, and run the first scene alone.
---

# Micro-drama shoot

Stage 4 of the micro-drama workflow (plan: `docs/specs/micro-drama-workflow.md`). Input: an episode whose scenes are `"approved"` in `epNN\scenes.json` (from `/micro-drama-scenes`), `cast.json` with voices. Output: `epNN\epNN.mp4`.

## Rules
- **Ask before spending, every time.** Quote the scene (video seconds times the model's price, plus voice characters) and the running total against the budget in `state.json`, then wait for a yes. The money in this skill is the video: Seedance 2.0 Fast is about $0.2419 per second ($3.63 for 15 s), best about $0.3034 ($4.55).
- **Run the first scene alone.** Check faces, lip-sync and the "who talks" problem before making the rest. Do not batch scenes until the user has approved the first result.
- **One retake per scene without asking again; ask before a second.** Stop at the budget even if a scene is unfinished.
- **Never print API keys.** Filter tool output: `sed -E 's/fal_[A-Za-z0-9_:-]+/[key]/g'`. A refused request (real-person likeness, HTTP 422) is not charged: tell the user, never edit an image to get past the filter.
- **Keep `state.json` true.** After every paid call add what was spent. Spend on earlier stages is already in it.
- Warn the user before changing a project open in RustCut. Never kill RustCut.

## Files
```
epNN\prompts\sN.txt        the final prompt (with the storyboard stills added)
epNN\audio\sN-dialogue.mp3 the scene's dialogue on one track
epNN\audio\lines\          each spoken line, cached
epNN\clips\sN-takeK.mp4    generated scenes
epNN\clips\storyboard.json  the prompts, for the Reshoot dialog (shoot_tools.py storyboard)
epNN\epNN.mp4              the finished episode
state.json                 { "budget_usd": 25, "spent_usd": ..., "log": [{ "step", "usd" }] }
```
If `state.json` does not exist, make it and ask the user for the budget.

## 1. Prepare a scene (free; the voice lines cost about 1 cent)
```bash
T=.claude/skills/micro-drama-shoot/shoot_tools.py
python -I $T prompt   "<series>" 1 <scene>             # writes prompts\sN.txt and prints the images in tag order
python -I $T dialogue "<series>" 1 <scene> --dry-run   # counts the characters and the cost
python -I $T dialogue "<series>" 1 <scene>             # speaks the lines and builds the 14 s dialogue track
```
The track holds every line at its time on one silent track, because `reference_shot` takes one audio file of up to 15 s. A scene with no dialogue has no `@Audio1`: delete the "Dialogue" paragraph from the prompt. Listen to the track (or at least read the warnings about lines that overlap).

## 2. Dry run and quote (free)
```bash
cd "$(git rev-parse --show-toplevel)" && env -u OPENROUTER_API_KEY REF_DRY=1 REF_IMAGES="<the images line, as printed>" REF_PROMPT_FILE="<series>/epNN/prompts/sN.txt" REF_SECONDS=15 REF_MODEL=fast REF_ASPECT=9:16 REF_AUDIO="<series>/epNN/audio/sN-dialogue.mp3" cargo test --release --lib refshot_live -- --ignored --nocapture 2>&1 | sed -E 's/fal_[A-Za-z0-9_:-]+/[key]/g'
```
It prints the tags, any warning (an image the prompt does not tag), and the estimate. Use `REF_ASPECT=16:9` for a horizontal series. The same call is available through the `reference_shot` tool with `dry_run: true` when the MCP server is connected and the project is open at the series' aspect (the tool takes its aspect from the open project).

**480p test takes.** Add `REF_RES=480p` (or `resolution: "480p"` on `reference_shot`) to make a take at about 45% of the price: a 15 s Fast scene is about $1.61 instead of $3.63 (fal lists only the 720p price, so the 480p figure is an estimate; check the first real charge). Faces and mouths are smaller (480x854 for 9:16), so use it to test a prompt or a retake, then shoot the keeper at 720p. Both resolutions need a fresh quote and a yes.

Show the user: the scene, the images, the estimate, the total spent so far, what would be left. Wait for a yes.

## 3. Shoot (paid)
The same command without `REF_DRY` and with `REF_OUT="<series>/epNN/clips"`, keeping the `grep`:
```bash
... cargo test --release --lib refshot_live -- --ignored --nocapture 2>&1 | sed -E 's/fal_[A-Za-z0-9_:-]+/[key]/g' | grep -E "^video:|estimate|warning|panicked|error"
```
It prints `video: <path> (<seconds> s, <w>x<h>)`. Rename the file to `sN-take1.mp4`, add the cost to `state.json`. The clip is silent (the model's own audio is off): the dialogue and sound are added in the edit. Rendering takes several minutes.

## 4. Check the take
Make a contact sheet and look at it (Read the image):
```bash
ffmpeg -hide_banner -loglevel error -y -i <sN-take1.mp4> -vf "fps=2,scale=240:-2,tile=6x5:padding=3" -frames:v 1 <sN-check.jpg>
```
For each scene check:
- **Faces and outfits** match the sheets (Elena's nose stud, Derek's scar, Priya's glasses). No drift between shots.
- **The right person talks.** A mouth moves only on its own line, at about the right time. In a two-person scene this is the risk: the model must decide whose mouth the audio belongs to.
- **The shots match the storyboard** in order and framing.
- **Nothing extra:** no other people, no readable text, logos or captions, no three-view sheet layout, normal hands.
- **The ending:** a scene that ends on a cut to black (the pilot's scene 4) is cut in the editor at the right frame, not asked of the model.

**Lip-sync timing.** The video may play slightly slow against the audio. Find the frame where the first line starts (look at the sheet around the line's time) and compare. If the mouth is more than about 0.3 s off, adjust the clip's speed or shift the audio when assembling (see `/lip-sync`, `lipsync_check` and `/singing-scene` for the measure-and-fix method). Record what you measured at the end of this file's "What we learned" section, so the next scene starts from it.

If a take fails a check, tell the user what failed and offer one retake with a changed prompt (a sharper description, fewer elements, the line moved) and its price. Keep a failed take as `sN-take1.mp4`; the retake is `take2`.

## 5. Sound (free, by hand)
The video model makes no sound. Each scene's `sound` notes (room tone, one effect, music mood) are added in the editor: RustCut has no sound-effects generator, so use the user's own library, a track they have the rights to, or a generator they choose (for example ElevenLabs sound effects), imported with `import_media` and laid on an audio track below the dialogue. Keep it simple: one room-tone bed per location and one effect per scene. Never use a recording of a real person's voice.

## 6. Assemble (free)
Through the MCP server (or the app by hand), in a project at the series' aspect:
1. `new_project {name: "<series> ep01", aspect: "9:16"}`, then `import_media` the approved takes and the dialogue tracks.
2. `add_clip` each take on the main track in scene order, trimmed to its length. Cut scene 4 to black at its planned frame.
3. `add_clip` each dialogue track at its scene's start on an audio track, and `set_clip_audio` to the voice role. Add the room-tone and effects.
4. **Captions:** most viewers watch without sound, so put each line on screen: `add_text` with the "TikTok caption" preset at the line's start (scene start plus `at`) for the line's length.
5. **End card:** the script's on-screen text (for example "Part 2: follow") over the last second, with `add_text`.
6. Watch it through once. Fix a hard cut or a loud join with `set_transition`; micro-dramas use straight cuts, so keep it plain.
7. `export_video` to `epNN\epNN.mp4`. Check it plays at the right shape and the length.

**One command instead of steps 1 to 5 (short hooks and vlogs, proven on Aishyla's ep4 hook):** write a `spec.json` and run `python -I build_project.py spec.json` (add `--plan` to only print the timeline). It builds the project through the MCP server: the takes on the main track, each spoken line at scene start + its `at` second with a caption, intro and outro cards fitted to the frame over a blurred copy of themselves, a music bed placed so its first drop lands on a scene start, scenes trimmed to whole beats, beat-matched transitions (dip to black into scene 1 and the outro, dip to white on the drop, dissolve between), then `transitions.py check`. See the spec format at the top of the script. It cannot replace listening to it: check that the music has no vocals under the voice lines.

**Reshoot prompts:** run `python -I shoot_tools.py storyboard <epNN folder>` so RustCut's right-click Reshoot shows each scene's prompts. The dialog looks for `storyboard.json` beside the clip, and without it the prompt box is empty. (Reshoot redraws one still and uses an image-to-video model: it will not redo the voice or the reference-to-video look. Re-shoot a scene with this skill; use Reshoot only to read or adapt the prompts.)

**If the MCP server is not connected**, assemble with ffmpeg in one filter_complex instead (it worked for ep01 of The Quiet Exit): `concat` the takes, `adelay` each dialogue track by its measured lag and `apad` it to the scene length, `concat` the audio, mix in a quiet low-passed brown-noise room tone (`anoisesrc`, amplitude 0.02), `drawbox` black from the cut frame, and `drawtext` (Arial Bold 54, white with a black outline, lower third) for each caption and the end card. Write the settings in a script next to the export so it can be re-run. This gives a finished mp4 but not an editable RustCut project.

## 7. Finish
- Update `state.json` and report the episode's total cost against the budget.
- Hand the story notes back: tell the user to update `story-notes.md` with `/micro-drama-story`. Do it if they ask.
- Offer the posting step (titles, captions, hashtags) with `/social-assets` and `social_copy`. Do not upload anything.

## What we learned
Measured on scene 1 of The Quiet Exit (Seedance 2.0 Fast, 15 s, 720x1280, about $3.63 and 4 to 7 minutes per take):
- **No sheet leakage.** Three-view character sheets as references did not show up as a layout in the video.
- **Faces hold.** Faces, outfits and the room matched the sheets and stills in both takes.
- **Lip-sync lag.** The mouth starts about 0.7 s after the audio (2 s in take 1, before the prompt named exact seconds) and keeps moving about 1.4 s after the line ends. Fix: delay the dialogue track in the editor (`adelay`) by the measured lag. Measure it from a 5 fps strip of the speaker's face.
- **A mouth that is small in frame does not move.** Elena's line in a medium over-the-shoulder shot got no visible lip movement in either take. Put every spoken line in a shot where the speaker's face is large and clear, or accept a voice-over there.
- **Prompt wording that helped.** Name the second each line starts ("At exactly 7s her lips move ... ending by 8s"), say the other mouth stays closed, and say "lips must match the audio exactly".
- **Scars and tiny marks** come out much brighter than on the sheet when written as "scar"; "thin, faint, skin-toned scar, not bright" removed it entirely. Treat such marks as optional.
- **Retakes:** a second take costs the same $3.63. Plan for one per scene at most.
- **Short-form timing (ep4 hook):** takes drift (a 15 s scene put its last shot at 13.3 s, not 10 s), so place spoken lines in the editor, not by the plan. Choose the music's start so its first drop lands on a scene cut, and trim scene tails to whole beats (`build_project.py` does both). Put the intro card under a dip to black and the outro under a 4-beat dip to black.
