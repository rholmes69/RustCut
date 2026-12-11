---
name: ai-video-realism
description: Make AI video scenes look like real filmed footage in RustCut. Build the assets first (character sheets on a grey outdoor background, real people dressed from an AI costume sheet, props from several angles, environments from film references), then plan the scene as short real-film shots (mostly 1–3 s plus one hero shot), write a timecoded multi-shot prompt (reference map, "0-3s: Cut to a close-up of …" beats, locks, "No Music"), draft first, give every cut leeway, and keep screens blank for a later overlay. Covers Reshoot → "Break into shots" and the one-prompt multi-shot clip. Use when the user wants a scene to look realistic or cinematic, asks for a shot list or a multi-shot prompt, or wants a scene broken into 1–6 second shots.
---

# AI video realism

Adapted for RustCut from Tao Prompts' "How to Master AI Realism" workflow (YouTube, and the creator's own skill, which is kept locally and not in git). The idea: realism comes from **planning like a film crew**, not from one long prompt. Real scenes are many short shots with consistent people, props and places.

## Rules (always)
- **Ask before spending.** Quote the shot list (≈ 1¢), the stills (≈ 7¢ each) and the video (by model and length) separately. Show stills before animating.
- **Never print API keys.** Prefix paid runs with `env -u OPENROUTER_API_KEY`.
- Don't name celebrities. Don't alter an image to get past a content filter; if a model refuses a face, say so and offer another model.
- Warn the user before changing a project that's open in RustCut.

## 1. Assets first
Make every reference before any video. Each later shot attaches them.
- **Characters:** `/character-360`. Draw the sheets on a **plain empty grey barren outdoor background** under an overcast sky, not a studio. Outdoor light gives real skin texture; a studio backdrop gives the plastic AI look.
- **Real people** (the user's own photos, with their consent): first draw an AI **body and costume sheet** of the outfit, then edit the real photos so the person wears that costume. Their face stays theirs, and the costume matches every shot.
- **Props** that matter to the story (a phone, a ring, a car): draw the prop once, then make extra angles by image editing (front, side, in hand), so it looks the same in every cut.
- **Environments:** start from the look of a film still (describe it; don't copy a real film's frame), then iterate the place by editing while **keeping the framing**. Make a wide and one or two reverse angles of the same room.

## 2. Plan the scene as real shots
- Split the scene into **groups of 10–15 s**. Each group is one generation in multi-shot mode, or 3–8 separate shots.
- **Most shots are 1–3 s**; give each group **one hero shot** (4–6 s) on its key moment.
- **Start every shot with its type**: wide, medium, close-up, extreme close-up, insert, over-the-shoulder, POV, low angle. Never use the same type twice in a row.
- **Match the action across cuts**: a hand reaches in the wide, and the hand lands in the insert.
- **Motion by length:** 1–2 s nearly still (a blink, a breath); 3–4 s one action; 5–6 s one continuous camera move. **Too much motion breaks the shot.** For a complex move, make a block previz with `/3d-blocking` and attach it as the motion reference. Camera wording: `/camera-moves`.
- **Screens stay blank.** Phones and monitors show nothing. Add the UI later with motion graphics (`/motion-canvas`, `/hyperframes`) as an overlay tracked onto the screen.

## 3. The multi-shot prompt
One prompt that defines several sequential shots, each with its own angle, action and timing, so the model makes one continuous scene with real cuts. Write it in this order:

```
Generate a realistic video of this scene, 12 s, cutting at the timestamps below. Keep the same people, clothes and place in every shot.
Use @image1 as the reference for Aishyla. Use @image2 as the reference for the diner.
0-2s: A wide shot of the empty diner at night, Aishyla alone in a booth by the window. Camera: locked off, rain on the glass.
2-4s: Cut to a close-up of Aishyla's hands turning a coffee cup. Camera: still, a slight drift.
4-9s: Cut to a medium shot of Aishyla looking up as the door opens, her face shifting from tired to surprised. Camera: a slow push-in.
9-12s: Cut to an over-the-shoulder shot from behind Aishyla toward the door. Camera: a gentle rack focus to the doorway.
Keep every phone and monitor screen blank. No text, no logos.
No Music. Sounds: rain on the window, a coffee cup on a saucer, the door bell.
```
- **Opening line:** the total length and "cutting at the timestamps".
- **Reference map:** one line per attached image (`@image1`, `@image2`…), naming who or what it is.
- **Timecoded beats** with no gaps, adding up to the total. Start each with "Cut to" plus the shot type, and **name the character again** in each beat.
- **Locks:** what must not change or appear (blank screens, no text, the same outfit).
- **Sound:** "No Music." plus the diegetic sounds. The song is added in the edit.

Seedance follows these prompts best. Keep each run to 10–15 s.

## 4. Generate
- **Draft first:** run the cheap or fast model (Seedance fast, or a short run) to check the cuts and blocking before the best-quality run.
- **Leeway:** generate each shot about 1 s longer than it plays, so the edit can choose the cut point.
- **Consistency:** attach earlier generations (the first shot's still or frame) as references for later shots, as well as the character sheets.
- Check each result: the same face, outfit and place; no morphing; blank screens; no stray text. Redo only the shot that failed.

## 5. In RustCut
Right-click a clip → **🎬 Reshoot this clip (AI)…** → **🎞 Break into shots**. The steps are in `/reshoot`:
- pick a 1–6 s shot length; **✍ Write the shot list** (≈ 1¢) applies sections 2 and 3;
- edit the shots, and **📋 Copy** any scene or motion prompt, or the whole **multi-shot prompt**, for use in another tool;
- generate **shot by shot** (each shot 1 s longer for leeway; later stills use shot 1's still as their reference) or as **one continuous clip** from the multi-shot prompt.

For a new scene in a music video, plan it here, then place it with `/broll` or `/reshoot`. For singing, use `/singing-scene` or `/lipsync-clips` instead.
