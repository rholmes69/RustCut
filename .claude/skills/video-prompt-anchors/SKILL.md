---
name: video-prompt-anchors
description: Add anchors and exclusions to an AI video prompt in RustCut so the things that must stay the same do (a face, scars, soot or paint on skin and clothes, a tattoo on one side only, a rider staying on a horse, a prop in one hand) and the things that must not appear don't (windows, extra people, text, gunshots, music, clicks) - visual and audio. Use when the user asks to enhance or fix a video prompt, when a generated clip lost a detail, swapped a character's left and right side, let someone fall off or drift away from what they were holding, added unwanted objects or sounds, or when a reshoot, storyboard shot, generate-video prompt or Seedance reference shot needs its look locked. Pair with /video-motion-prompts, which writes the movement.
---

# Anchors and exclusions for video prompts

Video models redraw every frame. Anything the prompt doesn't protect can change as soon as the person moves, smiles or turns; anything the prompt doesn't rule out can appear. **Anchors** say what stays; **exclusions** say what must not be there. Add them after the movement is written (`/video-motion-prompts`).

## Rules (always)
- Writing anchors is free; running the prompt isn't. Show the change and quote before generating.
- Anchors describe the **character's own** look from the reference sheet or still. Never add a celebrity's name or "looks like …".
- Keep it to the 2–4 details that matter for this shot; a wall of anchors buries the motion.

## 1. Surface-detail anchor: keep a look through a change
Use when the action could wipe a detail (a smile, a wipe of the face, rain, a turn). Tie the detail to the action with "keeping" or "still":
`[who] [action], keeping [the detail] on [where].`
- "Aidan B. breaks into a warm smile, keeping the smears of soot and ash across his face and shirt."
- "Aishyla steps out into the rain, her gold hoops and the glitter on her cheekbones still catching the light."

## 2. Spatial-relationship anchor: keep things together
Use when two things must stay connected through motion (a rider and a mount, a hand and a glass, a couple dancing, a phone in a hand):
`[who] stays [relationship] [the other thing] as/while [action].`
- "She stays seated on the back of the galloping horse the whole time, both hands on the reins."
- "He keeps the champagne glass in his left hand as he turns to face her."
- "They stay in each other's arms as the camera circles them."

## 3. Off-camera side anchor: details the still doesn't show
When the camera turns to a side the still hides (a profile, the back, an orbit), the model invents it. Describe that side, with **left and right from the character's own point of view**:
`[shot] turning to reveal [who]'s [right/left] side: [what is there].`
- "Side-profile shot turning to reveal her right side: a thin gold ear cuff on her right ear and her ponytail falling over her right shoulder."
- "The camera orbits to his back: the dinner jacket has a plain back, no print."
- Better still, give the model the matching angle as a reference: a frame of the 360 sheet (`/character-360` step 6) or an outfit back view.

## 4. The face lock (leads)
Always for a named lead in a moving shot:
"[Name]'s face, skin tone and features stay exactly the same throughout. One continuous shot, no cuts."
If the face still drifts, the fix is usually the still (face too small) rather than more words: see `/face-fix`.

## 5. Visual exclusions: say what's not there
Models fill empty space with what they expect (a window in a room, a crowd in a street, writing on a sign). Name the plain version and rule out the rest, in the same sentence as the setting:
`[setting], [plain version of the surface], no [thing], no [thing].`
- "Aishyla films a selfie video in a small dressing room, a plain warm-grey wall behind her, no windows, no mirrors."
- "An empty late-night diner, no other customers, no staff."
- The project's standing locks: "No readable text or logos. Phone screens are blank glowing rectangles."
- RustCut's video models have no separate negative-prompt field, so exclusions always go in the prompt itself. If another tool offers one, put the same list there as short nouns ("text, logo, extra fingers, second person").

## 6. Audio exclusions (models that make sound)
For Veo, Seedance with audio on, and other clips with generated sound: describe the soundscape you want, then rule out what the action would suggest:
`[action] in [quiet / the sound you want]; only [the sounds allowed]; no [sound], no [sound].`
- "Aidan B. waits in the dark hallway in complete silence, only the faint hum of the building; no footsteps, no door sounds, no music."
- "She loads the camera film slowly; only the soft click of the back closing; no music, no voices."
- For music videos the song is added in the edit, so the default is "No music." RustCut usually mutes generated audio anyway: only spend words on sound when the clip's audio will be kept.

## 7. Check
- Each anchor matches the reference sheet or still (right colours, right side).
- Left/right are the character's own sides.
- Exclusions name a plain replacement ("a plain wall"), not only what's missing.
- The motion is still the first thing in the prompt; anchors and exclusions come after it.
- A redo that lost a detail: name that exact detail; a redo that gained an object: exclude that exact object.

## Where anchors help most in RustCut
| Feature | Anchor to add |
|---|---|
| 🎬 Reshoot this clip / `reshoot_clip` (wear, hold, place a product or accessory) | Spatial anchor (it stays in the hand / on the wrist) and "no logo or text on it" |
| Storyboard redraws and animation (`MV_MOTION_N`, `storyboard_update_shot`) | Face lock, wardrobe detail, "not denim"-style wardrobe exclusions |
| Reshoot → Break into shots / multi-shot prompts | The reference map plus one anchor per character, repeated in every shot |
| `reference_shot` (Seedance) and `/lipsync-clips` | Face lock, outfit, "no microphone in front of the face", "no subtitles" |
| Generate video (text only or first frame) and Extend shot | Visual exclusions for the setting; audio exclusions if audio is on |
| Orbits and turns (`/camera-moves` arc, lazy-susan) | Off-camera side anchor, or a 360 sheet frame as the reference |
| Motion control (Kling) | Spatial anchors for props; "the character's outfit and face stay the same" |
| `/micro-drama-scenes` scene cards | Identity and location locks already; add audio exclusions per scene |
