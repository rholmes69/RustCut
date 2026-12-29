---
version: 1
name: Navy Glass — Frame (video / frame layer)
description: >
  Dark navy radial ground, glass cards with a thin bright cyan edge and a soft blue glow,
  white Montserrat type, numbered tiles that fly in and settle, and a 3D Y-axis flip from a
  number to a label. Learned from the chapter cards of a YouTube tutorial (see "Source");
  only the grammar is copied — never the channel's name, face, logo, footage or titles.
unit: the frame — 1920×1080, 30 fps
principle: one cool accent (cyan) for structure · one warm highlight (amber) for "the thing that matters" · hard cuts between scenes

source:
  video: "https://www.youtube.com/watch?v=TMPUUyQC5aM (downloaded to RAG explainer/style-reference/style-ref.mp4, 1280×720)"
  graphics_at: "0:01–0:04 (1–9 tile grid fly-in), 0:26–0:29 (tile pushes to centre, flips to 'Grill Me')"
  rest_of_video: "screen recording of a dark chat app, webcam in a small box in a lower corner, hard cuts"
  first_used: "How RAG works - explainer v4 (navy glass style) (1080p).mp4"

colors:
  # measured = sampled from the reference frame at 1280×720; judged = chosen to fit
  bg-centre: "#10294A"        # measured ≈ rgb(15,40,64) at centre
  bg-mid: "#0A1D33"
  bg-edge: "#030C16"          # measured ≈ rgb(3,12,22) in the corners
  ground: "#0A1D30"           # flat fallback (backdrops, html background)
  glass-top: "#1D3A57"        # measured ≈ rgb(27,54,78) near the card top
  glass-bottom: "#0C2239"     # measured ≈ rgb(11,33,56) near the card bottom
  glass-hi-top: "#27507A"     # judged: active / emphasised card
  glass-hi-bottom: "#12304F"
  edge: "rgba(74,179,240,0.85)" # measured cyan edge ≈ #4AB3F0
  accent: "#4AB3F0"
  text: "#FFFFFF"
  text-card: "#E6F0FA"        # judged: body text on glass
  text-body: "#DCE8F4"
  text-soft: "#B9CDE0"
  numbers: "#7CC4F0"          # judged: mono numbers / data
  hot: "#FFC857"              # judged: warm highlight (the reference only has a yellow cursor dot)
  wrong: "#FF5A5F"            # judged: errors, stamps
  wrong-text: "#FF8A8D"

background: "radial-gradient(ellipse 75% 70% at 50% 45%, #10294a 0%, #0a1d33 50%, #030c16 100%)"

radii:
  tile: "14px"        # small tiles (200×76)
  card: "16px"        # content cards (500×280)
  panel: "20–22px"    # pages, chat windows, cabinets
  hero: "26px"        # title card
  # reference: ≈12px at 1280 wide → ≈18px at 1920

shadows:
  glow: "0 0 28px rgba(74,179,240,0.22), 0 18px 36px rgba(0,0,0,0.55)"
  glow-active: "0 0 30px rgba(74,179,240,0.55), 0 10px 22px rgba(0,0,0,0.5)"
  glow-hot: "0 0 30px rgba(255,200,87,0.3), 0 18px 36px rgba(0,0,0,0.55)"

typography:
  # Montserrat and JetBrains Mono are bundled in HyperFrames; Remotion loads them from Google Fonts.
  hero:      { fontFamily: "Montserrat", px: 200, weight: 800, color: "text" }
  title:     { fontFamily: "Montserrat", px: 48-60, weight: 700, color: "text" }
  tile-num:  { fontFamily: "Montserrat", px: 36, weight: 600, color: "text" }    # reference look
  tile-label:{ fontFamily: "Montserrat", px: 30, weight: 600, color: "text" }    # "Grill Me" look
  card-body: { fontFamily: "Montserrat", px: 30, weight: 500, lineHeight: 1.3, color: "text-card" }
  body:      { fontFamily: "Inter", px: 30-38, weight: 400, lineHeight: 1.3, color: "text-body" }
  data:      { fontFamily: "JetBrains Mono", px: 28, weight: 400, color: "numbers" }
  minimum: "28px at 1920 wide"

components:
  glass-card:
    background: "linear-gradient(180deg, {colors.glass-top} 0%, {colors.glass-bottom} 100%)"
    border: "2px solid {colors.edge}"
    rounded: "{radii.card}"
    shadow: "{shadows.glow}"
  glass-card-active:
    background: "linear-gradient(180deg, {colors.glass-hi-top} 0%, {colors.glass-hi-bottom} 100%)"
    border: "2px solid {colors.accent}"
    shadow: "{shadows.glow-active}"
    scale: 1.08
  glass-card-done:
    border: "2px solid rgba(74,179,240,0.35)"
    opacity: 0.75
  highlight-card:
    border: "3px solid {colors.hot}"
    shadow: "{shadows.glow-hot}"
    description: "The question, the retrieved answer, the source: what the viewer should follow."
  step-tile:
    size: "200×76, gap 14, top 26"
    description: "Numbered tile; front face = number, back face = label. A row of them is a progress tracker."
  chat-window:
    head: "rgba(255,255,255,0.04) fill, 1px rgba(74,179,240,0.3) divider, glowing cyan status dot"
    user-bubble: "#16395C fill, 2px cyan edge"
    bot-bubble: "#22364B fill, 2px rgba(255,255,255,0.08) edge"
  bars-and-links:
    solid: "6px {colors.accent} with 0 0 14px cyan glow"
    dashed: "rgba(185,205,224,0.55) idle · rgba(74,179,240,0.75) cut lines · {colors.hot} search path"
  presenter-box:
    description: "Square webcam/presenter box: 3px cyan ring + cyan glow + dark drop shadow, radius 20."

motion:
  cuts: "Hard cuts between scenes (reference). Inside a scene, things move; scenes don't dissolve."
  fly-in-grid:
    what: "Tiles start 70–160 px off their slot (varied directions), scale 0.85, opacity 0, and settle."
    gsap: 'fromTo(tile, {x:dx, y:dy, scale:0.85, opacity:0}, {x:0, y:0, scale:1, opacity:1, duration:0.5, ease:"power3.out"}, start + i*0.08)'
    reference: "1–9 grid builds in ≈1.5 s; ≈0.12 s stagger; later tiles still settling as the grid completes"
    note: "Bring tiles in from the side that is empty — never fly them through other content."
  push-to-centre:
    what: "One tile grows and moves to the centre, as if the camera leans in."
    gsap: 'fromTo(card, {scale:0.55, opacity:0}, {scale:1, opacity:1, duration:0.45, ease:"power3.out"})'
  flip-reveal:
    what: "Y-axis card flip: number (or ?) → label. Swap the faces at 90°, edge-on."
    gsap: |
      to(face, {rotationY:90, transformPerspective:700, duration:0.18, ease:"power2.in"}, t - 0.18)
      set(front, {opacity:0}, t); set(back, {opacity:1}, t)
      fromTo(face, {rotationY:-90}, {rotationY:0, transformPerspective:700, duration:0.24, ease:"power2.out", immediateRender:false}, t)
    timing: "Land the swap (t) on the spoken word."
    reference: "edge-on frame ≈ 2.77 s after the tile settles; whole flip ≈ 0.4 s"
  active-state: "On a step change: previous → done (0.3 s), current → active (scale 1.08 + bright edge + glow)."
  exits: "Row lifts y −140 with opacity 0, 0.35 s power2.in, 0.04 s stagger."
  camera-push: "Scale ≤ 1.08 so pushed panels keep clear of fixed rows."

dont:
  - "No light/paper backgrounds, no white cards."
  - "No second cool accent; cyan is the only edge colour. Warm amber only for the one thing to follow."
  - "No textures or grain on the ground; the radial gradient is the whole background."
  - "Don't copy the source's logo, face, webcam footage, screen recordings or titles."
---

# Navy Glass

The look of a tech tutorial's chapter cards: everything sits on one dark-navy radial ground, and
every object is a rounded glass card with a fine cyan edge that glows a little. Text is white
Montserrat. Motion is short and mechanical: tiles fly in and settle, one pushes forward, and cards
flip on their Y axis to reveal a label.

## How v4 of the RAG explainer used it

| Scene | Navy Glass treatment |
|---|---|
| Hook (0–7.8 s) | Chat window as a glass panel over her shot; the wrong "30 days" in red; WRONG stamp glows red |
| Step row (14.4–46 s) | `compositions/steps.html`: six step tiles fly in, each flips number → name on its word (Chunk 15.55, Embed 20.5, Store 24.25, Retrieve 31.15, Augment 37.25, Generate 40.65) |
| Desk (7–40 s) | Policy page, AI chip, chunk cards, cabinet and prompt board as glass; question and retrieved chunks in amber |
| Embedding insert (19.4–24.3 s) | Remotion `EmbedV4` (`Embed` with `dark: true`), rendered to `assets/embed-insert.webm` |
| Answer (39.7–46 s) | Glass chat, "14 days" and the source tag in amber |
| Close (45.9–53.4 s) | Navy panel; glass card pushes in with "?" and flips to "RAG" on the word; initials in amber |
| Her square | Cyan ring + glow instead of a white frame |

Layout changes the step row needed: policy page, cabinet and prompt board moved down (tops 130),
cabinet push reduced to scale 1.08, tiles start at x 430 so they clear her square (x 40–380).

## Reusing it

Copy this file to another HyperFrames project's root as `design.md`; HyperFrames reads it as the
project's design spec. The CSS variables v4 uses are in `index.html` `:root`, and `steps.html` is
the tile-row component to copy.
