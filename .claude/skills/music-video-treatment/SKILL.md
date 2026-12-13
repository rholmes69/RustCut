---
name: music-video-treatment
description: Write a music video treatment from a song's lyrics, genre, artist name and cast (e.g. "R&B, Desire, Aidan B., with Aishyla as the object of his desire"), plus an optional short director's concept. Lyrics can come from a suno.com link via /suno. Produces a director's treatment for the user to read (treatment.md) and the pipeline-ready theme.txt (LOOK, CAST, WARDROBE, STORY BY SECTION with lyric quotes and times, camera moves, LIP-SYNC SHOTS, EMOTIONAL BEATS) that /music-video-production plans the shots from. Use when the user asks for a treatment, a video concept or a storyline for a song, or gives a song and asks what the video should be.
---

# Music video treatment

The user's long-standing request was:

> Give me a treatment for an R&B music video based on these lyrics. Song title: Desire. Main artist: Aidan B. Supporting character: Aishyla (she is the object of his desire). Here are the song lyrics: …

This skill answers it in the form the pipeline needs. Free: nothing is generated but text.

Models of the finished `theme.txt`:
- `.claude/skills/music-video-production/example-theme-midnight-kiss.txt`
- `C:/Users/sales/Videos/RustCut AI/Desire v2 music video/theme.txt`, the fullest one, with an ex, a crew, a palette per character and phone-screen rules.

```bash
D="C:/Users/sales/Videos/RustCut AI/<Title> music video"   # or the folder the user names
```

## 1. Gather (ask once, in one message)
Take what the user already gave and ask only for what's missing, numbered:

1. **Song title**, exactly as it should appear.
2. **Main artist(s).**
3. **Genre**, plus a sub-style if they have one (R&B, trap soul, neo-soul, afrobeats, pop, country…).
4. **Lyrics**, with section headers. If they give a **suno.com link**, run `/suno` step 1. It writes `lyrics.txt` and `suno-song.json`; the style tags give the genre, BPM and mood, and the file gives the length. Don't download the audio unless asked.
5. **Supporting characters** and their role ("Aishyla, the object of his desire"; "Crystal, his ex").
6. **Director's concept** (optional): a line or two ("one night in a club called Desire, he dodges his ex"). If there's none, you write the concept.

Checks before writing:
- **The "lyrics" aren't a treatment, and the "treatment" isn't the lyrics.** MidNight Kiss had the lyrics pasted twice. If so, say so.
- **Known cast:** reuse the established look. Find their latest `theme.txt`, 360 sheet or character sheet: `ls "C:/Users/sales/Videos/RustCut AI/" | grep -i "<name>"`. Aidan B. and Aishyla are described in the Desire v2 theme. Their hair and jewellery change per video, so ask if the user wants this video's look to differ.
- **New cast:** ask for a reference photo, or note that `/character-360` will design them.
- **Song length and sections:** if the audio is in `$D` and `prepare` has run, use its section times. If not, estimate from `suno-song.json`'s length and the lyric sheet, mark the times "≈", and say they'll be corrected after `prepare`.

## 2. Find the story (think before writing)
- **The one-sentence story:** who wants what, what's in the way, how it ends. Take it from the lyrics' point of view (he's singing *to* her, *about* her, or *after* her).
- **Lyric images:** list the concrete pictures the words give (scrolling feeds, "under neon lights", "champagne in our eyes"). Each section's scene should show its lyric, not decorate it. The best shot lands on the line that names it.
- **The arc over the sections:**

  | Section | Job |
  |---|---|
  | Intro | the world and the want |
  | Verse 1 | the meeting or the problem |
  | Pre-chorus | the build |
  | Chorus | the payoff, a performance-heavy moment that changes look or place on later choruses |
  | Verse 2 | the complication (a rival, a memory, a choice) |
  | Bridge | the turn or escape, often a new place, quieter and more intimate |
  | Outro | the resolution and the last image |

- **Remixes and long tracks sing the song twice:** map the second pass onto a new act (the night deepens, a new place).
- **Genre sets the world** (a starting point; the concept and lyrics win):

  | Genre | World and look |
  |---|---|
  | R&B, slow jam | intimate night interiors, candle and neon, warm skin, 85mm close-ups, slow push-ins, slow motion |
  | Trap soul, hip-hop | city at night, cars, rooftops, crews, hard contrast, wide-angle low angles, punchy cuts |
  | Neo-soul, soul | golden hour, film grain, vintage rooms, warm amber, handheld intimacy |
  | Pop, dance | bold colour blocking, choreography, clean high-key light, energetic Steadicam |
  | Afrobeats, amapiano | daylight colour, street and beach parties, dance, warm saturated sun |
  | Gospel, inspirational | light breaking through, churches, open landscapes, sunrise, rising cranes |
  | Country, folk | open roads, small towns, sunset, natural light, wide landscapes |
  | Rock, alt | performance spaces, grit, practical light, handheld energy |

- **The director's concept:** if the user gave one, build on it and keep their details. Fill gaps; don't replace their idea. Propose any change in the summary instead of making it silently.

## 3. Write `treatment.md` (for the user)
A readable director's treatment, about one page, in `$D/treatment.md`:

- **Title line:** ARTIST – "Title". Genre, BPM, length.
- **Logline:** one or two sentences.
- **Concept:** a short paragraph on the idea and why it fits the song.
- **Look and feel:** world, palette (per character if it helps tell them apart), light, lens and aspect.
- **Characters and wardrobe.**
- **Story by section:** a bullet per section, each with its time, the lyric quote it hangs on, and what we see.
- **Hero moments:** the 3–5 images the video is remembered for, such as the reveal, the first kiss and the final frame.
- **Performance and lip-sync plan:** where the artist sings to camera.
- **B-roll and detail ideas** (3–5), and one surreal or dream moment if it suits (`/surreal-shots`).
- **Emotional arc.**

## 4. Write `theme.txt` (for the pipeline)
The same story in the pipeline's format, saved as `$D/theme.txt`. Follow the Desire v2 example's structure exactly:

1. **Title line and story:** ARTIST – "Title" (version). Genre, BPM. The story in two or three sentences.
2. **LOOK:**
   - Write it in camera terms, using `/camera-moves` and `cinematography-reference.md`: anamorphic, composed for a 2.39:1 crop with the action in the centre band; 35/50mm for scenes, 85mm for faces; colour temperatures; one diffusion filter; haze, flares and bokeh.
   - A **PALETTE BY CHARACTER/PLACE** line when there are several people or places.
   - **Always include:** no readable text, letters or logos anywhere; signs are abstract neon shapes. Phones are blank glowing rectangles with no text or icons, held steady with the screen fully visible, with no fingers over the glass.
3. **CAST** ("name them exactly in every shot they appear in"):
   - **Each named person:** age, skin tone, build, hair (exact style), eyes, signature jewellery and makeup, and one personality note.
   - **Extras:** groups (crew, crowd, band) unnamed, softer in focus or in silhouette, "never named".
4. **WARDROBE:** per person, per act if it changes (Look 1, Look 2), fully described, with **negatives** for known leaks ("Not denim, not a jacket"; "not burgundy").
5. **STORY BY SECTION:**
   - One bullet per section, formatted `Section (m:ss–m:ss), "lyric quote": …`.
   - **Name each lead in every scene they're in:** a shot only gets a person's photo when its description names them.
   - Put each section's camera move in the bullet: steady and intimate in verses, wider and moving in choruses, and one signature move for the climax ("a slow 180° arc around them").
6. **LIP-SYNC SHOTS:** which sections have the artist singing to camera. Medium close-up or closer, face toward the camera, mouth unobstructed, no microphone.
7. **EMOTIONAL BEATS:** the arc in a line. End with "Classy and romantic, no explicit content" (or the genre's equivalent), and "no violence" if there's a rival: tension in looks and body language only.

## Rules (always)
- **No real celebrities' names**, not even "dresses like …". Describe the style instead.
- **No explicit content:** kisses are tasteful; conflict is in looks and body language.
- **Every lyric quote must come from the actual lyrics,** and the story must follow the song's real section order, including repeated choruses.
- Keep each character's look **identical** across the CAST, WARDROBE and STORY sections. Image models follow the words, so a drift in the text becomes a drift on screen.
- Don't overwrite an existing `theme.txt` or `treatment.md`. Back it up first (`theme.before-<date>.txt`) and say so.

## 5. Present and revise
Send the user:
- the logline and concept;
- the story by section, short form;
- the hero moments;
- the cast looks;
- anything you assumed (estimated times, a look you chose, a character you added);
- the paths of both files.

Ask for changes and revise both files together.

**Next:** when the user approves, continue with `/music-video-production` stage 2 (lyrics and `prepare`). If `prepare` changes the section times, update the times in `theme.txt` before planning.
