---
name: sound-effects
description: Add sound effects to a RustCut video project - find the on-screen moment frame by frame (an impact, a door closing, footsteps, glowing eyes, a whoosh, sirens, a crash), generate each sound with ElevenLabs, measure where its hit is, and place it so the hit lands on the frame, with sensible volume, fades and tracks; then save and restore any keys the MCP server drops. Use when the user asks for a sound effect, SFX, foley, "add the sound of…", "make the … sound real", or to change one (e.g. "make the growl a female growl").
---

# Sound effects for a RustCut video

Proven on **Forever With U v2** (about 25 effects over one evening: elevator doors, footsteps, a crucifix ring, glowing eyes, a roof shatter, fangs, police radio and more). The worked list is in [example-forever-with-u-v2.md](example-forever-with-u-v2.md).

```bash
K=.claude/skills/sound-effects
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"
P="$D/<Title>.rcproj"
SFX="$D/RustCut AI/sfx"
```

## Rules (always)
- **Cost:** ElevenLabs sound generation is paid from the user's ElevenLabs plan credits; no OpenRouter money. **It is never free**, even when the script's credit counter shows "moved 0": ElevenLabs updates that counter late (often minutes after the run). Report it as plan credits, quote the counter ("2,028 of 363,000 used"), and don't call the sounds free. Ask first only if the user hasn't asked for the sound, or for a batch of more than about five.
- **Never print the key.** `sfx.js` reads `elevenlabs_key` from `%APPDATA%/RustCut/ai.json` and scrubs errors. Don't `cat` the file.
- **RustCut must be closed** before editing the project (`tasklist | grep -i rustcut.exe`; `rustcut-mcp.exe` is fine). Never kill it; ask the user to save and close it, and re-check right before each edit (they reopen it between turns). If it's open mid-task, stop before `save_project`; nothing in memory has touched the file.
- **Back up before each edit:** `cp "$P" "$D/<Title>.before-<what>-sfx.rcproj"`.
- **After every `save_project`**, restore any top-level keys the MCP server dropped (step 5).
- No music in effects unless asked; say "no voices" unless the voice is the sound (growl, hiss, gasp). Keep sounds non-gory: impacts and snarls, never wet gore.
- Don't delete old sound files without asking; an unused one costs nothing.

## 1. Find the moment (free)
1. Find the clip: list the main-track clips with their media file names, and the sound tracks' clips around that time (some moments already have a sound; say so and offer to layer or replace).
   ```bash
   node -e 'const p=JSON.parse(require("fs").readFileSync(process.argv[1]));const m={};(p.media||[]).forEach(x=>m[x.id]=x.path);p.tracks.forEach((t,i)=>t.clips.filter(c=>c.start<+process.argv[3]&&c.start+c.duration>+process.argv[2]).forEach(c=>console.log(i,t.name,c.id,c.start.toFixed(3),c.duration.toFixed(3),"si",(c.source_in||0).toFixed(2),"sp",c.speed,c.source.Media!=null?(m[c.source.Media]||"").split(/[\\\/]/).slice(-2).join("/"):"")))' "$P" <from> <to>
   ```
2. Tile the shot's source video with frame numbers and find the action:
   ```bash
   ffmpeg -hide_banner -loglevel error -y -i "<shot video>" -vf "fps=4,scale=320:-2,drawtext=fontfile='C\:/Windows/Fonts/arialbd.ttf':text='%{pts\:flt}':x=4:y=4:fontsize=20:fontcolor=yellow:box=1:boxcolor=black,tile=6x3:padding=2" -frames:v 1 "$D/<name>-tile.jpg"
   ```
   Use `fps=6` or `8` and a crop for quick actions (foot plants, a fang snap).
3. **Source time → timeline:** `timeline = clip.start + (source_t − clip.source_in) / clip.speed`. Ignore moments outside `[source_in, source_in + duration × speed]`; they aren't in the cut.
4. Check the story too: an action can fall on a cut (a blow that happens between two shots lands on the cut), or not be shown at all (a roof already broken in the frame). Say how you're timing it and why.

## 2. Write the sound (free)
One sound per moment, 1–4 s (footsteps or a rush may be longer). Describe:
- **The source and the action:** "heavy brushed-steel elevator doors sliding shut … a solid metallic thud as they meet".
- **Space and distance:** "in a huge marble lobby with a cold echo", "heard from outside", "close up".
- **Character:** for two characters doing the same thing, make them different (Crystal's fangs: dark, a wet crunch and a low stinger; Aishyla's: a bright silvery shing and a shimmering ring).
- **Negatives:** "no music", "no voices", and "no click" or "no glass breaking" when another layer already covers that.
- **Voices that must read as a gender:** say it plainly and twice ("a clearly feminine female voice … unmistakably a woman"), plus "no animal".

Recurring ideas that worked:

| Moment | Sound |
|---|---|
| A supernatural glow (eyes, an object) | a low ominous hum swelling up (villain), or a soft warm shimmering chime swell (hero) |
| Lights with no natural sound (police lights) | the radio dispatch squelch and muffled chatter from the cars outside |
| A crash zoom on an object | a bright metallic ring with a sub boom |
| A whip pan | one fast whoosh |
| Flight or a leap | a whoosh into rushing wind with clothes fluttering |
| An impact that cuts to the aftermath | a body slam timed to the cut, then the existing crash |

## 3. Generate (ElevenLabs credits)
Write the list to a scratch JSON and run the script (it skips files that already exist, so pick a new file name for a new take):
```bash
cat > "<scratch>/sounds.json" <<'EOF'
[{ "file": "elevator-doors-close.mp3", "seconds": 2, "text": "Heavy brushed-steel elevator doors sliding shut … no ding, no music" }]
EOF
node $K/sfx.js "<scratch>/sounds.json" "$SFX"
```
It prints each file's **hit** (the first moment within 1 dB of its peak) and a 50 ms peak timeline, plus any cost header ElevenLabs returns, and at the end the account's credit counter (used of limit, and how much it moved; it lags, so "moved 0" is normal).

## 4. Place it (MCP, RustCut closed)
1. **Line the hit up with the frame:** `start = moment − hit_offset`, where `hit_offset` is the hit time from step 3. Many generated sounds hit at 0–0.3 s; whooshes and swells peak later (0.5–1.3 s).
2. `open_project` (its output is huge and goes to a file: don't read it), `import_media` the file, then `add_clip {media_id, start, duration, track_index}` on a sound-effects track (`Audio 2`/`Audio 3`/…; never the song's track).
   - **Trim with `duration`** to cut a long tail, a stray blip at the end, or to stop at a cut.
   - A busy track makes RustCut put the clip on another track or **create a new one**; read `track_index` in the reply and pass it to later `update_clip` calls. Mention a new track in the report.
3. `update_clip {clip_id, volume, fade_in, fade_out, track_index}`:
   - **Volume** from the measured level: a sound peaking near 0 dB goes to 0.8–0.9; a quiet drone (around −36 dB average) to 2–2.5; repeats of the same effect a little lower (0.8) so they don't feel louder each time.
   - **Fades:** 0.05–0.15 s in on hits (or none), 0.3 s in on swells; 0.2–0.6 s out, ending at or just after the cut.
4. **Reuse** a sound already in the project for a matching moment (the same hum for both characters' glowing eyes); it's free and ties the moments together.
5. **Replace** a sound in place with `replace_media {clip_id, with_media_id, scope: "clip"}`; then reset its volume for the new file's level.

## 5. Save and check (free)
```bash
# after mcp save_project:
cd "$D" && node -e 'const fs=require("fs");const b=JSON.parse(fs.readFileSync(process.argv[1],"utf8"));const p=JSON.parse(fs.readFileSync(process.argv[2],"utf8"));const lost=Object.keys(b).filter(k=>!(k in p));for(const k of lost)p[k]=b[k];if(lost.length)fs.writeFileSync(process.argv[2],JSON.stringify(p,null,2));console.log("restored",lost);console.log(p.tracks.map((t,i)=>i+" "+t.name+" "+t.clips.length).join(" | "))' "<backup>.rcproj" "<Title>.rcproj"
```
`restored []` means nothing was dropped. The per-track clip counts confirm the clip landed where you think.

You can't hear the mix. For a sync-critical sound, offer a short preview: cut the shot's video and mux the song plus the effect over it with ffmpeg (song time = timeline − the song clip's start + its `source_in`).

## 6. Report
For each sound: what it is, the timeline time and track, how it lines up with the picture (the frame it hits), volume and fades, and what it plays with (sounds already there). Then the cost (plan credits, with the counter reading), the file name in `RustCut AI/sfx`, the backup, and anything to check by ear (a hit 0.15 s from another, a quiet tail, a voice that should read as female). Offer a free fix for each (move it, a new take, delete the old layer). Don't re-export unless asked; the user checks in RustCut.
