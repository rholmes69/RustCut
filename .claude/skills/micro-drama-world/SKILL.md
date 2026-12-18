---
name: micro-drama-world
description: Make the locations for a RustCut micro-drama series - two or three reference stills, each a wide, empty, fully visible room or place in the series' aspect (9:16 or 16:9), with the lighting written down so a location never changes mid-episode, plus a one-line lock for each. Use after /micro-drama-story (and alongside /micro-drama-cast) when the user wants locations, sets, a world or a setting for a micro-drama or mini drama series. Costs about 7 cents per image; always quote and ask first.
---

# Micro-drama world

Stage 2b of the micro-drama workflow (plan: `docs/specs/micro-drama-workflow.md`). A series uses **two or three locations** and keeps them the same. Each one is a reference still that `/micro-drama-scenes` and `/micro-drama-shoot` give to the video model, so a room looks like the same room in every scene.

## Rules
- **Ask before spending.** Each image is about 7 cents. Quote the count and total, then wait for a yes. Ask again after two redraws of one image.
- **Never print API keys.**
- No people, no readable text, no logos, no real brands or landmarks that could be mistaken for a real company.
- At most 3 locations per series. A fourth is a sign the story is too big for a micro-drama.

## 1. Choose the locations (free)
From the scripts, list each place that appears and how many scenes use it. Keep to 2 or 3: merge places that can share a set. For each, write the **lighting** (for example "cold overhead fluorescent, grey morning light through glass") and the time of day. A second time of day is a separate image, drawn only if a scene needs it. Show the user the list and get a yes.

## 2. Draw each location (paid, about 7 cents)
Template (fill the brackets; the series aspect comes from `cast.json` or `bible.md`):
```
Wide, empty shot of [the location], no people, [the lighting], [vertical 9:16 | horizontal 16:9], photorealistic. Show the whole room so the doors, windows and furniture are all visible.
```
```bash
cd "$(git rev-parse --show-toplevel)" && env -u OPENROUTER_API_KEY MV_DIR="<series>/world" MV_STAGE=sheet MV_SHEET_NAME="<Location>" MV_SHEET_PROMPT=x MV_SHEET_ASPECT=9:16 MV_SHEET_KIND=location MV_SHEET_FULL_PROMPT="$(cat "<series>/world/<name>-prompt.txt")" cargo test --release --lib pipeline_music_video -- --ignored --nocapture 2>&1 | grep -E "sheet:|test result|panicked"
```
Use `MV_SHEET_ASPECT=16:9` for a horizontal series. It saves `<name>-location.png` in `world/`.

Look at each image before showing it. Check: nobody in it, the whole space is visible, the lighting matches, nothing readable. Show the user and get a yes, or redraw.

## 3. Locks and the world file
For each location write a one-line **lock** that scene prompts repeat: what the place is, its lighting, "same room in every shot". Save `world/locations.json`:
```json
{ "locations": [ { "name": "Boardroom", "image": "world/boardroom-location.png", "lighting": "cold overhead fluorescent, grey morning", "lock": "The boardroom in @ImageN: glass-walled, long glass table, cold fluorescent light. Same room in every shot." } ] }
```
Check that every image file exists, and report what was spent.

## Hand-off
The next step is `/micro-drama-scenes`: it uses these images (up to 9 reference images in a scene, so a scene with two characters and one location uses 3). Do not start it without being asked.
