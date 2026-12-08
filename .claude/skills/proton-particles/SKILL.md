---
name: proton-particles
description: Make particle effects with the Proton particle engine (proton-engine on npm) for a RustCut video, such as sparks, embers, rain, snow, confetti, smoke, hearts, glitter or bursts on the beat. Render them in Remotion as a transparent ProRes 4444 .mov, then layer them over the shots in RustCut. Use when the user asks for particles, sparks, confetti, embers, snow or Proton.
---

# Proton particles for RustCut videos

[Proton](https://github.com/drawcall/proton) (`proton-engine`) is a lightweight 2D canvas particle engine. Here it runs inside a **Remotion** composition, so the particles render as a transparent `.mov` that goes on a track above the shots in RustCut. For particles in a 3D scene, use `/threejs` (or `three.proton`).

Read `/remotion-markup` and `/remotion-create` first.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"
R="$D/remotion"
```

## The one hard rule: deterministic particles
Remotion renders frames out of order and in parallel tabs, while Proton is a simulation with state. Every frame must therefore **re-simulate from frame 0**, with fixed steps and seeded randomness:
- **Fixed steps:** before relying on it, check how the installed version steps time. Open `node_modules/proton-engine` and look at `Proton.prototype.update` / `USE_CLOCK`. With the clock off, each `update()` advances a fixed step of about 1/60 s. Run `steps = Math.round(frame / fps * 60)` updates for a frame. Never turn the clock on.
- **Seeded randomness:** Proton uses `Math.random`. During the simulation, swap in a seeded generator (mulberry32 with a fixed seed), then put the real one back.
- **Draw only the final state:** clear the canvas, simulate to the frame, then draw. Use Proton's renderer on a canvas cleared before the last step, or draw the particles yourself from `emitter.particles` (`p.p.x`, `p.p.y`, `p.radius`, `p.alpha`, `p.color`).
- For speed in sequential renders, cache the last simulated frame in a module variable and step forward from it. Restart from 0 whenever the requested frame is earlier.

```tsx
import Proton from "proton-engine";
import { useCurrentFrame, useVideoConfig, AbsoluteFill } from "remotion";
import { useEffect, useRef } from "react";

const mulberry32 = (a: number) => () => { a |= 0; a = (a + 0x6d2b79f5) | 0; let t = Math.imul(a ^ (a >>> 15), 1 | a); t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t; return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };

function build(width: number, height: number) {
  const proton = new Proton();
  const e = new Proton.Emitter();
  e.rate = new Proton.Rate(new Proton.Span(4, 8), 0.05);
  e.addInitialize(new Proton.Mass(1));
  e.addInitialize(new Proton.Radius(1, 4));
  e.addInitialize(new Proton.Life(1.5, 3));
  e.addInitialize(new Proton.Velocity(new Proton.Span(1, 3), new Proton.Span(-25, 25), "polar"));
  e.addBehaviour(new Proton.Alpha(1, 0));
  e.addBehaviour(new Proton.Color("#ffd27a", "#ff7a2f"));
  e.addBehaviour(new Proton.Gravity(-1.5)); // embers rise
  e.p.x = width / 2; e.p.y = height;
  e.emit();
  proton.addEmitter(e);
  return { proton, e };
}

export const Embers: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps, width, height } = useVideoConfig();
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const real = Math.random;
    Math.random = mulberry32(7);
    try {
      const { proton, e } = build(width, height);
      const steps = Math.round((frame / fps) * 60);
      for (let i = 0; i < steps; i++) proton.update();
      const ctx = ref.current!.getContext("2d")!;
      ctx.clearRect(0, 0, width, height);
      ctx.globalCompositeOperation = "lighter";
      for (const p of e.particles) {
        ctx.globalAlpha = p.alpha;
        ctx.fillStyle = p.color ?? "#ffd27a";
        ctx.beginPath(); ctx.arc(p.p.x, p.p.y, p.radius * p.scale, 0, Math.PI * 2); ctx.fill();
      }
    } finally { Math.random = real; }
  }, [frame, fps, width, height]);
  return <AbsoluteFill><canvas ref={ref} width={width} height={height} /></AbsoluteFill>;
};
```
Check the field names (`color` / `rgb`, `scale`) against the installed version, and keep the background transparent: no fill behind the canvas.

## 1. Set up (once per video, free)
Create `$R` with `/remotion-create` if it doesn't exist, then `cd "$R" && npm i proton-engine`. Make the composition the same size and fps as the RustCut project.

## 2. Effects and their settings
| Effect | Emitter and behaviours |
|---|---|
| **Embers / sparks** | Bottom edge, upward polar velocity, Gravity negative, Alpha 1→0, warm Colors, `lighter` blending |
| **Rain** | A line emitter across the top (`Proton.LineZone`), fast downward velocity, thin streaks (draw lines along the velocity), cool blue-grey |
| **Snow / dust motes** | `RectZone` across the frame, slow fall, `RandomDrift`, Radius 1–3, Alpha 0.3–0.8 |
| **Confetti** | Bursts (`Proton.Rate` with a one-off count) from two corners, Gravity 3, `Rotate`, small rectangles in the palette |
| **Hearts / glitter** | A burst on a lyric word, drawn as sprite images (a local PNG via `staticFile`), Scale 1→0.3 |
| **Smoke / haze** | Few large soft particles (radial-gradient sprite), slow drift, Alpha 0→0.25→0 |
| **Beat bursts** | `e.emit("once")` at the beat frames from `beats.json` (export it as in `/threejs` step 2). Since every frame re-simulates, trigger bursts at the beat's step number inside the loop |

Match the colours to the video's `theme.txt`. Keep particles away from faces in close-ups: emit from the edges, or mask the centre.

## 3. Render and place
- **Render:** `npx remotion render <Id> "$D/<Title> - particles <name>.mov" --codec=prores --prores-profile=4444 --pixel-format=yuva444p10le --image-format=png --muted`.
- **Check the alpha:** `pix_fmt` must be `yuva444p10le`.
- **Place it** as in `/threejs` step 5:
  1. Back up the project.
  2. `import_media`, then `add_clip {media_id, start: T}`.
  3. `render_frame` to check, then `save_project`.
  4. Restore the dropped keys.
- **Long, even effects (rain or snow over a whole verse):** render about 10 s that loops cleanly (emit for longer than the particles live, and start the render after the warm-up). Then duplicate the clip along the track rather than rendering minutes of it.
