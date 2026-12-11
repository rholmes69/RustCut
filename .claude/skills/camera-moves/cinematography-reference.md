# Cinematography reference for shot prompts

Drawn from "The Big Cinematography Cheatsheet" by Luke Bosshard (UK v2.00, 12/2025), kept locally (not in git) at `docs/guides/cheatsheet_07.pdf`. It's reworked here for writing AI shot **descriptions** (the still) and **motion prompts** (the move). Image and video models follow real camera terms better than vague ones ("a medium close-up on an 85mm" beats "a nice close shot").

## Shot sizes: where the frame cuts the body
| Shot | Frame edge | Use it for | Description wording |
|---|---|---|---|
| **Extreme close-up (ECU)** | Eyes, lips, hands or one object | Emotion peaks, details, lip-sync inserts | "Extreme close-up of her eyes", "macro close-up of his fingers on the keys" |
| **Close-up (CU)** | Top of the head to the chin | Singing, reactions, the hook line | "Close-up of Aishyla, her face filling the frame" |
| **Medium close-up (MCU)** | Chest up | The default singing and lip-sync shot; keeps the face large | "Medium close-up, framed from the chest up" |
| **Medium shot (MS)** | Waist up | Two-shots, gestures, conversations | "Medium shot from the waist up" |
| **Cowboy shot (CS)** | Mid-thigh up | A confident stance, outfits, walking toward camera | "Cowboy shot, framed from mid-thigh up" |
| **Medium full shot (MFS)** | Knees up | Dancing, outfit and movement together | "Medium full shot, framed from the knees up" |
| **Full shot (FS)** | Head to toe with a little room | Outfit reveals, choreography, a person in a place | "Full-length shot, head to toe, with floor visible" |
| Wide or establishing | The place, with people small | Openers, scene changes, b-roll | "Wide establishing shot of …" |

**Face rule:** the lead's likeness holds at MCU and closer and gets risky from MFS out (the face is too few pixels; see `/face-fix`). Lip-sync needs CU or MCU.

## Camera height (the angle)
Eye level (neutral, honest) · shoulder level (slightly heroic for a seated subject) · hip level (Western stand-offs, walking legs) · knee level (power, a low hero angle) · ground level (feet, snow, puddles, a worm's-eye view). Say it plainly: "the camera at her eye level", "a low angle from knee height looking up at him".

## The six basic moves (the words models know)
| Term | What the camera does | Not the same as |
|---|---|---|
| **Pan** | Turns left or right on the spot | Track (which travels) |
| **Tilt** | Turns up or down on the spot | Pedestal |
| **Roll** | Rotates around the lens axis; the horizon tilts | — |
| **Track (truck)** | Travels sideways, parallel to the subject | Pan |
| **Dolly** | Travels toward or away from the subject | Zoom (which changes the lens, not the position) |
| **Pedestal** | Rises or sinks straight up or down | Tilt (or "crane up" for a bigger rise) |

"A slow dolly in" and "a slow zoom in" look different: a dolly changes the perspective (the background shifts), a zoom flattens it. Use "dolly" for intimacy, "zoom" for a punch or a 70s feel.

## Lens and distance (what the focal length says in a prompt)
| Lens (full frame) | Look | Use for |
|---|---|---|
| 14–24mm | Wide, deep space, stretches near objects; distorts faces up close | Rooms, FPV, establishing shots, never a face close-up |
| 35mm | Natural, a little wide; "documentary" | Walk-and-talks, two-shots in a room, medium shots |
| 50mm | The human eye; neutral | Medium shots, everyday realism |
| 85mm | Flattering portrait compression, soft background | Close-ups and MCUs of the leads (the default for faces) |
| 100–135mm | Strong compression, creamy bokeh | Tight singing close-ups, a stalker or longing feel from far away |
| 200mm | Very flat, background huge and blurred | Faces against city lights or a sunset |

The camera distance grows with the lens for the same shot size. For a close-up, about 2 ft on a 35mm but about 4–6 ft on an 85mm (the cheat sheet's distance table). That's why "an 85mm close-up" reads calmer and less distorted. Super 35 lenses look about 1.45× longer than the same focal length on full frame.

## Aspect ratios
1:1 square (social) · 4:3 (SD, a retro or memory look) · 1.66:1 (early 35mm) · **16:9 / 1.78:1** (HDTV, RustCut's default) · 1.85:1 (flat theatrical) · **2.39:1** (anamorphic scope, the cinematic music-video look; compose action in the centre band and add bars in the edit) · 2.75:1 (Ultra Panavision 70, epic). "Anamorphic" in a prompt also brings oval bokeh and horizontal flares.

## Colour temperature: name the light
| Kelvin | Light | Prompt wording |
|---|---|---|
| ~1900K | Candles, embers | "warm candlelight glow", "amber firelight" |
| ~3200K | Tungsten bulbs, golden hour | "warm tungsten light", "golden-hour sun" |
| ~4200K | Fluorescent tubes | "cold greenish fluorescent light" (cells, offices, flashbacks to reality) |
| ~5500K | Daylight | "neutral daylight" |
| ~6500K | Overcast | "soft overcast daylight" |
| ~9000K | Heavy overcast, shade, blue hour | "cool blue moonlight", "blue-hour dusk" |

**Warm against cool** is the classic music-video contrast: a 1900–3200K interior with 6500–9000K moonlight or snow through the windows (the Mistletoe look). Gels in the cheat sheet: CTO warms daylight toward tungsten, CTB cools tungsten toward daylight, in 1/8 to full strengths. In a prompt: "a cool blue rim light", "a warm orange key light".

## Lighting contrast (key to fill)
The ratio of the key light to the fill light sets the mood:
- **1:1–2:1:** flat and even (beauty, commercials, the 360 character sheets: "soft, even, flat diffuse lighting");
- **4:1:** classic drama, a clear shadow side ("soft key light from the left, gentle shadow on the right of her face");
- **8:1 and up:** low key and noir, most of the face in shadow ("hard side light, deep shadows, chiaroscuro").

The inverse-square law: twice the distance gives a quarter of the light. So "a single candle close to her face, the room falling into darkness" is physically believable, and models render it well.

## Diffusion and filters (the "look" words)
Real filter names work as style words:
- **Pro-Mist / Black Pro-Mist:** halation (glow) around highlights and lowered contrast. "Black Pro-Mist halation on every flame and highlight." The warm versions add a golden tint.
- **Glimmerglass:** sparkle and soft glow on highlights; dreamy and romantic.
- **Black Satin / Black Diffusion FX:** smooths skin and keeps contrast; beauty close-ups.
- **Soft/FX, Black Net:** softens resolution; vintage and memory scenes.
- **Fog / Double Fog / Smoque:** lowers contrast like atmosphere; haze, morning, dream sequences.
- **Low Contrast / Ultra Contrast:** lifts the shadows without blurring; a filmic, gentle grade.

## Exposure triangle (what to ask for)
- **Aperture:** "shallow depth of field, f/1.4, creamy bokeh" isolates a face; "deep focus, f/11" keeps a whole room sharp (split-diopter-like shots).
- **Shutter:** a 180° shutter is natural motion blur; a narrow shutter (45° or 11.25°) gives crisp, staccato motion (fights, dance hits, rain); say "crisp staccato motion, narrow shutter" for that action look.
- **ISO:** high ISO means grain. "Fine 35mm film grain" is the usual ask.

## Composition
- **Rule of thirds:** eyes on the top third line; a subject on a vertical third, looking into the open side.
- **Leading lines:** a corridor, a railing, a road or light trails pointing at the subject.
- **Golden spiral / golden triangle:** a spiral of stairs, a curve of fabric or diagonal lines that lead the eye to the face; good for wide and bird's-eye stills.
- **Lens distortion:** barrel distortion (wide lenses, FPV, fisheye) bulges the centre; pincushion pinches it. Avoid barrel distortion on faces.

## Putting it together (a description plus a motion prompt)
> **Still:** "Medium close-up of Aishyla from the chest up, 85mm lens, shallow depth of field, camera at her eye level, eyes on the top third line. Warm 1900K candlelight key from the left at about 4:1, a cool blue moonlight rim from the window behind, Black Pro-Mist halation on the flames, anamorphic oval bokeh, fine 35mm grain. No readable text or logos."
>
> **Motion:** "A slow dolly in from chest-up to a close-up of her face as she sings, the background bokeh sliding gently. One continuous shot, no cuts. Her face, skin tone and features stay exactly the same throughout."

Shot size plus lens plus camera height plus light (temperature and ratio) plus one filter word plus one move is enough. Don't stack more than one diffusion or style word per shot.
