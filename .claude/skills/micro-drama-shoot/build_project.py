"""Build a short-form RustCut project from finished takes: scenes, spoken lines, captions, a music
bed whose first drop lands on a scene cut, intro/outro cards and beat-matched transitions.

  python -I build_project.py spec.json            # builds and saves the project, then checks it
  python -I build_project.py spec.json --plan     # prints the timeline only (no project written)

Free: it only edits a project through the RustCut MCP server (rustcut-mcp.exe; override with the
RUSTCUT_MCP environment variable). RustCut must not have the output file open with unsaved changes.

spec.json (paths absolute; times in seconds)
{
  "name": "Aishyla VLOG Ep4 Hook", "out": "C:/.../Aishyla VLOG Ep4 Hook.rcproj",
  "aspect": "9:16", "fps": 30,
  "scenes": [
    {"video": "C:/.../s1-take1.mp4",
     "lines": [{"audio": "C:/.../s1-l1.mp3", "at": 10.4, "caption": "Tonight, my album drops."}]},
    ...
  ],
  "intro": {"image": "C:/.../card.jpg", "min_seconds": 1.9},     # optional
  "outro": {"image": "C:/.../card2.jpg", "seconds": 3.0},        # optional
  "music": {"path": "C:/.../song.wav", "drop_scene": 1,          # 0-based scene whose start is the drop
            "drop_at": 15.86,                                    # song second of the drop (default: first section start after 8 s)
            "volume": 0.32, "fade_in": 0.5, "fade_out": 2.5},
  "transitions": ["dip_black", "dip_white", "dissolve", "dip_black"],  # intro>s1, s1>s2, ..., last scene>outro
  "caption_seconds": 1.5
}
Scene starts: scenes before the drop scene are trimmed to whole beats so the drop scene starts on
the drop's beat; later scenes end on the last beat that still holds their last spoken line.
A card whose shape is not the project's gets a blurred, zoomed copy of itself as the background
(ffmpeg), so nothing is cropped. Lines are placed at scene start + "at" (seconds into the take).
"""
import base64
import json
import os
import re
import subprocess
import sys
import tempfile

MCP = os.environ.get("RUSTCUT_MCP", r"D:\RustCut\target\release\rustcut-mcp.exe")
SIZES = {"9:16": (1080, 1920), "16:9": (1920, 1080), "1:1": (1080, 1080)}


def probe(path):
    out = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", path], capture_output=True, text=True).stdout.strip()
    return float(out) if out else 0.0


def card_to_aspect(image, aspect, out_dir):
    """Fit a card into the project's frame over a blurred copy of itself."""
    w, h = SIZES[aspect]
    out = os.path.join(out_dir, os.path.splitext(os.path.basename(image))[0] + f"-{aspect.replace(':', 'x')}.png")
    f = (f"[0]split[a][b];[a]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},gblur=sigma=40,eq=brightness=-0.15[bg];"
         f"[b]scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos[fg];[bg][fg]overlay=(W-w)/2:(H-h)/2")
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", image, "-filter_complex", f, "-frames:v", "1", out], check=True)
    return out


class Mcp:
    def __init__(self):
        self.p = subprocess.Popen([MCP], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        self.n = 0
        self.rpc("initialize", {"protocolVersion": "2024-11-05", "capabilities": {}, "clientInfo": {"name": "build_project", "version": "1"}})
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
        self.p.stdin.flush()

    def rpc(self, m, params=None):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": m, "params": params or {}}) + "\n")
        self.p.stdin.flush()
        while True:
            r = json.loads(self.p.stdout.readline())
            if r.get("id") == self.n:
                return r

    def call(self, name, args):
        r = self.rpc("tools/call", {"name": name, "arguments": args})
        res = r.get("result") or {}
        text = (res.get("content") or [{}])[0].get("text") or json.dumps(r)[:300]
        if res.get("isError") or "error" in r:
            sys.exit(f"{name} failed: {text[:300]}")
        return text

    def close(self):
        self.p.kill()


def clip_id(text):
    m = re.search(r'"id":\s*(\d+)', text)
    if not m:
        sys.exit("no clip id in: " + text[:200])
    return int(m.group(1))


def media_ids(text):
    return [int(x) for x in re.findall(r'"media_id":\s*(\d+)', text)]


def analyse_music(m, path):
    """RustCut's own beat analysis of the song at timeline 0 (beats and sections, in song seconds)."""
    m.call("new_project", {"name": "beats", "aspect": "16:9"})
    mid = media_ids(m.call("import_media", {"paths": [path]}))[0]
    cid = clip_id(m.call("add_clip", {"media_id": mid, "start": 0}))
    m.call("detect_beats", {"clip_id": cid})
    tmp = os.path.join(tempfile.mkdtemp(), "beats.rcproj")
    m.call("save_project", {"path": tmp})
    with open(tmp, encoding="utf-8") as f:
        mu = next(iter(json.load(f)["music"].values()))
    return mu["beats"], mu.get("sections", []), mu["bpm"]


def plan(spec, beats, sections, bpm, durs):
    """Timeline numbers. Returns dict with scene (start, dur), intro/outro, music start/source_in."""
    scenes = spec["scenes"]
    mu = spec.get("music") or {}
    n = len(scenes)
    bp = 60.0 / bpm
    intro = spec.get("intro")
    outro = spec.get("outro")
    min_intro = (intro or {}).get("min_seconds", 1.9) if intro else 0.0
    keep = []
    for sc, d in zip(scenes, durs):
        ends = [l["at"] + l.get("seconds", 1.5) + 0.25 for l in sc.get("lines", [])]
        keep.append(min(max(ends) if ends else 0.0, d))
    res = {"scenes": [], "intro": None, "outro": None, "music": None}
    if not mu or not beats:
        t = min_intro
        for d in durs:
            res["scenes"].append((t, d))
            t += d
        end = t
    else:
        drop_at = mu.get("drop_at")
        if drop_at is None:
            after = [s["start"] for s in sections if s.get("start", 0) > 8]
            drop_at = after[0] if after else beats[32]
        kd = min(range(len(beats)), key=lambda i: abs(beats[i] - drop_at))
        ds = min(mu.get("drop_scene", 1), n - 1)
        # scenes before the drop scene: whole beats counted back from the drop
        ks, k = [], kd
        nb = []
        for i in range(ds - 1, -1, -1):
            c = 0
            while k - c - 1 >= 0 and beats[k] - beats[k - c - 1] <= durs[i] + 1e-9:
                c += 1
            nb.append(c)
            k -= c
        k1 = k  # beat index where scene 0 starts
        t0 = min_intro
        off = t0 - beats[k1]  # timeline = song + off
        t = t0
        kk = k1
        for i in range(ds):
            c = nb[ds - 1 - i]
            d = beats[kk + c] - beats[kk]
            res["scenes"].append((t, d))
            t += d
            kk += c
        for i in range(ds, n):
            s = t
            top = s + durs[i]
            cands = [b + off for b in beats if s + keep[i] <= b + off <= top + 1e-9]
            if cands:
                e = cands[-1]
            else:  # no beat leaves room for the last line: take the last beat before the take ends
                early = [b + off for b in beats if b + off <= top + 1e-9]
                e = early[-1] if early else top
                print(f"note: scene {i + 1} ends {s + keep[i] - e:.2f} s inside its last line's padding to stay on a beat")
            res["scenes"].append((s, e - s))
            t = e
        end = t
        res["music"] = (max(off, 0.0), max(-off, 0.0), off)
    if intro:
        res["intro"] = (0.0, res["scenes"][0][0])
    if outro:
        res["outro"] = (end, outro.get("seconds", 3.0))
        end += outro.get("seconds", 3.0)
    res["end"] = end
    res["bp"] = bp
    return res


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    spec = json.load(open(sys.argv[1], encoding="utf-8"))
    plan_only = "--plan" in sys.argv
    scenes = spec["scenes"]
    for sc in scenes:
        for l in sc.get("lines", []):
            l["seconds"] = probe(l["audio"])
    durs = [probe(s["video"]) for s in scenes]
    mu = spec.get("music")
    m = Mcp()
    try:
        beats, sections, bpm = analyse_music(m, mu["path"]) if mu else ([], [], 0.0)
        P = plan(spec, beats, sections, bpm, durs)
        bp = P["bp"] if mu else 0.5
        print(f"BPM {bpm:.1f}" if mu else "no music")
        for i, (s, d) in enumerate(P["scenes"]):
            print(f"scene {i + 1}: {s:7.3f} - {s + d:7.3f}  ({d:.3f} s of {durs[i]:.3f})")
        print(f"intro {P['intro']}  outro {P['outro']}  end {P['end']:.2f}  music start/source_in {P['music'][:2] if P['music'] else None}")
        if plan_only:
            return
        aspect = spec.get("aspect", "9:16")
        work = os.path.join(os.path.dirname(spec["out"]), "cards")
        os.makedirs(work, exist_ok=True)
        m.call("new_project", {"name": spec["name"], "aspect": aspect, "fps": spec.get("fps", 30)})
        paths = [s["video"] for s in scenes]
        line_paths = [l["audio"] for s in scenes for l in s.get("lines", [])]
        cards = []
        if spec.get("intro"):
            cards.append(card_to_aspect(spec["intro"]["image"], aspect, work))
        if spec.get("outro"):
            cards.append(card_to_aspect(spec["outro"]["image"], aspect, work))
        allp = paths + line_paths + cards + ([mu["path"]] if mu else [])
        ids = media_ids(m.call("import_media", {"paths": allp}))
        vid, lin = ids[:len(paths)], ids[len(paths):len(paths) + len(line_paths)]
        rest = ids[len(paths) + len(line_paths):]
        track = []  # main-track clip ids in order
        ci = iter(rest)
        if spec.get("intro"):
            s, d = P["intro"]
            track.append(clip_id(m.call("add_clip", {"media_id": next(ci), "start": 0, "duration": round(d, 4), "track_index": 0})))
        for i, (s, d) in enumerate(P["scenes"]):
            track.append(clip_id(m.call("add_clip", {"media_id": vid[i], "start": round(s, 4), "duration": round(d, 4), "track_index": 0})))
        if spec.get("outro"):
            s, d = P["outro"]
            track.append(clip_id(m.call("add_clip", {"media_id": next(ci), "start": round(s, 4), "duration": round(d, 4), "track_index": 0})))
        k = 0
        for i, sc in enumerate(scenes):
            for l in sc.get("lines", []):
                at = P["scenes"][i][0] + l["at"]
                cid = clip_id(m.call("add_clip", {"media_id": lin[k], "start": round(at, 3)}))
                m.call("set_clip_audio", {"clip_id": cid, "role": "voice"})
                if l.get("caption"):
                    m.call("add_text", {"content": l["caption"], "start": round(at, 3), "duration": spec.get("caption_seconds", 1.5), "preset": "TikTok caption"})
                k += 1
        if mu:
            start, sin, _ = P["music"]
            mc = clip_id(m.call("add_clip", {"media_id": next(ci), "start": round(start, 3)}))
            m.call("set_clip_audio", {"clip_id": mc, "role": "music"})
            m.call("update_clip", {"clip_id": mc, "start": round(start, 3), "source_in": round(sin, 3), "duration": round(P["end"] - start, 3),
                                   "volume": mu.get("volume", 0.32), "fade_in": mu.get("fade_in", 0.5), "fade_out": mu.get("fade_out", 2.5)})
            m.call("detect_beats", {"clip_id": mc})
        kinds = spec.get("transitions", ["dip_black", "dip_white", "dissolve", "dip_black"])
        for j, kind in enumerate(kinds):
            if kind and j + 1 < len(track):
                beats_long = 4 if j + 1 == len(track) - 1 and spec.get("outro") else 2
                m.call("set_transition", {"clip_id": track[j + 1], "kind": kind, "duration": round(beats_long * bp, 4)})
        print(m.call("save_project", {"path": spec["out"]})[:80])
    finally:
        m.close()
    here = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "transitions", "transitions.py")
    if os.path.exists(here):
        print(subprocess.run([sys.executable, "-I", here, "check", spec["out"]], capture_output=True, text=True).stdout)


if __name__ == "__main__":
    main()
