---
version: 1
name: Amber Line — Frame (video / frame layer)
description: >
  Warm-on-dark tech explainer. Deep navy-slate ground with a faint amber dot grid and a warm
  glow along the top edge; thin cream line-art icons on dark discs and in rounded outline boxes;
  the thing being talked about turns amber; amber monospace for data; glowing amber progress dots;
  a gold-edged 3:4 presenter box on the right while graphics fill the left. Learned from a YouTube
  AI-tutorial explainer (see "Source"); only the grammar is copied — never the channel's name,
  face, logo, studio footage or titles.
unit: the frame — 1920×1080, 30 fps
principle: cream is structure · amber is "this one, now" · presenter boxed right, graphics left · hard cuts to full-frame talking head between graphic beats

source:
  video: "https://www.youtube.com/watch?v=vtEMMdJ3xIk (downloaded to RAG explainer/style-reference-v5/style-ref.mp4, 1280×720)"
  graphics_at: "0:12–0:30 (script card → icon list, kinetic 'No coding'), 0:48–1:16 (Agent: Brain/Memory/Tools/Goal), 3:40–4:10 (skill cards, progress dots), 4:24 ('Three steps' neon box), 4:30+ network of icon nodes"
  first_used: "How RAG works - explainer v5 (amber line style) (1080p).mp4"

colors:
  # measured = sampled from the reference at 1280×720; judged = chosen to fit
  bg-centre: "#1A2A40"      # measured ≈ rgb(21,34,55) left of centre
  bg-mid: "#0F1A2A"         # measured ≈ rgb(13,25,40)
  bg-edge: "#04060B"        # measured ≈ rgb(3,4,9) corners
  ground: "#0B121D"
  dot-grid: "rgba(245,166,91,0.32), 1.3px dots every 60px"   # measured: amber dots ≈ every 40px at 1280
  top-glow: "rgba(245,166,91,0.16) fading to 0 by 9% of the height"
  line: "#F3E6D0"           # measured: cream icon strokes and labels
  line-dim: "rgba(243,230,208,0.28–0.42)"  # connectors, card edges
  amber: "#F5A65B"          # measured: active icon/label, 'prep', 'No'
  amber-light: "#FFD9A8"    # judged: top of the neon gradient
  amber-deep: "#D9782F"     # judged: bottom of the neon gradient
  gold-edge: "#D9A15E"      # measured-ish: presenter box border
  card-top: "#1B2534"
  card-bottom: "#111A27"
  disc-top: "#1D2838"
  disc-bottom: "#121B29"
  text-soft: "#B8AD9C"
  wrong: "#FF6A4D"

background: "linear-gradient(180deg, rgba(245,166,91,0.16) 0%, rgba(245,166,91,0) 9%), radial-gradient(circle, rgba(245,166,91,0.32) 1.3px, transparent 1.8px) 0 0/60px 60px, radial-gradient(ellipse 70% 65% at 42% 48%, #1a2a40 0%, #0f1a2a 45%, #04060b 100%)"

typography:
  # Outfit and JetBrains Mono are bundled in HyperFrames; Remotion loads Outfit from Google Fonts.
  title:     { fontFamily: "Outfit", weight: 700, color: "line" }          # 'Agent', 'Three steps'
  label:     { fontFamily: "Outfit", px: 28, weight: 600, color: "line" }  # icon captions; amber when active
  body:      { fontFamily: "Outfit", px: 30-38, weight: 500, color: "line" }
  data:      { fontFamily: "JetBrains Mono", px: 28, weight: 400, color: "amber" }   # reference 'prep'
  kinetic:   { fontFamily: "Outfit", px: "≈260 (fills the width)", weight: 700, note: "first word amber, rest cream, over the full-frame presenter" }
  minimum: "28px at 1920 wide"

components:
  presenter-box:
    size: "390×520 (3:4) at x 1480, y 270 — reference ≈ 545×726 at x 1297, y 177"
    border: "3px solid {colors.gold-edge}, radius 14"
    shadow: "0 -6px 26px rgba(245,166,91,0.35) (warm top), 0 22px 44px rgba(0,0,0,0.65)"
    inner: "amber light gradient over the top 90px"
  icon-node:
    disc: "84px circle, {colors.disc-top}→{colors.disc-bottom}, 2px rgba(243,230,208,0.3) edge"
    icon: "44px line art, stroke 2.6, round caps, currentColor (cream → amber when active)"
    label: "{typography.label} under the disc"
  connector: "2px line rgba(243,230,208,0.28); with 3 small dots (12px) that light amber with a glow"
  outline-box: "transparent fill, 1.5–2px cream edge, radius 14–18 — groups icons ('Agent' box)"
  card: "{colors.card-top}→{colors.card-bottom}, 2px rgba(243,230,208,0.42) edge, radius 16, dark drop shadow"
  highlight-card: "3px amber edge + amber glow"
  neon-title: "dark translucent box, 3px amber edge, outer + inner amber glow; text in an amber gradient (#FFD9A8→#F5A65B→#D9782F) with drop-shadow glow"

motion:
  cuts: "Hard cuts between the full-frame talking head and the boxed graphic scenes."
  presenter-shrink: "Full-frame presenter shrinks into the right-hand box (0.7 s power3.inOut, clip-path crop of the same frame)."
  build-in: |
    Each item: dark disc pops (scale 0.6→1, back.out(1.7), 0.3 s) → its icon strokes draw on
    (pathLength=1, stroke-dashoffset 1→0, 0.45 s) → label rises (y 10→0) → connector draws (scaleX 0→1).
    Stagger ≈ 0.12 s. Reference: Brain, Memory, Tools, Goal each appear on their word, ≈1 s apart.
  highlight: "The item on the spoken word turns amber (icon + label + disc edge, 0.3 s) with a small 1.12 pulse; the previous one returns to cream."
  progress-dots: "Dots on the connector light amber one after another (0.1 s stagger) just before the next step activates."
  neon-on: "Box fades in fast (0.1 s) with a 0.92→1 push, then flickers: 0.45 → 1 → 0.7 → 1 over ≈0.3 s."
  exits: "Row lifts y −160 with opacity 0, 0.35 s power2.in, 0.04 s stagger."

dont:
  - "No colour other than cream, amber and the slate ground (plus red for 'wrong')."
  - "No filled icons; line art only."
  - "Don't put graphics over the presenter box; keep it fixed while graphics play."
  - "Don't copy the source's logo, face, studio footage or titles."
---

# Amber Line

A warm-on-dark explainer look: a deep slate studio-like ground with a faint amber dot grid, cream
line-art icons that draw themselves on, and amber for whatever is being said right now. The presenter
cuts between full frame and a gold-edged portrait box on the right while diagrams build on the left.

## How v5 of the RAG explainer used it

| Scene | Amber Line treatment |
|---|---|
| Hook (0–7.8 s) | Full-frame presenter with a slate chat panel; WRONG as a red neon box; at 7.0 the chat drops away and she shrinks into the portrait box |
| Her box (7–46.7 s) | `compositions/pip.html`: fixed 390×520 at (1480, 270), gold edge, warm top light |
| Node row (14.4–46 s) | `compositions/nodes.html`: Chunk, Embed, Store, Retrieve, Augment, Generate as line-art nodes; each turns amber on its word, the dots before it light up |
| Desk (7–40 s) | v4's scene, recoloured (slate cards, cream edges, amber highlights and numbers) and framed at 82%: `translate(-55px, 78px) scale(0.82)` → x 60–1389 |
| Embedding insert | Remotion `EmbedV5` (`theme: "amber"`, same offset and scale) |
| Answer (39.7–46 s) | Chat re-laid full size at (60, 190), 1360×840 |
| Close (45.9–53.4 s) | Slate panel with the dot grid; "RAG" in an amber neon box that flickers on; initials in amber |

Not used yet from the reference: the full-width kinetic words over the presenter ("No coding",
with the presenter in front of the letters — needs a person cut-out), and the network of icon nodes.

## Reusing it

Copy this file to another HyperFrames project's root as `design.md`. The CSS variables are in
`index.html` `:root`; `nodes.html` (icon-node row with progress dots) and `pip.html` (presenter box)
are the components to copy.
