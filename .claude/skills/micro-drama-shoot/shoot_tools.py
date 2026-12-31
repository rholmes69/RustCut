#!/usr/bin/env python3
"""Helpers for /micro-drama-shoot.

  python -I shoot_tools.py prompt   <series folder> <episode number> <scene number>
  python -I shoot_tools.py dialogue <series folder> <episode number> <scene number> [--dry-run] [--length 14]
  python -I shoot_tools.py storyboard <episode folder> [--aspect Portrait] [--title T] [--res 480p]

prompt:   writes the final video prompt (with the approved storyboard stills added as
          references) to <series>/epNN/prompts/sN.txt and prints the image list, in tag order.
dialogue: speaks the scene's lines with each character's ElevenLabs voice (cached by voice and
          text), places them at their times on one silent track, and writes
          <series>/epNN/audio/sN-dialogue.mp3. --dry-run only counts characters and cost.

storyboard: writes <episode folder>\\clips\\storyboard.json from prompts\\sN.txt and the newest clips\\sN-takeK.mp4,
          so RustCut's right-click Reshoot shows each scene's prompts (it looks for storyboard.json
          beside the clip). Works for any folder with that layout, e.g. a vlog hook.

The ElevenLabs key is read from %APPDATA%\\RustCut\\ai.json and is never printed.
"""
import hashlib, json, os, subprocess, sys, urllib.error, urllib.request
from pathlib import Path

MAX_IMAGES = 9


def load(series, ep):
    series = Path(series)
    cast = json.loads((series / "cast.json").read_text(encoding="utf-8"))
    scenes = json.loads((series / f"ep{int(ep):02d}" / "scenes.json").read_text(encoding="utf-8"))
    return series, cast, scenes


def scene_of(scenes, n):
    for s in scenes["scenes"]:
        if s["n"] == int(n):
            return s
    sys.exit(f"no scene {n}")


def cmd_prompt(series, ep, n):
    series, cast, scenes = load(series, ep)
    sc = scene_of(scenes, n)
    images = list(sc["references"])
    stills = [sh["stills"][-1] for sh in sc["shots"] if sh.get("stills")]
    images += stills
    missing = [i for i in images if not (series / i).is_file()]
    if missing:
        sys.exit("missing files: " + ", ".join(missing))
    if len(images) > MAX_IMAGES:
        sys.exit(f"{len(images)} reference images; Seedance takes at most {MAX_IMAGES}")
    prompt = sc["prompt"]
    if stills:
        first = len(sc["references"]) + 1
        tags = ", ".join(f"@Image{first + i} (shot {i + 1})" for i in range(len(stills)))
        note = f"{tags} {'is the approved storyboard frame' if len(stills) == 1 else 'are the approved storyboard frames'}: match their framing, composition, expressions and lighting."
        if "Nobody else." not in prompt:
            sys.exit("the prompt has no 'Nobody else.' sentence to attach the storyboard note to")
        prompt = prompt.replace("Nobody else.", "Nobody else. " + note, 1)
    out = series / f"ep{int(ep):02d}" / "prompts"
    out.mkdir(exist_ok=True)
    (out / f"s{sc['n']}.txt").write_text(prompt, encoding="utf-8")
    print(f"prompt: {out / ('s' + str(sc['n']) + '.txt')}")
    print("images (tag order): " + ";".join(str(series / i) for i in images))
    print(f"{len(images)} images, {sc['scene_seconds'] if 'scene_seconds' in sc else scenes['scene_seconds']} s")


def settings():
    p = Path(os.environ["APPDATA"]) / "RustCut" / "ai.json"
    return json.loads(p.read_text(encoding="utf-8-sig"))


def tts(key, voice_id, text, model):
    body = json.dumps({"text": text, "model_id": model,
                       "voice_settings": {"stability": 0.5, "similarity_boost": 0.8, "style": 0.0}}).encode()
    req = urllib.request.Request("https://api.elevenlabs.io/v1/text-to-speech/" + voice_id, data=body,
                                 headers={"xi-api-key": key, "Content-Type": "application/json", "Accept": "audio/mpeg"})
    try:
        return urllib.request.urlopen(req, timeout=90).read()
    except urllib.error.HTTPError as e:
        sys.exit(f"ElevenLabs refused the request: HTTP {e.code}")
    except Exception as e:
        sys.exit(f"ElevenLabs request failed: {type(e).__name__}")


def duration(path):
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(path)], capture_output=True, text=True)
    return float(r.stdout.strip())


def cmd_dialogue(series, ep, n, dry, length):
    series, cast, scenes = load(series, ep)
    sc = scene_of(scenes, n)
    cfg = settings()
    key = (cfg.get("elevenlabs_key") or "").strip()
    model = cfg.get("tts_model") or "eleven_multilingual_v2"
    per_char = float(cfg.get("tts_usd_per_char") or 0.00022)
    if not sc["dialogue"]:
        sys.exit("this scene has no dialogue: no audio is needed (the video is made without @Audio1)")
    voices = {c["short"]: c["voice"]["voice_id"] for c in cast["characters"]}
    lines_dir = series / f"ep{int(ep):02d}" / "audio" / "lines"
    lines_dir.mkdir(parents=True, exist_ok=True)
    todo, files = 0, []
    for d in sc["dialogue"]:
        vid = voices.get(d["speaker"])
        if not vid:
            sys.exit(f"{d['speaker']} has no voice in cast.json")
        f = lines_dir / (hashlib.sha1(f"{vid}|{model}|{d['text']}".encode()).hexdigest()[:12] + ".mp3")
        files.append(f)
        if not f.is_file():
            todo += len(d["text"])
    print(f"scene {sc['n']}: {len(sc['dialogue'])} line(s), {todo} new characters, about ${todo * per_char:.3f}")
    if dry:
        return
    if todo:
        if not key or key.startswith("fal_") or any(c in key for c in "\r\n"):
            sys.exit("the ElevenLabs key in RustCut's AI settings is missing or is not an ElevenLabs key")
    for d, f in zip(sc["dialogue"], files):
        if not f.is_file():
            f.write_bytes(tts(key, voices[d["speaker"]], d["text"], model))
    inputs, filt, labels, warn = [], [], [], []
    order = sorted(zip(sc["dialogue"], files), key=lambda x: x[0]["at"])
    for i, (d, f) in enumerate(order):
        inputs += ["-i", str(f)]
        ms = int(round(d["at"] * 1000))
        filt.append(f"[{i}]adelay={ms}:all=1[a{i}]")
        labels.append(f"[a{i}]")
        end = d["at"] + duration(f)
        nxt = order[i + 1][0]["at"] if i + 1 < len(order) else length
        if end > nxt + 0.05:
            warn.append(f"{d['speaker']}'s line ends at {end:.1f}s, after the next one starts at {nxt:.1f}s")
    mix = "".join(labels) + f"amix=inputs={len(labels)}:normalize=0:duration=longest,apad=whole_dur={length}[out]"
    out = series / f"ep{int(ep):02d}" / "audio" / f"s{sc['n']}-dialogue.mp3"
    cmd = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", *inputs, "-filter_complex", ";".join(filt + [mix]), "-map", "[out]", "-t", str(length), "-c:a", "libmp3lame", "-b:a", "192k", str(out)]
    subprocess.run(cmd, check=True)
    for w in warn:
        print("warning:", w)
    print(f"dialogue track: {out} ({duration(out):.1f} s)")


def cmd_storyboard(ep_dir, aspect, title, res):
    import re
    ep = Path(ep_dir)
    shots = []
    for pf in sorted((ep / "prompts").glob("s[0-9]*.txt"), key=lambda p: int(re.sub(r"\D", "", p.stem))):
        n = int(re.sub(r"\D", "", pf.stem))
        text = pf.read_text(encoding="utf-8").strip()
        timed = [l for l in text.splitlines() if re.match(r"\d+s to \d+s:", l)]
        takes = sorted((q for q in (ep / "clips").glob(f"s{n}-take*.mp4") if re.fullmatch(rf"s{n}-take\d+", q.stem)), key=lambda q: q.stem)
        stills = sorted((ep / "stills").glob(f"s{n}-shot1*.*")) if (ep / "stills").is_dir() else []
        stills = [p for p in stills if p.suffix.lower() in (".jpg", ".jpeg", ".png") and "prompt" not in p.name]
        secs = duration(takes[-1]) if takes else 15.0
        shots.append({"description": f"Scene {n} ({secs:.0f} s). Timed shots: " + " | ".join(timed) if timed else f"Scene {n}",
                      "motion": text, "caption": "", "seconds": secs, "frame": str(stills[0]) if stills else None,
                      "approved": True, "video": str(takes[-1]) if takes else None, "no_lead": False})
    if not shots:
        sys.exit(f"no prompts\\sN.txt in {ep}")
    cast = []
    cj = ep.parent / "cast.json"
    if cj.exists():
        for c in json.loads(cj.read_text(encoding="utf-8")).get("characters", []):
            if c.get("name") and c.get("sheet"):
                cast.append({"name": c["name"], "photo": str(ep.parent / c["sheet"])})
    sb = {"brief": title, "aspect": aspect, "title": title, "style": "Photorealistic cinematic footage, shallow depth of field.",
          "script": (ep / "script.md").read_text(encoding="utf-8") if (ep / "script.md").exists() else "", "music": "",
          "shots": shots, "dir": str(ep / "clips"), "spent": 0.0, "cast": cast}
    if res:
        sb["resolution"] = res
    out = ep / "clips" / "storyboard.json"
    out.write_text(json.dumps(sb, indent=2), encoding="utf-8")
    print(f"wrote {out} ({len(shots)} shots). Reopen the project; right-click a clip > Reshoot shows the prompts.")


def main():
    a = sys.argv[1:]
    if a and a[0] == "storyboard" and len(a) >= 2:
        opt = lambda k, d: a[a.index(k) + 1] if k in a else d
        cmd_storyboard(a[1], opt("--aspect", "Portrait"), opt("--title", Path(a[1]).name), opt("--res", ""))
        return
    if len(a) < 4 or a[0] not in ("prompt", "dialogue"):
        sys.exit(__doc__)
    dry = "--dry-run" in a
    length = 14.0
    if "--length" in a:
        length = float(a[a.index("--length") + 1])
    if a[0] == "prompt":
        cmd_prompt(a[1], a[2], a[3])
    else:
        cmd_dialogue(a[1], a[2], a[3], dry, length)


if __name__ == "__main__":
    main()
