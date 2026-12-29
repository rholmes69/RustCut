---
version: 1
name: Ember Paper — Frame (video / frame layer)
description: >
  Bright, warm news-explainer look. Cream paper ground with a faint dot grid and an orange glow
  rising from the edges (strongest bottom-left); a bold serif headline whose second phrase is an
  orange italic; cream chips with an orange edge and left bar that build up as each point is said,
  the newest one solid orange and the earlier ones dimmed; a kicker pill top-left and progress dots
  top-right; the presenter in a rounded box with a thick glowing orange frame at the bottom right.
  Learned from a YouTube news-commentary video (see "Source"); only the grammar is copied, never
  the channel's name, face, logo, footage, screenshots or titles.
unit: the frame — 1920×1080, 30 fps
principle: cream is paper · orange is "this one, now" · serif says the point, chips list it · presenter boxed bottom-right, everything else on the left and top

source:
  video: "https://www.youtube.com/watch?v=VHcSOye38E0 (downloaded to RAG explainer/style-reference-v6/style-ref.mp4, 1280×720)"
  graphics_at: "0:08–12:40 almost throughout (headline + chip stacks, document cards with side chips, small 3D props); 12:48 on is channel branding (ignored)"
  first_used: "How RAG works - explainer v6 (ember paper style) (1080p).mp4"

colors:
  # measured = sampled from the reference at 1280×720; judged = chosen to fit
  ground: "#F4E9DA"          # measured centre rgb(244,233,218)
  edge-glow: "#FC7524"       # measured bottom-left corner rgb(252,117,36)
  edge-mid: "#F8B98A"        # measured left/top/right edges ≈ rgb(248,180,137)–rgb(250,185,128)
  edge-bottom-right: "#F4D3B8"  # measured ≈ rgb(244,215,191)
  dot-grid: "rgba(43,31,21,0.11), 1.3px dots every 24px"   # judged from the reference's faint grid
  ink: "#2B1F15"             # measured headline rgb(43,31,21)
  orange: "#FF5D00"          # measured italic phrase, chip edges, presenter frame, current dot rgb(255,93,0)
  orange-text: "#DB4C00"     # judged: italic phrase on cream, darkened for 3:1 contrast
  orange-fill: "#EF5600"     # judged: solid "now" chip under white text (3.5:1)
  orange-done-dot: "#FE9F4E" # measured passed progress dot rgb(254,159,78)
  dot-future: "#DDCFB6"      # measured rgb(221,207,182)
  chip: "#FFFCF4"            # measured chip fill rgb(255,252,244)
  dim-chip: "#787677"        # measured grey past chip rgb(120,118,119) — v6 dims with opacity 0.5 instead
  navy-chip: "#1F2633"       # judged from the dark chips
  green: "#2B875A"           # measured check circle rgb(43,135,90)
  red: "#D6342A"             # judged: the cross on a 'wrong' chip
  soft: "#7A6A5A"

background: "radial-gradient(ellipse 72% 70% at 56% 44%, #f4e9da 0%, #f4e9da 52%, rgba(244,233,218,0) 100%), radial-gradient(ellipse 48% 58% at 0% 100%, #fc7524 0%, rgba(252,117,36,0) 100%), linear-gradient(180deg, #f7c6a0 0%, #f8b98a 50%, #f4d3b8 100%); dot grid on top at 24px"

typography:
  # Playfair Display and Open Sans are bundled in HyperFrames; Remotion loads them from Google Fonts.
  headline:  { fontFamily: "Playfair Display", px: 76, weight: 700, color: "ink", note: "second phrase <em> italic in orange-text" }
  kicker:    { fontFamily: "Open Sans", px: 22, weight: 800, uppercase: true, color: "ink", note: "in an orange-outlined pill with an orange dot" }
  chip:      { fontFamily: "Open Sans", px: 25, weight: 800, uppercase: true, color: "ink (white on the orange 'now' chip)" }
  body:      { fontFamily: "Open Sans", px: 30, weight: 500, color: "ink" }
  data:      { fontFamily: "JetBrains Mono", px: 28, color: "orange-text" }
  title:     { fontFamily: "Playfair Display", weight: 700, italic: true, color: "orange", note: "the close's 'RAG'" }
  minimum: "28px at 1920 wide (kicker and chips sit under it, as in the reference)"

components:
  presenter-box:
    size: "353×402 at x 1515, y 648 — reference ≈ 233×268 at x 1012, y 432 (720p)"
    border: "7px solid {colors.orange}, radius 22"
    shadow: "0 0 28px rgba(255,93,0,0.5), 0 14px 30px rgba(140,70,20,0.2)"
  kicker-pill: "height 46, radius 23, 2.5px orange outline, cream fill, 10px orange dot, uppercase label; top-left (60, 30)"
  headline: "top-left (58, 88), one line, 'Statement. *Orange italic payoff.*'"
  progress-dots: "13px dots 24px apart, right-aligned to x 1868, y 47; future {dot-future}, passed {orange-done-dot}, current = 34×13 orange pill that slides along"
  chip: "353×58 (column) or wider in a 2-column grid; {colors.chip}, 2px orange edge, radius 12, 5×32 orange bar at the left, soft brown shadow"
  chip-now: "solid {colors.orange-fill}, white text, white bar"
  chip-done: "opacity 0.5; bar swaps for a 26px green check circle and the text shifts right 16px"
  chip-navy: "{colors.navy-chip} fill, white text, red cross circle — 'wrong' or 'the problem'"
  card: "cream gradient #FFFDF8→#FBF3E7, 2px orange edge at 0.75, radius 16, soft brown shadow"
  dark-chip-on-card: "user chat bubble = navy with white text"

motion:
  cuts: "Hard cuts; the frame mostly stays in the graphics layout with the presenter boxed."
  chip-enter: "Fade + rise y 12→0, 0.25 s power3.out (reference: about 0.2 s, no overshoot)."
  build: "Chips stack in reading order as each point is said; when a new chip lands, every earlier chip dims in the same 0.2 s."
  now: "The newest chip is solid orange with white text; on the next one it returns to cream and dims (v6 adds a green check)."
  headline-swap: "Old kicker + headline lift y −10 and fade (0.2 s power2.in); new ones rise y 18→0 (0.35 s power3.out). One headline per topic."
  progress: "Current-step pill slides to the next dot (0.3 s power3.inOut); the passed dot turns light orange."
  exits: "Chips lift y −12 and fade, 0.25 s power2.in, 0.04 s stagger."

dont:
  - "No colours beyond cream, ink, orange, plus green for done, navy for 'wrong', red for its cross."
  - "No glow or neon on text; the only glow is the presenter frame's."
  - "Don't put graphics over the presenter box."
  - "Don't copy the source's name, logo, face, footage, screenshots, props or titles."
---

# Ember Paper

A bright, warm explainer look: cream paper with orange heat at the edges, one bold serif headline per
idea with its payoff phrase in orange italic, and a stack of chips that build as the points are said.
The newest chip is solid orange, the rest step back. The presenter stays in an orange-framed box at
the bottom right.

## How v6 of the RAG explainer used it

| Scene | Ember Paper treatment |
|---|---|
| Hook (0–7.8 s) | Full-frame presenter with a cream chat panel (navy user bubble); WRONG stamp on cream |
| Her box (7–46.7 s) | `compositions/pip.html`: 353×402 at (1515, 648), 7px orange frame with glow; she shrinks into it at 7.0 |
| Headline, kicker, dots, chips (7–46 s) | `compositions/chips.html`: "The real policy: *fourteen days.*" with 4 problem chips (cream, navy 'never read it', orange 'closed-book exam', orange 'give it the book'), then a headline per step and the six step chips in the column above her box, each orange on its word, earlier ones dimmed with a green check |
| Desk (7–40 s) | v5's scene recoloured to cream cards with orange edges, framed at 86%: `translate(-60px, 92px) scale(0.86)` → x 60–1454, y 204–986 |
| Embedding insert | Remotion `EmbedV6` (`theme: "ember"`, same offset and scale) |
| Answer (39.7–46 s) | Chat full size at (60, 190) under the headline |
| Close (45.9–53.4 s) | Cream paper panel; "RAG" in orange Playfair italic in a cream chip with an orange edge and bar; expansion in Playfair with orange italic initials |

Not used yet from the reference: the document card with a highlighted passage and side chips (a
natural fit for the policy page), the 2-column chip grid, and the small 3D props (vinyl, megaphone).

## Reusing it

Copy this file to another HyperFrames project's root as `design.md`. The CSS variables are in
`index.html` `:root`; `chips.html` (headline + kicker + dots + chip column) and `pip.html`
(presenter box) are the components to copy.
