---
name: micro-drama-story
description: Write the story side of a vertical AI micro-drama series for RustCut - pick a genre and trope, find a premise worth making, write the one-page series bible and 20 one-line episodes, script the first 1 to 3 episodes, check each script against the four hook rules (worst moment in 3 seconds, one reveal, cliffhanger before the reaction, a reason to root for the lead), and keep the story notes up to date after every episode. Genres - hidden truths, secret identity, revenge (corporate or personal), family and romantic conflict, reality-TV spoof comedy, modern-twist lifestyle and romance, branded micro-drama. Use when the user wants to start a micro-drama or mini drama series, write or fix an episode script, check a script's hook, or update the story notes. Hands the script to /micro-drama-cast and /micro-drama-scenes.
---

# Micro-drama story

The writing stage of the micro-drama workflow (plan: `docs/specs/micro-drama-workflow.md`). Episodes are about one minute, vertical, and built to make the viewer want part two. Writing costs nothing but Claude usage: do not call any paid RustCut tool from this skill.

## Where things go
One folder per series. Default `C:\Users\rholmes\Videos\MicroDramas\<series-slug>\`; ask if the user wants it elsewhere.
```
bible.md          the one-page series bible
episodes.md       one line for each of the 20 episodes, with its cliffhanger
story-notes.md    who knows what, props, outfits, what happened in each episode
ep01\script.md    a full script (only episodes 1 to 3 at first)
```
Read these files at the start of every session so the story stays consistent. Never overwrite a script the user has edited: save a new version beside it (`script-v2.md`).

## Workflow

### 1. Choose the genre and premise
Ask for the genre (below), the audience (who it is for) and the premise if they have one. For research, offer `/last30days` on "AI micro drama" or "vertical drama" to see which hooks and tropes are working now, or let the user paste a list.

To make a premise from a classic or a hit, keep the structure and change everything else: new setting, characters and names, and no original dialogue. If the user names a show, say what you are borrowing (the shape of the story) and what you are not (its people, names, scenes, lines). Offer 3 premises, each with a one-sentence idea, a 3-second hook and an episode 1 cliffhanger. The user picks one.

### 2. Write the series bible (`bible.md`, one page)
- One-sentence logline.
- At most 5 characters: name, age, what they want, what they are hiding.
- The big twist and which episode it lands in; how the series ends.
- Rules: every episode ends mid-action or mid-reveal; episode 1 opens on the most humiliating moment; no subplot takes more than 2 episodes to pay off; no secret twins or other extra subplots unless the user asks.

Then `episodes.md`: all 20 episodes, one line each plus the cliffhanger it ends on. Script only episodes 1 to 3 in full. The user should see what people respond to before more is written.

### 3. Script the episode (`epNN\script.md`)
About 60 seconds, 4 scenes of 15 seconds, so write for a screen:
- **Show it, don't say it.** Dialogue is scarce: at most 2 short lines per scene, each under 8 words, with the speaker's name in front.
- At most 2 characters in any scene. Show crowds as blurred background people or leave them out.
- One location per scene. A scene is one place and one piece of action.
- Sound notes only as a line per scene: room tone, one effect, the music mood.
- Say what the viewer sees, in plain physical terms (a hand, an object, a look), not feelings.
- End with a cliffhanger frame and the on-screen text for it (for example "Follow for part 2").

If a line has to be longer, show the listener's face while the voice plays.

### 4. Check the script against the four rules
Show a table, PASS or FAIL with the second and the line that proves it:

| # | Rule | What to look for |
|---|---|---|
| 1 | Opens on the worst moment within 3 seconds | The first shot is the humiliation or threat itself, with no set-up. |
| 2 | Exactly one reveal | One thing the viewer did not know at the start. Zero or two both fail. |
| 3 | Ends before the reaction | The last frame is the moment before the character reacts, not the reaction. |
| 4 | A reason to root for the lead | A "save the cat" moment of about 10 seconds, ideally inside the worst moment. |

Also check the scene limits (4 to 6 scenes, 15 s each, at most 2 characters, at most 2 lines under 8 words). Rewrite only what breaks a rule, say what you changed, and run the check again.

### 5. Story notes (`story-notes.md`)
Keep a section per episode and a current-state block at the top: who knows which secret, who holds which prop, what each character wears, the open questions the viewer has. **Update it at the end of every episode** (the user should be reminded if they forget), and before writing the next script read it first.

### 6. Hand off
When the script passes: tell the user the next steps are `/micro-drama-cast` (characters, sheets, voices) and then `/micro-drama-scenes` (scene cards and storyboard). Offer, but do not start, anything that costs money.

## Genre playbooks
Pick the one that matches; each lists a typical hook, reveal, cliffhanger and care moment.

| Genre | Worst-moment hook | Reveal | Cliffhanger | Save the cat |
|---|---|---|---|---|
| **Hidden truths** | A document, photo or recording is found at the worst time | What it shows | Someone opens it and the video stops | Lead protects someone even though it costs them |
| **Secret identity** | The disguise is tested in front of the one person who could expose it | Who the lead really is, to one new person | A name said out loud, or a mask slipping | Kindness shown while in disguise, unseen |
| **Revenge (corporate or personal)** | Public humiliation: fired, dumped, accused | The act was planned, or the villain acted alone | An envelope, key or message arrives | Helps the person who replaces them |
| **Family and romantic conflict** | An object is ruined or exposed in front of the person who matters (a dress, a ring, a letter) | Who really did it, or what they said | A door opens on the one person nobody expected | Covers for the other person |
| **Reality-TV spoof comedy** | The elimination or the worst date, played straight | An absurd secret of the cast | The host says the next twist | The villain does one small decent thing |
| **Modern-twist lifestyle and romance** | A public social disaster (a toast, a reveal, a leaked text) | A friend's secret | An invitation or a text with no reply | The lead takes the blame for a friend |
| **Branded micro-drama** | The product is the object at the centre of the worst moment | Why the product matters to the character | The product is needed for the next scene | A use of the product that helps someone |

For the **reality-TV spoof**, keep one repeating set and a deadpan tone; it is the cheapest genre to shoot. For **branded** work, get the brand's name, assets and approval from the user first; the brand belongs in the story, not in a slogan.

## Rules
- **Fictional characters only.** Never base a character on a real person or a celebrity, and never reuse a show's characters, names or lines. Keep brand and trademark names out unless it is a branded series the user has approval for.
- **Keep it publishable.** Platforms pay less for generic, templated or reaction-bait content. Every episode needs a real arc and drama without cruelty for its own sake.
- **Say it is AI-generated** in the posting plan where the platform asks.
- **Do not spend money here.** Stills, voices and video come from the later skills, each with its own estimate.
