# Worked example: Forever With U v2 (Aidan B. feat. Aishyla)

Gothic R&B thriller, 5:05.5 with a 52.4 s cold open (timeline = song time + 52.4). Sound tracks: Audio 2, Audio 3, and Audio 4 (created by RustCut when the others were busy). The song is on Audio 1 and was never touched. The credit counter showed "moved 0" for every run except the female growl (45), but that was its lag: over the session it climbed from 1,736 to 2,028 of 363,000 as it caught up.

| Moment (timeline) | File | Hit in file | Placed | Volume / fades | Notes |
|---|---|---|---|---|---|
| Elevator doors meet, 3:32.89 | elevator-doors-close.mp3 | 0.2 s | 3:32.69, 1.3 s, Audio 3 | 1.0, in 0.05, out 0.5 | the rumble runs 0.9 s into the next shot |
| Mr. H's steps in the lobby, 3:33.55 and 3:34.25 | lobby-footsteps.mp3 | steps at 0.45, 1.15, 1.95 s | 3:33.1 (the cut), 1.79 s, Audio 2 | 1.0, out 0.2 | foot plants found at 8 fps; faint heels behind him for Crystal |
| Crystal recoils from the crucifix | vampire-hiss.mp3 (reused) | 0 s | 0.25 s after each crucifix cut | 1.0 first, 0.8 repeats | three cuts of the same shot |
| Crash zoom on the crucifix | crucifix-ring.mp3 | 0.35 s | so the hit lands at source 1.45 s | 1.0 / 0.8, out 0.4 | |
| Whip pan into black | whip-whoosh.mp3 | 0.15 s | source 3.0 s | 1.0 / 0.8 | only in cuts that include the pan |
| Crystal's eyes glow in the arrest, 4:30.3 | eye-glow-hum.mp3 | swell | 4:30.2 to the cut | 2.5 (quiet drone), in 0.3, out 0.4 | glow drawn with ffmpeg, eye positions measured at 5 times |
| Glowing handcuffs, 4:28.6–4:29.8 | cuffs-glow.mp3 | pulses | from the cut, 1.3 s, Audio 4 (new track) | 1.3, in 0.1, out 0.35 | the existing lock click stays on top |
| Police lights behind Mr. H | police-radio.mp3 | — | with the "dispatch" overlay, 3.42 s | 0.9, in 0.15, out 0.4 | lights make no sound, so radio chatter from the cars |
| The pair lift off, 4:12.7 | flight-rise.mp3 | 0.5 s | 4:12.2, 4.28 s | 1.3, out 0.6 | wind tail was quiet; offered a building version |
| Bursting through the roof, 4:15.3 | roof-shatter.mp3 | 0–0.3 s | 4:15.3, 2 s (cut a blip at 2.9 s) | 0.9, out 0.5 | the hole is already in the frame; said so |
| Crystal knocks Aidan into the glass | crystal-strike.mp3 | 0 s | 4:12.25, slam on the cut at 4:12.33 | 0.85, out 0.3 | the blow falls between two shots; shatter already at 4:12.4 |
| Aishyla dives, then tackles | aishyla-dive.mp3, tackle-slam.mp3 | 0.5–0.7 s / 0 s | whoosh peaks just before the cut; slam on the cut | 0.8 / 0.85 | the quieter old impact layers under the slam |
| Crystal's fangs snap, 4:21.98 | fangs-extend.mp3 | 0 s | 4:21.98, 1.3 s | 0.8, out 0.3 | dark: a blade snick, wet crunch, low stinger |
| Crystal's eyes flash, 4:23.2 | eye-glow-hum.mp3 (reused) | swell | 4:22.95, 2.3 s | 2.5, in 0.3, out 0.5 | ties both glowing-eye moments together |
| Aishyla's fangs, 4:26.25 | aishyla-fangs.mp3 | 0–0.4 s | 4:26.25, 1.3 s | 0.8, out 0.3 | bright silvery shing, so she sounds different from Crystal |
| Aishyla's growl | aishyla-growl-female.mp3 (replaced vampire-growl.mp3) | front-loaded | same clip, replace_media | 0.7, out 0.3 | the first growl read as male; the prompt said "clearly feminine… unmistakably a woman" |
| Aishyla's eyes glow, 4:27.8 | aishyla-eyes-glow.mp3 | 0.3 s | 4:27.55, 1.3 s | 0.9, in 0.1, out 0.4 | warm chime swell, hero not villain |

Lessons:
- Check RustCut before every edit; it was reopened mid-task once (stopped before saving, asked, redid it).
- `add_clip` on a busy track silently moved a clip to the next track once and created "Audio 4" once; always read `track_index` back.
- Generated "whoosh then hit" prompts often come back as a single hit; time from the measured peak, not the prompt.
