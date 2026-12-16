"""Vérifie les pieds des essais (solidcraft-cli plugin test --out DIR) contre un calcul à part :
le volume (le tronc de cône ou de carré arrondi, moins le creux du patin, le puits ou le logement
et le trou ; la tige filetée entre son cylindre plein et ce cylindre moins ses filets),
l'encombrement, et la place laissée : une vis, sa tête, un écrou, un patin un peu plus petits que
leur logement n'y touchent rien ; un écrou plus large que son logement le heurte.

    python outils/verifier.py <cli> <dossier des essais>
"""
import json
import math

import numpy as np
import subprocess
import sys
from pathlib import Path

CLI, DIR = sys.argv[1], Path(sys.argv[2])
TESTS = Path(__file__).resolve().parent.parent / "plugins" / "pieds" / "tests"
DEFAULTS = {"shape": "round", "height": 20.0, "top": 30.0, "bottom": 26.0, "fix": "screw", "screw_d": 4.0, "thread": "M6", "rod_l": 15.0, "pad": False, "inside": "full", "wall": 2.0, "profile": "tapered", "width": 30.0}
# Les règles du plugin, redites ici.
THREADS = {"M3": (3.0, 0.5, 5.5, 2.4), "M4": (4.0, 0.7, 7.0, 3.2), "M5": (5.0, 0.8, 8.0, 4.7), "M6": (6.0, 1.0, 10.0, 5.2), "M8": (8.0, 1.25, 13.0, 6.8), "M10": (10.0, 1.5, 16.0, 8.4)}
PLAY, THREAD_PLAY, HEAD_PLAY, WELL_PLAY, OVER_HEAD, OVER_NUT = 0.3, 0.2, 0.4, 0.6, 2.0, 3.0
PAD_DEPTH, PAD_RIM, CORNER = 1.5, 2.0, 3.0
WALL, TOP = 1.6, 2.0


def case(name):
    c = json.loads((TESTS / f"{name}.json").read_text(encoding="utf-8"))
    p = {k[:-3] if k.endswith("_en") else k: v for k, v in c["params"].items() if k != "lang"}
    p = {**DEFAULTS, **p}
    if p["profile"] == "straight":
        p["top"] = p["bottom"] = p["width"]
    if p["inside"] == "hollow":
        p["pad"] = False
    return p


def cavity(p):
    """Le volume du creux : le contour intérieur (les flancs moins la paroi, à l'horizontale), sous
    le cône à 45° du plafond, moins le fût ; compté tranche par tranche."""
    H, t, b, w = p["height"], p["top"], p["bottom"], p["wall"]
    d, pitch, s, m = THREADS[p["thread"]]
    inner = {"screw": 2 * p["screw_d"] + HEAD_PLAY + WELL_PLAY, "nut": (s + PLAY) / math.cos(math.radians(30)), "rod": d}.get(p["fix"], 0.0)
    boss = inner / 2 + WALL if inner else 0.0
    apex = H - max(TOP, w)
    dz = 0.02 if p["shape"] == "round" else 0.1
    zs = np.arange(dz / 2, apex, dz)
    grow = (t - b) / 2 * zs / H
    reach = apex - zs
    if p["shape"] == "round":
        r = np.minimum(b / 2 - w + grow, reach)
        return float(np.sum(np.where(r > boss, math.pi * (r * r - boss * boss), 0.0)) * dz)
    corner = min(min(t, b) / 10, CORNER)
    cb = corner + max(0.0, (b - t) / 2)
    rc0 = max(cb - w, max(0.0, (b - t) / 2) + 0.05)
    step = 0.04
    g = np.arange(step / 2, max(t, b) / 2 + 1, step)
    X, Y = np.meshgrid(g, g)
    R = np.hypot(X, Y)
    total = 0.0
    for z, gr, re in zip(zs, grow, reach):
        h, rc = b / 2 - w + gr, rc0 + gr
        k = h - rc
        in_sq = (X <= h) & (Y <= h) & ~((X > k) & (Y > k) & (np.hypot(X - k, Y - k) > rc))
        total += np.count_nonzero(in_sq & (R <= re) & (R >= boss)) * step * step * 4 * dz
    return total


def expected(p):
    H, t, b = p["height"], p["top"], p["bottom"]
    if p["shape"] == "round":
        body = math.pi * H / 3 * ((b / 2) ** 2 + b * t / 4 + (t / 2) ** 2)
    else:
        c_top = min(min(t, b) / 10, CORNER) + max(0.0, (t - b) / 2)  # le coin suit le flanc
        c_bot = min(min(t, b) / 10, CORNER) + max(0.0, (b - t) / 2)
        area = lambda s, c: s * s - (4 - math.pi) * c * c
        body = H / 6 * (area(b, c_bot) + 4 * area((b + t) / 2, (c_bot + c_top) / 2) + area(t, c_top))
    under = PAD_DEPTH if p["pad"] else 0.0
    v = body - (cavity(p) if p["inside"] == "hollow" else 0.0)
    if p["pad"]:
        v -= math.pi * ((b - 2 * PAD_RIM) / 2) ** 2 * PAD_DEPTH
    d, pitch, s, m = THREADS[p["thread"]]
    low = high = v
    info = {}
    if p["fix"] == "screw":
        hole, head = p["screw_d"] + PLAY, 2 * p["screw_d"] + HEAD_PLAY
        seat = (head - hole) / 2 + OVER_HEAD
        floor = H - seat
        well = head + WELL_PLAY
        r, R = hole / 2, head / 2
        hc = R - r
        sink = math.pi * r * r * seat + math.pi * hc / 3 * (R * R + R * r + r * r) - math.pi * r * r * hc
        v -= math.pi * (well / 2) ** 2 * (floor - under) + sink
        low = high = v
        info = {"floor": floor, "hole": hole, "head": head, "well": well}
    elif p["fix"] == "nut":
        flats = s + PLAY
        floor = H - OVER_NUT
        v -= math.sqrt(3) / 2 * flats * flats * (floor - under) + math.pi * ((d + PLAY) / 2) ** 2 * OVER_NUT
        low = high = v
        info = {"floor": floor, "flats": flats, "hole": d + PLAY, "d": d, "s": s}
    elif p["fix"] == "rod":
        L = p["rod_l"]
        high = v + math.pi * (d / 2) ** 2 * L
        # Les filets ôtent au plus l'anneau de leur profondeur (0,61 pas) plus le jeu.
        low = v + math.pi * (d / 2 - 0.62 * pitch - THREAD_PLAY) ** 2 * L
        info = {"rod": L}
    else:
        low = high = v
    return low, high, info


fails = 0


def check(label, got, want, tol):
    global fails
    ok = abs(got - want) <= tol
    fails += not ok
    print(f"  {'ok ' if ok else 'ÉCHEC'} {label} : {got:.3f} (attendu {want:.3f} ± {tol:.3f})")


def overlaps(design, objects, tag):
    """Pour chaque objet ajouté seul au dessin, le volume qu'il partage avec le pied, en mm³."""
    found = []
    for i, cmds in enumerate(objects):
        path = DIR / f"_{tag}{i}.json"
        path.write_text(json.dumps({"commands": cmds + [{"command": "inspect.interference", "params": {}}]}), encoding="utf-8")
        out = DIR / f"_{tag}{i}.out.json"
        r = subprocess.run([CLI, "run", str(path), "--in", str(design), "--results", "--quiet", "--json-out", str(out)], capture_output=True, text=True, encoding="utf-8")
        if r.returncode:
            raise SystemExit(f"{design}: {r.stderr}")
        res = json.loads(out.read_text(encoding="utf-8"))
        steps = res if isinstance(res, list) else res["results"]
        total = 0.0
        for s in steps:
            s = s.get("result", s) if isinstance(s, dict) else s
            if isinstance(s, dict) and "interferences" in s:
                total = sum(x["volume_mm3"] for x in s["interferences"])
        found.append(total)
    return found


def rod(r, z0, z1, name="objet"):
    return [{"command": "solid.cylinder", "params": {"radius": r, "height": z1 - z0, "base": [0, 0, z0], "axis": [0, 0, 1], "operation": "new", "name": name}}]


for design in sorted(DIR.glob("*.sc")):
    p = case(design.stem)
    print(design.stem)
    low, high, info = expected(p)
    ev = DIR / f"{design.stem}.eval.json"
    r = subprocess.run([CLI, "eval", str(design), "--json-out", str(ev), "--quiet"], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{design.stem}: {r.stderr}")
    bodies = json.loads(ev.read_text(encoding="utf-8"))["bodies"]
    check("nombre de corps", len(bodies), 1, 0)
    b = bodies[0]
    vol = b["volume_mm3"]
    if low == high:
        check("volume (mm³)", vol, low, max(low * 5e-4, 0.5))
    else:
        check("volume entre la tige pleine et la tige sans ses filets (mm³), filets creusés", float(low - 0.5 <= vol <= high - 5), 1.0, 0)
    lo, hi = b["bbox"]["min"], b["bbox"]["max"]
    wide = max(p["top"], p["bottom"])
    check("largeur", hi[0] - lo[0], wide, 0.02)
    check("profondeur", hi[1] - lo[1], wide, 0.02)
    check("dessous à z = 0", lo[2], 0.0, 0.001)
    check("hauteur (et la tige)", hi[2], p["height"] + info.get("rod", 0.0), 0.01)
    H = p["height"]
    tests, labels = [], []
    if p["fix"] == "screw":
        tests += [rod(p["screw_d"] / 2, info["floor"] - 0.5, H + 5), rod((info["head"] - HEAD_PLAY) / 2, 0.0, info["floor"] - 0.01)]
        labels += ["la vis passe sans toucher", "sa tête entre dans le puits sans toucher"]
    if p["fix"] == "nut":
        tests += [rod(info["d"] / 2, info["floor"] - 0.5, H + 5), rod(info["s"] / 2, 0.0, info["floor"] - 0.01)]
        labels += ["la vis passe sans toucher", "l'écrou (son cercle sur plat) entre sans toucher"]
    if p["pad"]:
        tests += [rod((p["bottom"] - 2 * PAD_RIM) / 2 - 0.2, -0.5, PAD_DEPTH - 0.01)]
        labels += ["le patin entre dans son creux sans toucher"]
    if tests:
        got = overlaps(design, tests, "place")
        for label, g in zip(labels, got):
            check(label, g, 0.0, 1e-6)
    if p["fix"] == "nut":
        got = overlaps(design, [rod(info["flats"] / 2 + 0.1, 0.0, info["floor"] - 0.01)], "large")
        check("un cercle plus large que le logement le heurte", float(got[0] > 0.001), 1.0, 0)

print("Tout est bon." if not fails else f"{fails} échec(s).")
sys.exit(1 if fails else 0)
