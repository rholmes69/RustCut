---
name: music-video-motion-ideas
description: Come up with Remotion and HyperFrames motion-graphics ideas that push a RustCut music video's story forward (phone feeds and likes on a social-media lyric, name cards, time-of-night chapter stamps, DM bubbles, particles on the beat, a 3D chrome hook title, memory frames, an end screen), each tied to the treatment, a lyric and an exact cut, then build the chosen ones as transparent overlays and place them over the cut. Use when the user asks for Remotion or HyperFrames ideas, overlays, motion graphics, graphics "to enhance the story", or polish beyond transitions for a music video.
---

# Motion-graphics ideas for a music video (Remotion + HyperFrames)

The pictures tell the story. Overlays add what the cameras can't: what's on a phone, the time of night, a name, a memory, a feeling on the beat. Proven on **Desire v3**:
- **Remotion:** likes, notifications, gold dust, confetti and a chrome title.
- **HyperFrames:** name cards, four chapter cards, a DM exchange, typing, a story and a status.

All of them were transparent MOVs on two tracks above Main. The project is `Videos/RustCut AI/Desire v2 music video/` (`remotion/`, `hyperframes/`, `v3-overlays/`).

Everything here is **free**: it's code rendered locally.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"
P="$D/<Title>.rcproj"
SB="$D/music-video-<slug>/storyboard.json"
```

## 1. Read (free)
- `treatment.md` and `theme.txt`: the story, the hero moments, the palette, the cast and the emotional beats.
- **Lyrics with times:**
  ```bash
  node -e 'const p=JSON.parse(require("fs").readFileSync(process.argv[1]));p.tracks.find(t=>t.name=="Lyrics").clips.forEach(c=>console.log(c.start.toFixed(1),c.source.Text.content.replace(/\n/g," ")))' "$P"
  ```
- **The cut:** `python -I .claude/skills/transitions/transitions.py list "$P" --storyboard "$SB"`. This gives each shot's time, plus the transitions and beats.
- What's already over the cut: the intro and outro cards, the existing overlays, and which shots are lip-sync or singing shots.

## 2. Find the moments
Look for places where a graphic **adds story**, not decoration:
- **A lyric names something we can't see:** a feed, likes, a DM, a selfie, a time, a place, a number.
- **A blank phone screen in a shot** (the theme asks for blank screens). This is a ready-made screen insert.
- **A change of time or place** with no establishing shot: a time-of-night stamp or a chapter card.
- **A character's first appearance:** a name card.
- **The treatment's dream or surreal moment** that the stills only hint at: particles or 3D.
- **The chorus downbeats and drops:** particles or a pulse on the beat.
- **A memory montage:** frames, photographs, a scrapbook.
- **The end:** an end screen with room for YouTube's end-screen elements.

## 3. Pick the tool

| Use **Remotion** (React, `/remotion-best-practices`) for | Use **HyperFrames** (HTML + GSAP, `/hyperframes`) for |
|---|---|
| Particles and physics (`/proton-particles`): glitter, bubbles, confetti, sparks | Typography cards: names, chapters, time stamps, credits |
| 3D (`/threejs`): chrome titles, a spinning object, starfields | UI mock-ups: DM bubbles, typing, stories, status, end screens |
| Data that animates: counters, meters, likes climbing | Anything using the ~450 registry blocks (`/hyperframes-registry`): search before building |
| Beat-locked motion from `project.music` beats (pass the beat times as props) | Frames around footage (`<video>` inside a card), lower thirds |
| Feeds and scrolling lists built from data | Quick edits: the user can open it in the HyperFrames desktop app |

## 4. Write the ideas
**Format** (one per idea): number, **title**, tool, **time range**, the lyric or shot it lands on, **story purpose** (one line: what it tells the viewer), **look** (palette from `theme.txt`, fonts, motion), and **placement** (track above Main, blend, size and position).

**Rules for every idea:**
- **Tie it to the treatment.** Each idea names the story beat it serves. If it doesn't serve one, drop it.
- **Keep faces clear,** especially lip-sync and singing shots. Place graphics in the empty side of the frame: render a frame (`render_frame`) and look first.
- **Don't fight the lyric captions** (lower band, y ≈ +0.36). Put graphics above them, or hide that lyric clip if the graphic is the lyric (say so).
- Text inside the **80% title-safe area**, the rest inside the 90% action-safe area.
- **Brand names:** none, and no real app logos. Use generic shapes (heart, bubble, camera shutter). Overlays may carry readable text; keep it to names, times and short words from the lyrics.
- **Spacing:** about one overlay every 15–30 s, more in a montage. Never two overlays fighting in the same frame.
- **Durations** start and end on beats (beat = 60 / BPM). Particles hit on downbeats.

Save the list as `$D/motion-ideas.md` and show it to the user as a table. Ask which to build.

## 5. Build (after the user picks)
### Remotion
- **Project:** copy `Desire v2 music video/remotion/` (`package.json`, `tsconfig.json`, `remotion.config.ts`, `src/index.ts`) to `$D/remotion/`, then link Desire's `node_modules` instead of installing (`cmd //c mklink /J "<new>\node_modules" "<Desire>\node_modules"`, Windows paths). Start from Desire's components (`Likes`, `Notifications`, `GoldDust`, `Confetti`, `ChromeTitle`) and recolour them; write new ones in `src/`.
- **Transparent render**, 1920×1080, 30 fps:
  ```bash
  cd "$D/remotion" && npx remotion render src/index.ts <Id> "../overlays/remotion-<Id>.mov" --codec=prores --prores-profile=4444 --pixel-format=yuva444p10le --image-format=png
  ```
- **Check:** `npx remotion still src/index.ts <Id> check.png --frame=<n>` at two or three frames. Look at them over a real frame of the cut.

### HyperFrames
- **Project:** `npx hyperframes init "$D/hyperframes/<name>" --skip-skills --skill=hyperframes`, or copy a Desire card (`hyperframes/aishyla-card`, `v3/chapter-1`, `dm`).
- **Check:** `npx hyperframes check --json`, then `npx hyperframes snapshot --at …`.
- **Render:** `npx hyperframes render --format=mov --quality=delivery --skill=hyperframes -o "../../overlays/<name>.mov" --quiet`. MOV keeps transparency; use MP4 only for a full-frame card.
- A frame around footage (memory photographs): the frame is static, so a transparent PNG is enough (`npx remotion still … --image-format=png`; Champagne Dreams' `Polaroid.tsx` has a 1152×648 window centred). Place it **over** the shot in RustCut, so the footage stays editable.
- **Several variants of one card** (time stamps): render once per variant, swapping the variable's default in `index.html` and the text in the scene with `sed`, then put the originals back.

### Place (MCP, RustCut closed)
1. Back up: `cp "$P" "$D/<Title>.before-overlays.rcproj"`.
2. `open_project`, then `import_media` all the MOVs, then `add_clip {media_id, start}`. Each lands on the first free track above Main (an overlapping clip makes a **new track at index 1**, shifting the others down: re-read `track_index` from the replies); keep Remotion and HyperFrames on separate tracks, as in Desire.
3. **Screen inserts** (a feed on a blank phone): `update_clip` with `scale`, `x`, `y` and `rotation` to fit the phone. If the phone moves, use `set_keyframes` on position. Check with `render_frame` at the start, middle and end.
   - **Measure in canvas coordinates.** Shot videos are often 1280×704, letterboxed to 1920×1056 at y+12: `ffmpeg -i shot.mp4 -vf "select='eq(n,0)+eq(n,24)+…',scale=1920:1056,pad=1920:1080:0:12,crop=480:480:<x>:<y>,drawgrid=w=40:h=40:c=yellow@0.4,tile=5x1"` and read the screen's corners every second.
   - Render the insert at the **screen's shape** (a modern phone is about 0.42 wide to 1 tall; Champagne Dreams' `Feed` is 300×714). Scale = screen height ÷ 1080; rotation is clockwise degrees (a phone leaning right ≈ +23°). Keyframe `x`, `y`, `scale` and `rotation`.
4. **Memory photos**: on the main flashback clip, `blur` 25 and `brightness` −0.2; `add_clip` the same media on the overlay track **below** the frame with `source_in` = clip's + 0.5, start + 0.5, duration − 1.0, `scale` 0.614 (fills a 648-high window from a 1056-high fit), rotation ±3 alternating, fades 0.4, volume 0; then the frame PNG on the track **above**, same start, length, rotation and fades. Keeping inside the clip's middle avoids its dissolves.
5. Lyric clips that a graphic replaces: set their `opacity` to 0 (don't delete them, so the lyric video still has them).
6. `render_frame` at each overlay's middle, then `save_project`. Restore any top-level keys the MCP server dropped (the node one-liner in `/transitions` step 4.6). Then `export_video` the 720p preview.

## 6. Report
Report:
- what was built, with time, tool and file;
- the frames checked;
- the backup;
- anything changed in the cut, such as hidden lyric clips.

Offer the next stage of `/music-video-production`.
