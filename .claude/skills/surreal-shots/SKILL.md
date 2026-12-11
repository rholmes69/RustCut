---
name: surreal-shots
description: Design dreamlike and surreal music-video shots as a still plus a motion prompt, such as magical realism (the impossible in an everyday room), levitation, object portals (a door, mirror or window that opens onto another world), morphing, double exposure, timelapse, mirror and reflection shots, and tableau or void staging. Covers how to describe the still, the motion wording, how to keep the lead's likeness, and where these shots suit a song (bridges, memories, dreams). Use when the user asks for a surreal, dreamy, magical or impossible shot, or a shot for a memory, dream or fantasy sequence.
---

# Surreal shots for music videos

Surreal shots are where an AI pipeline beats a real shoot: no wires, no VFX house. The trick is to make the impossible look **calm and photographic**, lit like the rest of the video, so it reads as a dream and not as a glitch. Use **one or two per video**, on the bridge, a memory or the climax, so they stay special.

## Rules (always)
- **The still shows the impossible already happening.** Video models animate what's in the frame; they rarely invent the magic mid-shot. Draw the snow already falling indoors, the couple already floating, the doorway already open onto the beach.
- **Same light, same palette, same wardrobe** as the scene around it (from `theme.txt`), so the shot belongs to the video.
- **Gentle motion only:** slow drifts and push-ins. The surreal element moves slowly: "drifting", "rising gently", "slowly unfolding".
- **Faces:** name the lead exactly (so the reference photo is sent), keep the face large and to camera, and add "Her face, skin tone and features stay exactly the same throughout. One continuous shot, no cuts."
- **No readable text or logos**, as always.
- Morphs between two different people are the hardest for the models: test one first (one shot, ≈ 20¢), and keep morphs to objects or places where you can.

## The shots
| Technique | Idea | Still description (the impossible already there) | Motion wording | Suits |
|---|---|---|---|---|
| **Magical realism** | Something impossible in an everyday place, and nobody reacts | "Snow falls gently inside the candlelit penthouse, settling on the piano and the velvet chairs, while Aidan B. plays as if nothing is unusual." | "Snow keeps drifting down indoors as the camera pushes in slowly; he plays on, calm." | Verses and bridges: love making the world strange |
| **Levitating** | People or things float, gravity off | "Aishyla and Aidan B. hover a foot above the floor in a slow-dance embrace, her gown and ponytail floating weightlessly, candles and ornaments also hanging in the air." | "They rise very slowly and turn in the air; the ornaments drift around them. Slow motion." | The climax, falling in love, a dream |
| **Object portal** | A door, mirror or window opens onto another world, and someone steps through | "Aishyla opens the penthouse front door; through it, instead of the hallway, is a sunlit snowy forest at golden hour." | "She steps through the doorway into the forest; the camera follows just behind her." | Moving between acts or places in one shot |
| **Double exposure** | Two images in one frame: a person and a place or a memory | "A double exposure: Aidan B.'s profile in shadow, filled with the glowing snowy city skyline at night." | "A very slow push-in; snow drifts within the skyline inside his silhouette." | Memories, longing, intros. Also doable in the edit (`/edit-effects`) |
| **Morphing** | One thing smoothly becomes another | "A close-up of a snowflake on the window glass." | "The snowflake slowly morphs into a sparkling diamond ring in the same spot, in one continuous shot." | Object to object; a symbol turning into the next scene |
| **Timelapse** | Hours in seconds: the sky turns, the city lights up | "The snowy skyline at dusk from the terrace, the sky still pale blue." | "A timelapse: dusk turns to night, the city lights switch on block by block, clouds race overhead, the camera locked off." | Time passing, the night beginning, the morning after |
| **Mirror shot** | The subject seen in a mirror, window or puddle, the reflection telling more | "Aishyla's reflection in the frosted window, while outside the glass Aidan B. walks up through the snow toward her." | "Focus slowly shifts from her reflection to him outside." | Inner feelings, two people apart, a reveal |
| **Tableau** | Everyone frozen in a staged, painterly picture | "A tableau: the couple and the room frozen in place like a painting, a dancer mid-twirl, a glass mid-pour." | "Everything holds perfectly still; only the candle flames and the snow move. A very slow push-in." | Openers, end frames, a "remember this" beat |
| **Void** | The subject in an empty, endless space | "Aidan B. sings alone in an endless dark space, lit by one warm spotlight, falling snow catching the light around him." | "A slow orbit around him; the snow drifts through the light." | Performance, isolation, a bridge |

## Workflow
1. Pick the moment: a lyric that's a metaphor ("our love will take flight" → levitating; "like a firework in the sky" → fireworks inside the room).
2. Write the still and the motion as in the table, using the scene's wardrobe and palette from `theme.txt`.
3. Draw it as a redraw (`MV_STAGE=redraw MV_REDRAW=N MV_DESC_N=… MV_MOTION_N=…`) to replace a planned shot, or as a new shot (`MV_STAGE=newshot`, see `/face-fix` step 4) or b-roll (`/broll`). About 7¢ for the still: show it to the user before animating (about 13–20¢).
4. Check the animation frame by frame: the magic should hold for the whole shot, and the face should stay the same.
5. Cut it on the beat; a dissolve or light flash in and out (`/transitions`) helps it read as a dream.
