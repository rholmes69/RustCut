---
name: micro-drama-cast
description: Make the cast for a RustCut micro-drama series - turn the series bible's characters into specific visual descriptions, draw a three-view character sheet for each (front without the face, back, face close-up on a grey background), make outfit variants that keep the face, draw prop reference photos, choose an ElevenLabs stock voice for each character, and write cast.json with the sheet, voice and a one-line identity lock for every character. Use after /micro-drama-story when the user wants to make characters, character sheets, outfit changes, props or voices for a micro-drama or mini drama series. Costs about 7 cents per image; always quote and ask first.
---

# Micro-drama cast

Stage 2 of the micro-drama workflow (plan: `docs/specs/micro-drama-workflow.md`). Input: the series folder from `/micro-drama-story` (`bible.md`, the script). Output: a sheet, a voice and an identity lock for every character, in `cast.json`. Next: `/micro-drama-world`, then `/micro-drama-scenes`.

Do the voice before the video. A character who sounds different in every episode breaks the series, and a line is cheap to approve before video money is spent.

## Rules
- **Ask before spending.** Each image is about 7 cents (Gemini image model). Say how many images and the total, then wait for a yes. After two redraws of the same image, ask again before a third.
- **Never print API keys.** Do not echo `%APPDATA%\RustCut\ai.json`.
- **Fictional faces only.** Never describe a real person or a celebrity, and never give a reference photo of one. If the user wants a real person (an actor or an artist they manage), stop: that is a different workflow with the person's consent.
- No text, labels or logos in any image.
- The series aspect comes from the project (`bible.md`); character sheets are always drawn 16:9.

## Files
```
<series>\cast\                         sheets, outfit variants, props, voice samples
<series>\cast.json                     one entry per character (below)
```
```json
{
  "series": "The Quiet Exit", "aspect": "9:16",
  "characters": [{
    "name": "Elena Marsh", "short": "Elena", "age": 34,
    "look": "34-year-old woman, sharp jaw, low dark bun, ...",
    "lock": "Elena: the woman in @Image1, sharp jaw, low dark bun ... Same face, hair and outfit in every shot.",
    "sheets": { "ep01": "cast/elena-marsh-character-sheet.png" },
    "voice": { "name": "Sarah", "voice_id": "..." },
    "props": []
  }]
}
```

## 1. Describe each character (free)
For each character in `bible.md` (at most 5): age, ethnicity, face shape, hair, the signature outfit for this part of the series, and **one distinctive detail** that is recognisable in a two-second shot (a nose ring, a scar, a particular blazer). Be specific: "34-year-old woman, sharp jaw, low dark bun, gold nose ring", never "beautiful" or "stunning". Plan which characters need a second sheet (a time jump, a makeover, a disguise). Show the user the descriptions and get a yes. Write them into `cast.json` (`look`).

## 2. Character sheets (paid, about 7 cents each)
Write the prompt to a file, then draw it with the app's sheet stage. Template (fill the brackets):

```
Character reference sheet of [the character's look]. Plain mid-grey background. Three views side by side: full body from the front, cropped at the chin so the face is not shown; full body from the back; and a close-up of the face. Same outfit and hair in every view, neutral expression, soft even studio lighting, photorealistic. No text or labels.
```
```bash
cd "$(git rev-parse --show-toplevel)" && env -u OPENROUTER_API_KEY MV_DIR="<series>/cast" MV_STAGE=sheet MV_SHEET_NAME="<Name>" MV_SHEET_PROMPT=x MV_SHEET_FULL_PROMPT="$(cat "<series>/cast/<name>-prompt.txt")" cargo test --release --lib pipeline_music_video -- --ignored --nocapture 2>&1 | grep -E "sheet:|test result|panicked"
```
It prints `sheet: <path> ($0.0xx)` and saves `<name>-character-sheet.png` in `cast/`. The first build can take several minutes; later ones are quick. If it says there is no OpenRouter key, the key is missing in RustCut's AI settings.

Look at every sheet (Read the image) before showing it. Check: three views, the same person in all of them, the distinctive detail visible, no text. Show the user and get a yes, or redraw with a more specific description.

## 3. Outfit or look changes (paid)
Give the approved sheet as the reference (`MV_SHEET_REF`) and a full prompt:
```
Edit this character sheet. Keep the face exactly the same. Change the hair to [new hair] and the outfit to [new outfit]. Same background, same three views.
```
Add `MV_SHEET_KIND=<look-name>` to name the file (for example `ceo`). The face must match the first sheet: compare them side by side before approving.

## 4. Props that appear in more than one scene (paid)
```
Close-up product photo of [the prop], on a plain mid-grey background, soft even lighting, photorealistic. No text.
```
Use `MV_SHEET_KIND=prop` and `MV_SHEET_ASPECT=1:1`. Do this only for objects the story turns on (the envelope, the ring); a prop in one shot does not need a sheet.

## 5. Voices (nearly free)
Voices are ElevenLabs **stock** voices; never use a cloned voice of a real person for a fictional character.
1. List the account's voices (`list_voices`, or the app's AI menu, **Dialogue & voices**). Premade voices have a gender, age and accent label.
2. Offer two or three per character that match age and tone, and let the user choose. Record the pair so the same voice is used in every episode.
3. In RustCut's **Dialogue & voices** window, add the character by name (for example "Elena") and pick the voice, so `speak_line {voice: "Elena"}` finds it.
4. Make one sample line per character with `speak_line` (about 0.02 USD for 40 characters; `place: false` keeps it off the timeline). Save it as `cast/<name>-voice-sample.mp3`. The user listens and approves, or picks another voice.

## 6. Identity locks and cast.json
For each character write a **lock**: one or two sentences that every scene prompt repeats word for word, naming the reference image position (the scene stage fills in `@ImageN`): who they are, the distinctive detail, "same face, hair and outfit in every shot". Write `cast.json` and check it:
- every character in the bible has a sheet, a voice and a lock;
- every file named in `cast.json` exists;
- at most 5 characters.
Report anything missing, and the money spent.

## Hand-off
Tell the user the next step is `/micro-drama-world` (locations), then `/micro-drama-scenes`. Do not start either without being asked.
