---
name: camera-moves
description: Pick and write cinematic camera moves for AI music-video shots, such as arc or orbit, dolly in or out, dolly zoom, trucking, crash zoom, whip pan, camera roll, FPV drone fly-through, pass-through, super zoom, lazy-susan turn, bullet time, snorricam, wandering shot, worm's-eye and bird's-eye angles, rack focus and split diopter, plus a cinematography reference (shot sizes, camera heights, pan/tilt/track/dolly/pedestal/roll, lenses and distances, aspect ratios, colour temperature, lighting ratios, diffusion filters, composition) for writing shot descriptions. For each move: how to compose the still, the motion-prompt wording for the image-to-video stage, whether it keeps faces steady, and where it suits a song. Use when writing or fixing a shot's motion (MV_MOTION, MV_MOTION_N, the Reshoot dialog, broll.json), or when the user names a camera move.
---

# Camera moves for music-video shots

Every animated shot is **a still plus a motion prompt**. The still fixes the framing; the motion prompt is the camera move and the action. This skill is the vocabulary: which move, how to set up the still for it, and the exact wording that video models (grok-imagine, Wan, Kling, Hailuo, Seedance) follow well.

## Rules for any move
- **Prompt shape and locks:** `/video-motion-prompts` picks the prompt shape (one move, timestamped beats, a cut inside the clip, a short image-to-video prompt, start and end frames); `/video-prompt-anchors` keeps details and positions the same and keeps unwanted things and sounds out.
- **One move per shot, said plainly.** State the move, its speed, where it starts and where it ends ("a slow push-in from waist-up to a close-up of her face"), then the action. Stacked moves ("orbit while zooming while tilting") come out as mush.
- **End every motion prompt with:** "One continuous shot, no cuts." For a lead's face, add: "Her face, skin tone and features stay exactly the same throughout."
- **The still must already show the start of the move**: the starting framing, and room for where the camera goes. A push-in starts wide enough; an orbit needs the background the camera will reveal.
- **Fast moves lose likeness.** Whip pans, camera rolls, FPV and snorricam distort faces. Use them on shots where the face is small, turned away or absent, or keep them to 4 s.
- **Match the song.** Slow R&B: slow, smooth, continuous moves and slow motion. Hype or trap: crash zooms, whips and rolls on the beat. Read the BPM from `prepare` and say "in slow motion" on slow songs.
- **Write the moves into the shot list per section:** steady and intimate in verses, wider and moving in choruses, one signature move for the climax.
- **Use real cinematography terms in the still's description too:** shot size (MCU, cowboy, full shot), lens (85mm for faces), camera height, the light's colour temperature and contrast ratio, and one filter word (Black Pro-Mist, Glimmerglass). The terms, tables and an example are in [cinematography-reference.md](cinematography-reference.md), drawn from Luke Bosshard's cinematography cheat sheet (a local copy, not in git, at `docs/guides/cheatsheet_07.pdf`). Keep the lead's face at MCU or closer for likeness and lip-sync.

## The moves

### Steady (safe for faces, use anywhere)
| Move | What happens | Still setup | Motion-prompt wording | Suits |
|---|---|---|---|---|
| **Dolly in** | The camera glides toward the subject | Medium or waist-up, subject centred | "A slow, steady push-in from waist-up to a close-up of her face as she sings." | Verses, confessions, the hook line |
| **Dolly out** | The camera glides back, leaving the subject smaller in the space | Close or medium, with a big space behind | "A slow pull-back revealing the whole candlelit room around them, the camera rising slightly." | Endings, loneliness, the final frame |
| **Trucking** | The camera slides sideways, parallel to the action | Subject side-on, a long background (a street, a hall, a row of windows) | "A smooth lateral tracking shot moving left to right alongside them as they walk, the lampposts passing in the foreground." | Walks, stroll scenes, transitions between rooms |
| **Arc / orbit** | The camera circles the subject, background sweeping behind | Subject centred with depth all round | "A slow 180° arc around the couple, keeping them centred as the fireplace and windows sweep past behind them." | The chorus, a kiss, the hero moment |
| **Lazy-susan turn** | The subject turns on the spot (or the camera circles fully) to show every side | Full or three-quarter figure, a clean background | "She turns slowly on the spot, a full 360°, the camera locked off, her gown flowing." | Outfit reveals, performance shots. For a character turnaround reference, use `/character-360` |
| **Wandering shot** | The camera drifts through a space noticing details, following no one | A detailed room, no main subject | "A slow handheld drift through the decorated room, passing the stockings, the candles and the tree, the camera curious and unhurried." | B-roll, intros, scene-setting |
| **Rack focus** | Focus shifts from one subject to another in the same shot | Two subjects at different depths (a ring in the foreground, her face behind) | "Focus shifts slowly from the gift box in the foreground to Aishyla's face behind it." | Reveals, two people, a meaningful prop |
| **Split diopter** (a composition, not a move) | Near and far subjects both sharp | Draw the still with one face close on one side and one far on the other | "Both stay in sharp focus; a slow, gentle push-in." | Two people apart: tension, longing |

### Dramatic (one per video, or on the climax)
| Move | What happens | Still setup | Motion-prompt wording | Notes |
|---|---|---|---|---|
| **Dolly zoom** | The camera moves one way while the lens zooms the other: the subject holds, the background stretches | Subject centred, a deep background with clear lines | "A dolly zoom: the camera pulls back while zooming in, so her face stays the same size while the room behind her stretches away." | A realisation or shock. Models don't always get it; draw two stills (start and end) if it fails |
| **Bullet time** | The action freezes or crawls while the camera flies around it | The frozen peak moment (mid-spin, mid-kiss, snow in the air) | "Time almost stops: the camera arcs 180° around the couple mid-kiss, snowflakes hanging motionless in the air." | Pair with a Bullet speed ramp in RustCut (`/edit-effects`) |
| **Super zoom** | One continuous zoom across huge changes of scale | The widest view (the snowy city at night) | "One continuous zoom from high above the snowy city down to one glowing penthouse window and through it to the couple." | Intro or outro bookend. Split into 2 shots if the model stops short |
| **Pass-through** | The camera flies through a window, wall, keyhole or object to the other side | Framed on the window or object the camera will pass through | "The camera pushes forward and passes through the frosted window into the warm room, where the couple dance." | A place change instead of a cut (terrace to inside) |
| **FPV drone** | Fast, agile flight down and through spaces | A wide exterior with a path (a street, a window, a courtyard) | "An FPV drone dives fast between the snowy rooftops and swoops in through an open window." | Openers, energy. No faces at speed |
| **Worm's-eye** | Looking up from the ground; the subject towers | Draw from a low angle | "A low-angle shot looking up at him under the chandelier, a slow push-in." | Power, confidence, a hero entrance |
| **Bird's-eye** | Straight down; people become shapes | Draw from directly above | "Directly overhead: the couple slow-dance in a circle of candles, the camera slowly rotating." | Dance patterns, isolation, a beautiful floor |

### Fast and energetic (faces small or absent; hype songs, beat drops)
| Move | What happens | Motion-prompt wording | In RustCut instead |
|---|---|---|---|
| **Crash zoom** | A sudden, very fast zoom into a face or object | "A sudden fast crash zoom into her eyes on the beat." | `set_keyframes` on scale (1 → 1.6 over 0.15 s on the beat), or `apply_motion_preset punch_in` |
| **Whip pan** | The camera spins so fast the frame blurs, then lands on something new | "A fast whip pan to the right, motion-blurred, landing on him at the piano." | Whip transition recipe in `/edit-effects` |
| **Camera roll** | The camera rotates around the lens; the horizon tilts | "The camera slowly rolls 90° as she falls back onto the bed, the room turning around her." | `set_keyframes` on rotation |
| **Snorricam** | The camera is fixed to the subject; the world swings around them | "Camera rig fixed to his chest facing his face, the street lurching around him as he walks fast." | — (likeness risk: use on silhouettes or short shots) |

## Where the moves go in this pipeline
- **New stills from `plan`:** put the move in `theme.txt` story bullets ("an orbit around them under the mistletoe"); the planner writes it into each shot's `motion`.
- **A redraw:** `MV_MOTION_N="…"` next to `MV_DESC_N` (`/music-video` step 9). The still's description should match the move's start.
- **A single new shot:** `MV_STAGE=newshot MV_MOTION="…"` (`/face-fix` step 4), the Reshoot dialog's Motion field (`/reshoot`), or `broll.json` (`/broll`).
- **Check the result** with a frame sheet (`fps=1,tile=3x2`): did the camera do the move, and did the face hold? If a fast move broke the face, re-animate with the steady version, or move the face out of the shot.
