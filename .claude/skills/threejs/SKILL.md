---
name: threejs
description: Make 3D motion graphics with Three.js (React Three Fiber) for a RustCut video, such as a spinning chrome logo or album cover, a 3D title, a floating vinyl record, a starfield or a beat-driven 3D scene. Render them in Remotion as a transparent ProRes 4444 .mov, then layer them over the shots in RustCut. Use when the user asks for 3D text or objects, Three.js, WebGL or R3F in a video.
---

# Three.js for RustCut videos

Three.js scenes are rendered in **Remotion** with `@remotion/three`. This keeps every frame driven by the frame number, so renders are exact and repeatable. The `.mov` that comes out goes on a track above the shots in RustCut.

Read `/remotion-markup` (its `3d.md`) and `/remotion-create` first. Their rules win where this skill is silent.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"
R="$D/remotion"                     # one Remotion project per video, shared with the other skills
```

## Rules (always)
- **Every movement is driven by `useCurrentFrame()`**: rotation, camera, materials, shader uniforms. Never use `useFrame()` from R3F, clocks, `Date.now()` or unseeded `Math.random()`. Anything that animates by itself flickers in the render.
- `<ThreeCanvas width={width} height={height}>` wraps all 3D content, and the scene has lights. A `<Sequence>` inside it needs `layout="none"`.
- **Transparent background:** no `<color attach="background">`, no full-frame plane, no opaque CSS behind the canvas. Only the objects show over the RustCut shot.
- **No readable text, logos or brand names** unless they are the user's own (artist name, song title, the Ready Rock Media logo).
- Fonts and models are local files in `public/` (`staticFile()`), not URLs.
- Ask before rendering anything long (over about 30 s at 1080p); it can take many minutes.

## 1. Set up (once per video, free)
If `$R` doesn't exist, create it with `/remotion-create` (blank template, TypeScript). Then:
```bash
cd "$R" && npx remotion add @remotion/three && npm i three @react-three/drei
```
Make the composition the same size and fps as the RustCut project: `get_project`, or read `aspect` and `fps` from the `.rcproj`. For example, 1920×1080 at 30 fps for 16:9.

## 2. Song timing (free)
For beat-synced motion, export the beats RustCut already detected, and import them in the composition:
```bash
node -e 'const p=JSON.parse(require("fs").readFileSync(process.argv[1]));const m=Object.values(p.music||{})[0];require("fs").writeFileSync(process.argv[2],JSON.stringify({bpm:m.bpm,beats:m.beats.map(b=>b.time??b)}))' "$D/<Title>.rcproj" "$R/src/beats.json"
```
Turn the time into frames with `beat * fps`. A "pulse" is `Math.exp(-(frame - beatFrame) / 6)` after each beat. Account for the clip's start: if the overlay will sit at timeline time T, subtract `T * fps`.

## 3. Build the scene
Patterns that work well in music videos:
- **Chrome or glass title:** use `Text3D` from drei with a local typeface JSON (convert the font with facetype.js), `meshPhysicalMaterial` (metalness 1, roughness 0.15) and an `Environment` preset (the hdr file is local). Animate a slow Y rotation and a push-in.
- **Floating object** (vinyl record, phone, rose, ring): a GLB in `public/` via `useGLTF(staticFile("x.glb"))`. Add a gentle bob `Math.sin(frame / 20) * 0.1`, and a scale pulse on the beat.
- **Particles or starfield:** `<Points>` with positions from a seeded generator (mulberry32 with a fixed seed). Move the camera forward by `frame * speed`.
- **Light rays or neon rings:** torus geometry with `meshBasicMaterial` in an additive colour. Bloom from `@react-three/postprocessing` works, but check that the alpha stays transparent.
- Match the video's palette from its `theme.txt` (e.g. the warm amber of the memory scenes, the steel blue of the present).

Preview in Remotion Studio (`/remotion-studio`) and let the user steer.

## 4. Render (free, local)
```bash
cd "$R" && npx remotion render <CompositionId> "$D/<Title> - 3D <name>.mov" --codec=prores --prores-profile=4444 --pixel-format=yuva444p10le --image-format=png --muted
```
- If the frames come out **black or empty on Windows**, add `--gl=angle`.
- Check the alpha: `ffprobe -v error -select_streams v:0 -show_entries stream=pix_fmt -of csv=p=0 "<file>.mov"` must say `yuva444p10le`.

## 5. Put it in RustCut (MCP; RustCut closed for the save)
1. Back up the project: `cp "$D/<Title>.rcproj" "$D/<Title>.before-3d.rcproj"`.
2. `open_project`, then `import_media` the `.mov`, then `add_clip {media_id, start: T}`. A start over existing shots lands on the track above Main. Use `update_clip` for scale, position or opacity if needed.
3. `render_frame` at a few times to check that the 3D sits right over the shot with no box around it.
4. `save_project`, then restore any top-level keys the MCP server dropped (the node one-liner in `/transitions` step 4.6).
5. Re-export the preview when the user asks.

## Ideas by moment
| Moment | 3D idea |
|---|---|
| Intro | Artist logo in chrome, turning once and settling, with a light sweep |
| Hook | Song title in glass, pulsing on every downbeat |
| Memory scene | Floating polaroid frames drifting past the camera (images from the stills) |
| Bridge | A slow starfield or dust motes in the theme colour |
| Outro | A vinyl record spinning down as the song fades |
