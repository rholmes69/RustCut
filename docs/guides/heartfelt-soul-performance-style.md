# Heartfelt soul belter: performance style

A heartfelt soul ballad performance: confessional verses with a hand on the chest, belted choruses with closed eyes, and an anthemic, uplifting bridge. Cleaned from a director's analysis of a reference R&B video.

The source of truth is [assets/performance-styles/heartfelt-soul.json](../../assets/performance-styles/heartfelt-soul.json), which RustCut loads into the HeyGen lip-sync window (Genre: 🎭 Heartfelt soul belter). This page is a readable copy for pasting into the Reshoot window.

## Locked scene blocks

Use one for every shot of the song. Close-up prompts use the first, medium prompts the second.

**Close-up (chest up):**

```text
What the new shot shows:
Chest-up three-quarter close-up of Aishyla singing in a vintage soul performance setting, with exactly the same face and hairstyle as in the reference: long dark-brown wavy hair with caramel highlights, a middle part and sculpted baby-hair edges, small gold hoop earrings. She wears a structured cream linen top (not denim, not satin) with a delicate gold chain necklace resting at her collarbone; soft natural glam makeup with glossy berry lips, sculpted brows and a subtle sheen of perspiration at her temple. A vintage chrome cage microphone on a stand sits softly blurred below her chin, out of the line of her mouth. In the soft-focus background, moody velvet stage drapes hang behind warm amber tungsten practical lamps scattering into buttery bokeh. Warm amber, honey and mahogany midtones, soft golden rim light tracing her cheekbone, jawline and shoulder. 50mm, T1.8, shallow depth of field, shot on ARRI Alexa 35, filmic colour, subtle film grain, photorealistic skin texture, no readable text or logos.
```

**Medium (waist up, both hands in frame):**

```text
What the new shot shows:
Medium shot, waist up, of Aishyla singing in a vintage soul performance setting, with exactly the same face and hairstyle as in the reference: long dark-brown wavy hair with caramel highlights, a middle part and sculpted baby-hair edges, small gold hoop earrings. She wears a structured cream linen top (not denim, not satin) with a delicate gold chain necklace; soft natural glam makeup with glossy berry lips and a subtle sheen at her temple. Both hands and forearms are fully in frame. A vintage chrome cage microphone on a stand stands at chest height beside her, out of the line of her mouth. Moody velvet stage drapes and warm amber tungsten practical lamps glow in soft-focus bokeh behind her. Warm amber, honey and mahogany midtones, soft golden rim light on her face and shoulders. 50mm, T1.8, shallow depth of field, shot on ARRI Alexa 35, filmic colour, subtle film grain, photorealistic skin texture, no readable text or logos.
```

## The 10 prompts

| # | Section | Title | Movement | Framing |
|---|---|---|---|---|
| 1 | verse | Hand-to-chest confession | small | close-up |
| 2 | verse | Rhythmic lyric punctuation | medium | close-up |
| 3 | verse | Wistful gaze and shoulder sway | small | close-up |
| 4 | chorus | Sustained belt, eyes closed | big | close-up |
| 5 | chorus | Both hands over the heart | medium | close-up |
| 6 | chorus | Open-arm release | big | medium |
| 7 | chorus | Chin drop and smolder | medium | close-up |
| 8 | bridge | Raised fist on the beat | big | medium |
| 9 | bridge | Forward lean, gritty conviction | big | medium |
| 10 | bridge | Breakthrough smile | medium | medium |

Each prompt has two versions:
- **HeyGen motion prompt:** body and face acting only. The audio drives the mouth.
- **Seedance direction:** tied to the clip's lyrics. RustCut fills in `<line 1>`, `<line 2>`, `<last line>` and `<held word>`.

### 1. Verse: Hand-to-chest confession (close-up)

**HeyGen motion prompt:**

```text
Leans slightly toward the camera and presses one open palm flat against her collarbone; inner brows knit together in quiet vulnerability, eyes narrowing softly on the hurt words; small nods mark the rhythm as she looks back into the lens. Face stays toward the camera, hand below her chin.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she leans slightly toward the lens and presses one open palm flat against her collarbone; on "<line 2>" her inner brows knit together and her eyes narrow softly with candid emotion; on "<last line>" small nods mark the rhythm as she looks back into the lens. Mouth fully visible, the microphone below her chin, her hand never in front of her face. Subtle handheld breathing camera, no zoom.
```

### 2. Verse: Rhythmic lyric punctuation (close-up)

**HeyGen motion prompt:**

```text
One hand rises to chest height and marks the phrasing with small, graceful finger gestures; her head tilts gently to the side, inner brows lifting with sincerity, eyes locked on the lens; a soft breath in between lines. The hand stays below her chin.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" one hand rises to chest height and marks the phrasing with small, graceful finger gestures; on "<line 2>" her head tilts gently to the side, inner brows lifting with sincerity, eyes locked on the lens; she takes a soft breath before "<last line>". Mouth fully visible, the hand below her chin. Subtle handheld breathing camera, no zoom.
```

### 3. Verse: Wistful gaze and shoulder sway (close-up)

**HeyGen motion prompt:**

```text
Her shoulders sway slowly with the groove; she glances down with half-lidded eyes, then looks back up into the lens, eyes glossy and earnest; a faint frown forms between her brows on the poignant words and releases as her chin dips.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" her shoulders sway slowly with the groove and she glances down with half-lidded eyes; on "<line 2>" she looks back up into the lens, eyes glossy and earnest, a faint frown between her brows; on "<last line>" the frown releases as her chin dips. Mouth fully visible. Subtle handheld breathing camera, no zoom.
```

### 4. Chorus: Sustained belt, eyes closed (close-up)

**HeyGen motion prompt:**

```text
Takes a deep breath, chest rising, then lifts her chin slightly as she holds the note; inner brows draw together and her eyes close through the vibrato, a faint tremor in her jaw; on the release she lowers her chin, opens her eyes and looks softly into the lens. Face stays toward the camera, shoulders relaxed.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she breathes in, chest rising; on the held word "<held word>" she lifts her chin slightly, inner brows drawn together, eyes closed through the vibrato, neck and collarbone visibly engaged; on "<last line>" she lowers her chin and opens her eyes to the lens. Mouth fully visible, the microphone below her chin, no hands in front of her face. Subtle handheld breathing camera, no zoom.
```

### 5. Chorus: Both hands over the heart (close-up)

**HeyGen motion prompt:**

```text
Brings both hands to rest over her heart, fingers spread against her collarbone, shoulders drawing gently inward; after the held line her eyes open with pleading emotion, brows lifted; her chest rises and falls softly between lines. Hands stay below her chin.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she brings both hands to rest over her heart, fingers spread against her collarbone, shoulders drawing gently inward; after "<line 2>" her eyes open with pleading emotion, brows lifted; her chest rises and falls softly before "<last line>". Mouth fully visible, hands below her chin. Subtle handheld breathing camera, no zoom.
```

### 6. Chorus: Open-arm release (medium)

**HeyGen motion prompt:**

```text
Opens both arms slowly out from her sides at waist height as her chest expands and her chin lifts slightly toward the light; her eyes close on the run, then open with a warm, steady gaze into the lens; a gentle side-to-side sway rides the beat. Both hands stay fully in frame.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she opens both arms slowly out from her sides at waist height, chest expanding, chin lifting slightly toward the light; her eyes close on "<held word>"; on "<last line>" they open with a warm, steady gaze into the lens as a gentle sway rides the beat. Mouth fully visible, both hands fully in frame. Smooth, slow Steadicam drift, no zoom.
```

### 7. Chorus: Chin drop and smolder (close-up)

**HeyGen motion prompt:**

```text
Coming off the held note she lowers her chin smoothly and rolls her shoulders back; half-lidded eyes settle on the lens with quiet intensity; a small, assured smile at the end of the line.
```

**Seedance direction:**

```text
Continuous single take, no cuts. Coming off "<line 1>" she lowers her chin smoothly and rolls her shoulders back; on "<line 2>" half-lidded eyes settle on the lens with quiet intensity; a small, assured smile at the end of "<last line>". Mouth fully visible. Subtle handheld breathing camera, no zoom.
```

### 8. Bridge: Raised fist on the beat (medium)

**HeyGen motion prompt:**

```text
Raises one hand above shoulder height in a loose fist and pumps it gently on the beat, leaning her torso into each phrase; her brows lift with urgent conviction; her head moves with the rhythm but her face stays toward the camera and her hair stays off her face.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she raises one hand above shoulder height in a loose fist and pumps it gently on the beat; on "<line 2>" she leans her torso into the phrase, brows lifting with urgent conviction; on "<last line>" her head moves with the rhythm, face toward the camera, hair off her face. Mouth fully visible, the raised hand never in front of her face. Subtle handheld camera, no zoom.
```

### 9. Bridge: Forward lean, gritty conviction (medium)

**HeyGen motion prompt:**

```text
Bends slightly forward from the waist, one hand resting on the microphone stand at chest height, the other gesturing toward the camera on the strongest words; her brows knit and her jaw sets on the gritty runs; one slow, deliberate blink before she looks straight into the lens.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she bends slightly forward from the waist, one hand resting on the microphone stand at chest height; on "<line 2>" the other hand gestures toward the camera, brows knit, jaw set on the gritty run; one slow, deliberate blink, then on "<last line>" she looks straight into the lens. Mouth fully visible, the stand below her chin. Subtle handheld camera, no zoom.
```

### 10. Bridge: Breakthrough smile (medium)

**HeyGen motion prompt:**

```text
Lifts her chin slightly with her eyes closed as a genuine smile breaks through, one open hand rising slowly to shoulder height; then she lowers her gaze back to the lens with shining eyes and relaxed shoulders on the last ad-lib. Face stays toward the camera.
```

**Seedance direction:**

```text
Continuous single take, no cuts. On "<line 1>" she lifts her chin slightly with her eyes closed as a genuine smile breaks through, one open hand rising slowly to shoulder height; on "<last line>" she lowers her gaze back to the lens with shining eyes and relaxed shoulders. Mouth fully visible, the hand never in front of her face. Gentle handheld breathing camera, no zoom.
```
