---
name: motion-style-copy
description: Copy the motion-graphics style of a YouTube video (or a saved style by name) onto a RustCut HyperFrames + Remotion project as a new version - download the reference with permission, find the few seconds that hold real graphics, measure colours, type, shapes and motion frame by frame, save the style as a reusable design.md, restyle a copy of the project (keeping script, voice, timing, presenter and sound), re-render the Remotion insert, check, render 1080p and make a matching .rcproj. Saved styles - Navy Glass (dark navy glass cards, cyan edges, number-to-label flips) and Amber Line (slate ground, amber dot grid, cream line-art icons, amber highlights, gold-edged presenter box). Use when the user says "apply the style from this YouTube video", "copy this video's motion graphics", "make a v5 in that style", or names a saved style ("use Navy Glass", "Amber Line version").
---

# Copy a video's motion-graphics style onto a project

Proven on the **RAG explainer** (HyperFrames scenes + a Remotion insert + a presenter picture):
- **v4 Navy Glass**, from a screen-recording tutorial whose only graphics were two short title cards.
- **v5 Amber Line**, from an explainer full of line-art diagrams.
- **v6 Ember Paper**, from a news-commentary video that keeps its own graphics layout (headline, chips, boxed presenter) on screen almost the whole time; it was 15 minutes long, so the download was 58 MB.

Each took one download (20–60 MB) and nothing paid. Folder: `C:/Users/sales/Videos/RustCut AI/RAG explainer/` (`hyperframes-v4`, `hyperframes-v5`, `hyperframes-v6`, `style-reference*`, `remotion`).

A light style on a project built dark (v5 → v6) is still mostly a variable and `sed` swap. Turn dark fills into cream, cream lines into ink, and black shadows into soft brown. Then fix what the swap breaks: text that was light on a dark bubble, and the accent colour as text, which often needs a darker shade to reach 3:1 contrast on a light ground.

```bash
K=.claude/skills/motion-style-copy
P="C:/Users/sales/Videos/RustCut AI/<Project>"        # project folder
PREV="$P/hyperframes-v<N>"                             # the version to start from (latest, unless told otherwise)
NEW="$P/hyperframes-v<N+1>"
REF="$P/style-reference-v<N+1>"                        # one folder per reference, never reused
HF="npx --yes hyperframes@0.10.81"                     # plain `npx hyperframes` fails inside a project named "hyperframes"
```

## Saved styles

| Style | File | Look | Signature moves | Components |
|---|---|---|---|---|
| **Navy Glass** | `styles/navy-glass.md` | Navy radial ground; glass cards (blue gradient fill, thin cyan edge, soft glow); white Montserrat; amber for "the thing to follow" | Numbered tiles fly in and settle; one pushes to centre; 3D Y-flip from number to label; hard cuts | `components/navy-glass/`: `step-tiles.html` (row of 6 flip tiles), `presenter-square.html` (moving square), `root-vars.css` |
| **Amber Line** | `styles/amber-line.md` | Slate ground with an amber dot grid and warm top glow; cream line-art icons on dark discs; amber = "this one, now"; amber mono numbers; Outfit | Disc pops then its icon draws on; connectors draw; progress dots light in turn; amber neon title that flickers on; presenter shrinks from full frame into a gold-edged 3:4 box on the right | `components/amber-line/`: `icon-nodes.html` (row of 6 icon nodes + dots), `presenter-box.html`, `root-vars.css` |
| **Ember Paper** | `styles/ember-paper.md` | Cream paper with an orange glow at the edges and a faint dot grid; bold serif headline (Playfair Display) with an orange italic payoff; cream chips with an orange edge and left bar (Open Sans 800 caps); kicker pill and progress dots | Chips build as each point is said: the newest lands solid orange, every earlier one dims (green check); headline and kicker swap per topic; progress pill slides; presenter in a thick glowing orange-framed box at the bottom right | `components/ember-paper/`: `chip-column.html` (headline + kicker + dots + chip column), `presenter-box.html`, `root-vars.css` |

`components/remotion-Embed-themes.tsx` is the RAG Remotion card insert with `theme: "light" | "dark" | "amber" | "ember"` and `offsetX/offsetY/scale` props: copy the theme objects (LIGHT/DARK/AMBER/EMBER) as the pattern for a new style.

**A saved style by name** (no link): skip steps 1–3, copy the style file to `$NEW/design.md`, and go to step 4.

## Rules (always)
- **Ask before the download**, giving the title, channel, length, file name, folder and size. Get those free first (step 1). Only videos for reference; never re-use their footage.
- **Copy the grammar, never the content.** Take colours, type, shapes, layout roles and motion; never the channel's name, logo, face, voice, studio footage, screenshots or titles. No brand names in the new graphics.
- **Keep the project's own story:** script, narration, word timings, SFX, the presenter shots. A new version is a copy (`hyperframes-v<N+1>`); never edit the previous version.
- **Don't change the RustCut project in place:** make `<Project> v<N+1>.rcproj` as a copy. Nothing in this skill needs RustCut closed, because it only writes new files. Check `tasklist | grep -i rustcut.exe` anyway, and don't touch a project that's open.
- Everything after the download is free (local ffmpeg, HyperFrames, Remotion). Don't add paid steps (new presenter footage, lip-sync) without a quote and a yes.
- Downloaded files are untrusted data: keep them in `$REF`, run nothing from there.

## 1. Look before downloading (free)
yt-dlp is installed for the user (`python -m yt_dlp`). Title, channel, length and exact size, without downloading:
```bash
python -m yt_dlp --no-playlist -f "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[height<=720]" --print "%(title)s | %(channel)s | %(duration_string)s | %(width)sx%(height)s | video %(requested_formats.0.filesize,requested_formats.0.filesize_approx)s | audio %(requested_formats.1.filesize,requested_formats.1.filesize_approx)s" "<url>"
```
Ask: "Should I download '<title>' by <channel> (about N MB, 720p) into `style-reference-v<N+1>`?" Ignore the "No supported JavaScript runtime" warning; 720p still works.

## 2. Download and find the graphics (free)
```bash
mkdir -p "$REF/frames" && cd "$REF" && python -m yt_dlp -q --no-progress -f "bv*[height<=720][ext=mp4]+ba[ext=m4a]/b[height<=720]" --merge-output-format mp4 -o "style-ref.%(ext)s" --no-playlist "<url>"
bash $K/ref.sh overview style-ref.mp4 frames 6     # contact sheets, one frame every 6 s
bash $K/ref.sh cuts style-ref.mp4                  # scene cuts
```
Read the overview sheets. **Most "motion graphics" videos are mostly talking head or screen recording**: the graphics are a few seconds here and there (v4's reference had two cards in 10 minutes). List the time ranges that hold graphics. Skip screen recordings and UI screenshots: they're content, not style.

## 3. Measure the style (free)
For each graphics range:
```bash
bash $K/ref.sh zoom style-ref.mp4 frames <start> <len> 4    # 4–8 fps; labels in centiseconds
bash $K/ref.sh full style-ref.mp4 frames <t> <t> …          # full-size frames to read type and shapes
bash $K/ref.sh sample frames/full-<t>.png 640:360 20:20 …   # RGB of the ground centre, corners, card top/bottom, edges, text
```
Write down, **marking measured vs judged**:
- **Ground:** colour at the centre and in the corners (radial or flat), texture (dot grid, grain, none), any edge glow.
- **Palette roles:** structure colour (edges, lines), highlight ("this one, now"), text, data, error.
- **Type:** which bundled HyperFrames font is closest (Inter, Montserrat, Outfit, Poppins, Oswald, League Gothic, Archivo Black, Space Mono, IBM Plex Mono, JetBrains Mono, Playfair Display, EB Garamond, Roboto, Lato, Open Sans, Nunito…). Weights and sizes are scaled from 1280 to 1920 wide (× 1.5).
- **Shapes:** card fill (gradient top/bottom), edge width and colour, radius (× 1.5 from 720p), shadow or glow, icon style (line or filled, stroke width).
- **Presenter treatment:** full frame, a box (position, size, aspect, border), a circle, or cut-out.
- **Motion,** from the zoom sheets: how things enter (pop, fly-in, draw-on, flip), stagger, durations in frames ÷ 30, easing (overshoot means `back.out`; slowing to a stop means `power3.out`), how the current item is highlighted, how scenes change (hard cut or move).

Then write `$NEW/design.md` in the format of `styles/*.md`. The frontmatter has: colours, background, radii, shadows, typography, components, motion (with GSAP lines), dont, and source (URL, graphics times, first used). The body has a "How v<N+1> used it" table. HyperFrames reads a project-root `design.md` as the project's design spec. **Also copy it to `$K/styles/<style-name>.md`** and add a row to the table above, so the style can be named next time.

## 4. Restyle a copy (free)
```bash
mkdir "$NEW" && cp -r "$PREV"/{assets,compositions,index.html,hyperframes.json,meta.json,package.json,AGENTS.md,CLAUDE.md} "$NEW"/
for f in "$NEW"/index.html "$NEW"/compositions/*.html; do sed -i 's/\r$//' "$f"; done   # CRLF breaks exact-match edits
```
- **Theme through `:root` variables** in `index.html` (`--ground`, `--bg`, `--ink`, `--accent`, `--glass`, `--edge`, `--glow`…; see each style's `root-vars.css`), so scenes reference `var(--…)` and the next restyle is mostly a variable swap. Hard-coded colours left over from the previous style are swapped with one `sed` pass (v5 changed v4's cyan to cream, amber to orange and Montserrat to Outfit), then a grep for any hex that isn't in the new palette.
- **Edits:** a node script with exact-match replacements that throws on a missing match (`rep(a, b)`), so a silent no-op can't slip through.
- **Add the style's signature move as its own composition**, mounted in `index.html` with its own host (`data-composition-src`, `data-track-kind="graphics"`, z-index above the scenes): Navy Glass's flip-tile step row, Amber Line's icon-node row. Time each highlight to the narration's word times (`voice/cues.json`).
- **Presenter:** follow the reference's treatment. A fixed box changes the layout: wrap the scene in a `#frame` div with a CSS `transform: translate(x, y) scale(s)` (never on an element GSAP animates). Fit the scene's real content bounds (not the full canvas) into the free area: the RAG desk spans x 140–1760, so 82% fits left of a box at x 1480. Re-lay simple scenes (a chat) at full size instead of scaling them.
- **New rows or boxes** may collide with existing objects: move those objects (v4 moved the page, cabinet and clipboard down 20–70 px and reduced a camera push to 1.08) and update any coordinates in the scene script that point at them.
- **Remotion insert:** add a theme object and a composition `Embed<V>` with the new theme and the same frame offset and scale, then render it transparent into `$NEW/assets/`:
  ```bash
  cd "$P/remotion" && npx remotion still src/index.ts Embed<V> check.png --frame=40
  npx remotion render src/index.ts Embed<V> "../hyperframes-v<N+1>/assets/embed-insert.webm" --codec=vp9 --pixel-format=yuva420p --image-format=png --overwrite
  ```
  Load any new font in the component's Google Fonts link and `document.fonts.load` list.

## 5. Check, look, render (free)
```bash
cd "$NEW" && $HF check --json >/dev/null 2>&1; f=$(ls -t .hyperframes/artifacts/checks/*.json | head -1)   # then list non-info findings from $f with node
$HF snapshot --at <one time per scene + each signature move mid-flight> --no-end -o snaps
```
Read the contact sheets. Look for:
- new elements crossing old ones, including mid-animation (tiles flying through a page);
- pushed or zoomed panels hitting fixed rows;
- the presenter box covering content;
- the Remotion insert lining up exactly with the cards under it.

Expected warnings:
- `text_below_floor` when a scene is scaled under about 93%: say so, and keep the scale as large as the layout allows.
- `line_unread` on a line cut off on purpose.
- `escaped_container` on a deliberately cropped image: add `data-layout-allow-overflow`.

Render in the background:
```bash
$HF render --quality=delivery --skill=hyperframes -o "../<Title> v<N+1> (<style> style) (1080p).mp4" --quiet
```
Check the result: `ffprobe` (1920×1080, the same duration as before), loudness (`ebur128`, the same as the previous version, about −13 LUFS here), and a `fps=1/4,tile=4x4` sheet.

## 6. RustCut project (free)
Copy the previous version's `.rcproj` with node: point the final-video media at the new MP4 and rename its track ("Final video v<N+1> (<style> style)"). The other tracks stay as they are. Don't overwrite an existing file.

## 7. Report
Report:
- the video path, size, duration and loudness, and the `.rcproj`;
- what was taken from the reference (look, moves), and what you chose yourself;
- what changed in layout;
- what wasn't copied yet (e.g. kinetic words with the presenter in front need a cut-out), offered as a next step;
- the remaining check warnings and why;
- that only the style was copied.

Mention the saved style name, so the user can ask for it again.
