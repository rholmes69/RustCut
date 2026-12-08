---
name: motion-canvas
description: Make vector motion graphics with Motion Canvas (TypeScript generator scenes) for a RustCut video, such as animated lower thirds, kinetic lyric typography, shape transitions, diagrams, countdowns or a split-screen layout. Render a transparent PNG sequence, convert it to a ProRes 4444 .mov and layer it in RustCut. Use when the user asks for Motion Canvas, or code-driven 2D animation with precise, timeline-style choreography.
---

# Motion Canvas for RustCut videos

[Motion Canvas](https://motioncanvas.io) describes animation as a TypeScript generator (`yield* node().scale(2, 1)`) and previews it live in its editor, with audio and a timeline. It's strongest for precise 2D choreography: shapes, lines, text, layouts and morphs. For 3D use `/threejs`, for particles `/proton-particles`, and for React components and captions `/remotion-markup`.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"
M="$D/motion-canvas"
```

## Rules (always)
- Everything is time-driven by the generator. No timers or unseeded randomness; use `useRandom()` with a seed.
- **Transparent background:** leave the scene background empty (no full-size `Rect` behind everything), and export **PNG** frames, which keep the alpha.
- Fonts are local files (`@font-face` in a CSS file the project imports), not web URLs.
- No readable text or logos except the user's own (artist name, song title, lyrics, the Ready Rock Media logo).

## 1. Set up (once per video, free)
```bash
cd "$D" && npm init @motion-canvas@latest -- --name motion-canvas   # pick TypeScript; it creates $M
cd "$M" && npm install
```
- Set the size and fps in the project settings (editor sidebar → Project settings), to match the RustCut project (e.g. 1920×1080, 30 fps). Set the background to **transparent** (none).
- To time scenes to the song, add the audio in `src/project.ts`: `makeProject({ scenes: [...], audio: "<song>.wav" })`. The editor shows the waveform, so you can line up `waitFor()` and `waitUntil("chorus")` time events with it.

## 2. Write scenes
```tsx
import { makeScene2D, Txt, Rect } from "@motion-canvas/2d";
import { createRef, all, waitFor, easeOutCubic } from "@motion-canvas/core";

export default makeScene2D(function* (view) {
  const bar = createRef<Rect>();
  const name = createRef<Txt>();
  view.add(
    <Rect ref={bar} x={-560} y={380} width={0} height={6} fill="#E3A27A" radius={3}>
      <Txt ref={name} y={-40} text="AISHYLA" fontSize={44} letterSpacing={18} fill="#fff6ec" opacity={0} />
    </Rect>,
  );
  yield* bar().width(520, 0.6, easeOutCubic);
  yield* all(name().opacity(1, 0.5), name().y(-56, 0.5));
  yield* waitFor(3);
  yield* all(bar().width(0, 0.5), name().opacity(0, 0.4));
});
```
Run `npm start` and open the editor URL it prints (`http://localhost:9000`) for the user to preview and steer. Time events (`waitUntil("drop")`) can be dragged onto the beat in the editor's timeline.

Patterns that suit music videos:
- **Kinetic lyrics:** one `Txt` per word. Pop each in on its sung time (from the RustCut Lyrics track: export it as JSON with node), with a scale overshoot and colour on stressed words.
- **Lower third / credits:** a bar that grows, the name, and the role underneath, in the video's accent colour.
- **Shape transitions:** a circle iris or a diagonal wipe in the palette, rendered as a transparent overlay that covers a cut.
- **Diagrams or maps:** `Line` with `end` animated 0→1 to draw a route or a connection; `Layout` for tidy grids.

## 3. Render (free, local)
1. In the editor: **Video settings → Rendering**. Exporter: **Image sequence**, format **PNG**, the range, then **Render**. The frames land in `$M/output/<project>/`.
2. Convert the frames to a transparent `.mov` for RustCut:
   ```bash
   ffmpeg -hide_banner -y -framerate 30 -i "$M/output/project/%06d.png" -c:v prores_ks -profile:v 4444 -pix_fmt yuva444p10le "$D/<Title> - mc <name>.mov"
   ```
   Match `-framerate` to the project fps, and the file-name pattern to the frames you got (`ls` first).
3. Check the alpha: `ffprobe … pix_fmt` must be `yuva444p10le`.

Rendering happens in the editor. To drive it without clicking, open the editor in a browser automation tool and press Render. Or use the community `motion-canvas-agent` approach (the editor's HTTP API), after reviewing it.

## 4. Put it in RustCut
Follow `/threejs` step 5:
1. Back up the project.
2. `import_media`, then `add_clip {media_id, start: T}`, which lands on the track above Main.
3. `render_frame` to check.
4. `save_project`, then restore any dropped top-level keys.
