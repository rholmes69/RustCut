---
name: micro-drama-scenes
description: Turn a micro-drama episode script into shootable 15-second scene cards for RustCut - at most 2 characters, 2 to 4 timed shots, at most 2 short dialogue lines, sound notes, the reference images each scene uses, and a finished Seedance prompt with identity and location locks - then draw one storyboard still per shot, estimate the cost, and record the user's approval before anything is animated. Use after /micro-drama-story, /micro-drama-cast and /micro-drama-world when the user wants scenes, a shot list, a storyboard or scene prompts for a micro-drama or mini drama episode. Costs about 7 cents per still; always quote and ask first.
---

# Micro-drama scenes

Stage 3 of the micro-drama workflow (plan: `docs/specs/micro-drama-workflow.md`). Input: `epNN\script.md`, `cast.json`, `world\locations.json`. Output: `epNN\scenes.json` (scene cards with finished prompts and approved stills). Next: `/micro-drama-shoot`.

Cards and prompts are free. Stills are the only paid step here, and nothing is animated in this skill.

## Rules
- **Ask before spending.** Count the stills, multiply by about 7 cents, and wait for a yes. Ask again after two redraws of one still.
- **Never print API keys.**
- **Scene limits** (a scene that breaks one is split or trimmed, not shot as is): exactly 15 seconds; 2 to 4 shots with timestamps; at most 2 characters; at most 2 dialogue lines, each under 8 words, with the speaker's name; at most 9 reference images.
- **Same words every time.** Each scene's locks (character, location and global) are copied word for word from `cast.json` and `world\locations.json`, never paraphrased.
- Stills are drawn in the series aspect (`cast.json` `aspect`).

## 1. Read and check
Read the script, `cast.json` and `locations.json`. Stop and say what is missing if a character has no sheet, a location has no image, or a scene needs a third character. Fix those with `/micro-drama-cast`, `/micro-drama-world` or `/micro-drama-story` first.

## 2. Write the scene cards (`epNN\scenes.json`, free)
```json
{
  "episode": 1, "aspect": "9:16", "scene_seconds": 15, "model": "fast",
  "global_lock": "Same faces, hair and outfits as the references in every shot. No text on screen. No music. No plastic-looking skin, no oversaturated colour.",
  "scenes": [{
    "n": 1, "title": "The boardroom", "location": "Boardroom", "characters": ["Elena", "Derek"],
    "references": ["cast/elena-...png", "cast/derek-...png", "world/boardroom-...png"],
    "shots": [{ "t": "0-3", "camera": "close-up", "action": "...", "stills": [] }],
    "dialogue": [{ "speaker": "Derek", "at": 11, "tone": "flat, cold", "text": "Security will walk you out." }],
    "sound": { "room": "air conditioning hum", "effect": "paper slide", "music": "none" },
    "prompt": "<finished prompt, below>",
    "estimate_usd": 3.63, "status": "draft"
  }]
}
```
- `references` order is the `@Image1`, `@Image2`, `@Image3` order in the prompt: characters first, then the location.
- Shot times are in seconds and tile 0 to 15 with no gaps.
- Carry the script's on-screen text for the last scene (for example "Part 2: follow").

**The finished prompt** (copy this shape; the shoot skill gives the audio as `@Audio1`):
```
Vertical 9:16, 15 seconds. Photorealistic cinematic drama, shallow depth of field.
References: @Image1 is Elena (character sheet), @Image2 is Derek (character sheet), @Image3 is the boardroom. Only Elena and Derek are in this scene. Nobody else.

0s to 3s: <camera, action, lighting>
3s to 7s: <...>
7s to 11s: <...>
11s to 15s: <...>

Dialogue, spoken in @Audio1 in this order. Each mouth moves only on its own line:
Elena (quiet, steady) at 7s: "The board never voted."
Derek (flat, cold) at 11s: "Security will walk you out."

Lighting: <the location's lighting>.
Locks: <Elena's lock> <Derek's lock> <the location's lock> <global_lock>
```
A line that has to be long becomes a cut to the listener while the voice plays.

## 3. Estimate (free)
`estimate_usd` for a scene is its seconds times Seedance 2.0 Fast, about $0.2419 per second (Fast), or $0.3034 (best): about **$3.63** per 15-second scene on Fast. Add the stills (about 7 cents each) and the voice lines (about 0.022 USD per 100 characters). Show a table of the episode: stills, video, voice, total, and what is left of the user's budget. Do not draw anything yet.

## 4. Storyboard stills (paid, about 7 cents each)
One still per shot, using the same references the scene will use, so problems show up before video money is spent.

Write the prompt to a file:
```
A single photorealistic still frame, vertical 9:16. The reference images in order: image 1 is Elena's character sheet and image 2 is Derek's character sheet: use their exact faces, hair and outfits, but draw one person in one pose, never the three-view sheet layout. Image 3 is the boardroom: keep the room exactly as it is. The shot: <camera and action>. Lighting: <lighting>. Only Elena and Derek appear. No text, no watermark.
```
```bash
cd "$(git rev-parse --show-toplevel)" && env -u OPENROUTER_API_KEY MV_DIR="<series>/epNN/stills" MV_STAGE=sheet MV_SHEET_NAME="s1 shot 1" MV_SHEET_PROMPT=x MV_SHEET_KIND=still MV_SHEET_ASPECT=9:16 MV_SHEET_REFS="<series>/cast/a.png;<series>/cast/b.png;<series>/world/c.png" MV_SHEET_FULL_PROMPT="$(cat "<series>/epNN/stills/s1-shot1-prompt.txt")" cargo test --release --lib pipeline_music_video -- --ignored --nocapture 2>&1 | grep -E "^sheet:|panicked|error"
```
It prints the saved path and the cost. Put each path in the shot's `stills`.

Look at every still (Read the image) before showing it. Check: the right people only, faces and outfits matching the sheets (the distinctive detail visible), the location unchanged, no text, no three-view layout, hands normal. Redraw with a more specific prompt if one fails (and count it).

## 5. Approval
Show the stills scene by scene with the lines under them. The user approves, or names what to change. Set each approved scene's `status` to `"approved"` and keep a running total in `epNN\scenes.json` (`spent_usd`). Only approved scenes go to `/micro-drama-shoot`.

## Hand-off
Tell the user the next step is `/micro-drama-shoot` (voice lines, video, lip-sync check, assembly), with its price. Do not start it without a yes, because it is the expensive stage.
