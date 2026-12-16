"""Fait les images du plugin avec de vrais pieds construits par lui et rendus par SolidCraft :

- les images de la liste « Intérieur » (interieur-plein.png, interieur-creux.png), en coupe ;
- les images de la liste « Forme » (plugins/pieds/pictures/forme-rond.png, forme-carre.png) et
  de la liste « Fixation » (fixation-vis.png, fixation-ecrou.png, fixation-tige.png,
  fixation-aucune.png), posées sur une carte claire (512 × 384, carte #f4f6f9, bord #c3cdd9) :
  le pied en bleu ; pour la fixation, un quart du pied ôté pour montrer l'intérieur, la vis ou
  l'écrou en gris ; aucun texte, elles servent dans les deux langues ; toutes sans les traits des
  arêtes ;
- l'image de présentation (images/couverture.png) : des pieds de formes, de tailles et de couleurs
  différentes.

    python outils/images.py <solidcraft-cli> <paquet du plugin (dossier)> <dossier de travail>
"""
import json
import math
import shutil
import subprocess
import sys
from pathlib import Path

from PIL import Image, ImageDraw

CLI, PACKAGE, WORK = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3])
ROOT = Path(__file__).resolve().parent.parent
W, H = 512, 384
CARD, EDGE = (0xF4, 0xF6, 0xF9), (0xC3, 0xCD, 0xD9)
GREY, BLUE = "#b4bec9", "#5aa8e6"
DEFAULTS = {"shape": "round", "height": 20.0, "top": 30.0, "bottom": 26.0, "fix": "screw", "screw_d": 4.0, "thread": "M6", "rod_l": 15.0}
THREADS = {"M3": (3.0, 5.5, 2.4), "M4": (4.0, 7.0, 3.2), "M5": (5.0, 8.0, 4.7), "M6": (6.0, 10.0, 5.2), "M8": (8.0, 13.0, 6.8), "M10": (10.0, 16.0, 8.4)}

PROFILES = {"profil-droit": {"fix": "none", "profile": "straight", "width": 30}, "profil-conique": {"fix": "none"}}
SHAPES = {"forme-rond": {"fix": "none"}, "forme-carre": {"shape": "square", "fix": "none"}}
INSIDES = {"interieur-plein": {"height": 30, "top": 36, "bottom": 40, "screw_d": 6}, "interieur-creux": {"height": 30, "top": 36, "bottom": 40, "screw_d": 6, "inside": "hollow"}}
FIXES = {"fixation-vis": {"screw_d": 6}, "fixation-ecrou": {"fix": "nut"}, "fixation-aucune": {"fix": "none"}}

# Chaque pied : ses réglages, sa place (x, y) sur la table et sa couleur.
SCENE = [
    ({"height": 40, "top": 45, "bottom": 34, "fix": "none"}, -120, 40, 0),
    ({"shape": "square", "height": 25, "top": 40, "bottom": 40, "fix": "none"}, -45, 45, 1),
    ({"height": 15, "top": 30, "bottom": 36, "fix": "none"}, 25, 45, 2),
    ({"shape": "square", "height": 50, "top": 30, "bottom": 22, "fix": "none"}, 90, 40, 3),
    ({"height": 12, "top": 26, "bottom": 34, "fix": "none"}, -125, -35, 4),
    ({"shape": "square", "height": 18, "top": 24, "bottom": 30, "fix": "none"}, -55, -35, 5),
    ({"height": 30, "top": 22, "bottom": 30, "fix": "none"}, 15, -35, 6),
    ({"shape": "square", "height": 14, "top": 36, "bottom": 30, "fix": "none"}, 85, -35, 7),
]

COLOURS = ["#3a6fc4", "#c8372d", "#5aa469", "#f2c14e", "#f28c38", "#7b5ea7", "#2f9c95", "#3b3b3b"]


def darker(colour, f=0.82):
    v = [int(colour[i:i + 2], 16) for i in (1, 3, 5)]
    return "#" + "".join(f"{round(c * f):02x}" for c in v)


def cli(*args):
    r = subprocess.run([CLI, *map(str, args)], capture_output=True, text=True, encoding="utf-8")
    if r.returncode:
        raise SystemExit(f"{args[:3]}: {r.stderr or r.stdout}")
    return r.stdout


def build(cases):
    """Construit les pieds avec le plugin (ses essais servent de recettes)."""
    plugin = WORK / "plugin"
    shutil.rmtree(plugin, ignore_errors=True)
    shutil.copytree(PACKAGE, plugin)
    tests = plugin / "tests"
    shutil.rmtree(tests, ignore_errors=True)
    tests.mkdir()
    for name, params in cases.items():
        (tests / f"{name}.json").write_text(json.dumps({"entry": "pied", "description": name, "params": params, "expect": {}}), encoding="utf-8")
    out = WORK / "dessins"
    shutil.rmtree(out, ignore_errors=True)
    cli("plugin", "test", plugin, "--out", out)
    return out


def bodies(design):
    ev = design.with_suffix(".eval.json")
    cli("eval", design, "--json-out", ev, "--quiet")
    return [b["name"] for b in json.loads(ev.read_text(encoding="utf-8"))["bodies"]]


def threads(d, h):
    """Les filets de la vis grise, pris sur sa tige au-dessus du pied, pour qu'elle se lise comme une vis."""
    a = math.radians(-120)
    return {"command": "solid.thread", "params": {"face": [round(d / 2 * math.cos(a), 4), round(d / 2 * math.sin(a), 4), h + 4],
                                                   "designation": f"M{d:g}", "modeled": True, "name": "filets"}}


def cutaway(design, params):
    """Le même dessin, un quart du pied ôté (x > 0, y < 0), avec la vis ou l'écrou en gris."""
    p = {**DEFAULTS, **params}
    foot = bodies(design)[0]
    h, wide = p["height"], max(p["top"], p["bottom"])
    commands = [{"command": "solid.box", "params": {"length": wide, "width": wide, "height": h + 1, "corner": [0, -wide, -1],
                 "operation": "cut", "targets": [foot], "name": "quart"}}]
    if p["fix"] == "screw":
        d = p["screw_d"]
        hole, head = d + 0.3, 2 * d + 0.4
        floor = h - ((head - hole) / 2 + 2.0)
        commands += [
            {"command": "solid.cone", "params": {"diameter": 2 * d, "top_diameter": d, "height": d / 2, "base": [0, 0, floor + 0.2], "operation": "new", "body_name": "Objet tete"}},
            {"command": "solid.cylinder", "params": {"diameter": d, "height": h + 8 - floor - 0.2 - d / 2, "axis": "Z", "base": [0, 0, floor + 0.2 + d / 2], "operation": "new", "body_name": "Objet vis"}},
            threads(d, h),
        ]
    elif p["fix"] == "nut":
        d, s, m = THREADS[p["thread"]]
        floor = h - 3.0
        commands += [
            {"command": "sketch.create", "params": {"plane": "XY", "name": "ecrou"}},
            {"command": "sketch.polygon.circumscribed", "params": {"sketch": "ecrou", "center": [0, 0], "diameter": s, "sides": 6, "angle": 0}},
            {"command": "solid.extrude", "params": {"sketch": "ecrou", "distance": m, "start_offset": floor - m, "operation": "new", "body_name": "Objet ecrou"}},
            {"command": "solid.cylinder", "params": {"diameter": d, "height": h + 8 - (floor - m), "axis": "Z", "base": [0, 0, floor - m], "operation": "new", "body_name": "Objet vis"}},
            threads(d, h),
        ]
    script = WORK / f"{design.stem}-coupe.json"
    script.write_text(json.dumps({"commands": commands}), encoding="utf-8")
    out = design.with_name(f"{design.stem}-coupe.sc")
    cli("run", script, "--in", design, "--save", out, "--quiet")
    return out


def colour_of(name, colour):
    return GREY if name.startswith("Objet") else colour


def snapshot(design, raw, args, colours):
    """Rend le dessin sans les traits des arêtes : le moteur de capture les dessine toujours. Un
    second rendu, tout blanc, les montre seuls (un trait plus sombre que ce qui l'entoure) ; ces
    points prennent la couleur voisine dans le rendu en couleurs."""
    from PIL import ImageChops, ImageFilter
    cli("snapshot", design, "--out", raw, *args, *colours)
    white = raw.with_name(raw.stem + "-blanc.png")
    names = [c.split(":color=")[0] for c in colours[1::2]]
    cli("snapshot", design, "--out", white, *args, *sum((["--body", f"{n}:color=#ffffff"] for n in names), []))
    img = Image.open(raw).convert("RGBA")
    lum = Image.open(white).convert("RGBA")
    grey = lum.convert("L")
    around = grey.filter(ImageFilter.MaxFilter(5))
    edges = ImageChops.subtract(around, grey).point(lambda v: 255 if v > 28 else 0)
    edges = ImageChops.multiply(edges, img.getchannel("A").point(lambda v: 255 if v > 250 else 0))
    edges = edges.filter(ImageFilter.MaxFilter(3))
    # La couleur voisine : le rendu en couleurs dont les traits sont effacés, puis étalé.
    rgb = img.convert("RGB")
    fill = rgb.filter(ImageFilter.MedianFilter(7))
    rgb.paste(fill, (0, 0), edges)
    out = rgb.convert("RGBA")
    out.putalpha(img.getchannel("A"))
    out.save(raw)


def card(raw, out, scale):
    """Pose le rendu sur la carte, à l'échelle donnée."""
    img = Image.open(raw).convert("RGBA")
    img = img.crop(img.getbbox())
    img = img.resize((round(img.width * scale), round(img.height * scale)), Image.LANCZOS)
    s = 3  # carte dessinée en grand puis réduite, pour des bords nets
    big = Image.new("RGBA", (W * s, H * s), (0, 0, 0, 0))
    d = ImageDraw.Draw(big)
    d.rounded_rectangle((3 * s, 3 * s, (W - 3) * s, (H - 3) * s), radius=26 * s, fill=CARD + (255,), outline=EDGE + (255,), width=3 * s)
    base = big.resize((W, H), Image.LANCZOS)
    base.alpha_composite(img, ((W - img.width) // 2, (H - img.height) // 2))
    base.save(out)


def pictures():
    render(SHAPES, False, {"target": [0, 0, 10], "yaw": -0.6, "pitch": 0.5, "distance": 120})
    render(PROFILES, False, {"target": [0, 0, 10], "yaw": -0.6, "pitch": 0.3, "distance": 165})
    render(FIXES, True, {"target": [0, 0, 14], "yaw": -0.85, "pitch": 0.42, "distance": 130})
    render(INSIDES, True, {"target": [0, 0, 16], "yaw": -0.85, "pitch": 0.3, "distance": 150})


def render(cases, cut, camera):
    """Les images d'une liste, toutes à la même échelle ; coupées pour la fixation."""
    designs = build(cases)
    raws = {}
    for name, params in cases.items():
        design = designs / f"{name}.sc"
        if cut:
            design = cutaway(design, params)
        colours = []
        for b in bodies(design):
            colours += ["--body", f"{b}:color={colour_of(b, BLUE)}"]
        raw = WORK / f"{name}-brut.png"
        snapshot(design, raw, ["--width", 1200, "--height", 1200, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent", "--quality", "fine"], colours)
        raws[name] = raw
    boxes = [Image.open(r).getbbox() for r in raws.values()]
    scale = min(min((W - 60) / (b[2] - b[0]), (H - 50) / (b[3] - b[1])) for b in boxes)
    for name, raw in raws.items():
        out = ROOT / "plugins" / "pieds" / "pictures" / f"{name}.png"
        card(raw, out, scale)
        print(out)


def cover():
    cases = {f"pied-{n + 1}": params for n, (params, *_) in enumerate(SCENE)}
    designs = build(cases)
    colours, inserts, feet, seen = [], [], [], set()
    for n, (params, x, y, colour) in enumerate(SCENE):
        name = f"pied-{n + 1}"
        design = designs / f"{name}.sc"
        inserts.append({"command": "component.insert_design", "params": {"path": str(design), "name": name, "to_matrix": [1, 0, 0, x, 0, 1, 0, y, 0, 0, 1, 0]}})
        for b in bodies(design):
            assert b not in seen, f"deux corps s'appellent {b} : changez une cote"
            seen.add(b)
            colours += ["--body", f"{b}:color={colour_of(b, COLOURS[colour])}"]
        p = {**DEFAULTS, **params}
        s = p["bottom"]
        feet.append({"command": "solid.box", "params": {"length": s, "width": s, "height": 0.05, "center": [x, y, 0.025], "operation": "new", "body_name": f"Ombre {n + 1}"}})
    scene = WORK / "scene.json"
    scene.write_text(json.dumps({"commands": inserts}), encoding="utf-8")
    saved = WORK / "scene.sc"
    cli("run", scene, "--save", saved, "--quiet")
    camera = {"target": [-15, 5, 15], "yaw": -0.35, "pitch": 0.55, "distance": 400}
    size = ["--width", 3200, "--height", 2000, "--camera", json.dumps(camera), "--no-grid", "--no-axes", "--transparent"]
    raw = WORK / "scene.png"
    snapshot(saved, raw, [*size, "--quality", "ultra"], colours)
    shadows = WORK / "ombres.json"
    shadows.write_text(json.dumps({"commands": feet}), encoding="utf-8")
    shade = WORK / "ombres.png"
    cli("snapshot", shadows, "--out", shade, *size, *sum((["--body", f"{f['params']['body_name']}:color=#000000"] for f in feet), []))
    # Les ombres : les empreintes, floues, sous les pieds.
    from PIL import ImageFilter
    img = Image.open(raw).convert("RGBA")
    mask = Image.open(shade).convert("RGBA").getchannel("A").filter(ImageFilter.GaussianBlur(22))
    shadow = Image.new("RGBA", img.size, (40, 50, 65, 0))
    shadow.putalpha(mask.point(lambda v: round(v * 0.42)))
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    layer.alpha_composite(shadow)
    layer.alpha_composite(img)
    # Serrée sur les pieds, avec une marge, sur un fond clair dégradé, en 1600 × 1000.
    layer = layer.crop(layer.getbbox())
    cw, chh = 1600, 1000
    k = min((cw * 0.9) / layer.width, (chh * 0.86) / layer.height)
    layer = layer.resize((round(layer.width * k), round(layer.height * k)), Image.LANCZOS)
    bg = Image.new("RGBA", (cw, chh))
    d = ImageDraw.Draw(bg)
    top, bottom = (0xF4, 0xF6, 0xF9), (0xD6, 0xDD, 0xE6)
    for y in range(chh):
        f = y / (chh - 1)
        d.line([(0, y), (cw, y)], fill=tuple(round(a + (b - a) * f) for a, b in zip(top, bottom)) + (255,))
    bg.alpha_composite(layer, ((cw - layer.width) // 2, (chh - layer.height) // 2))
    out = ROOT / "images" / "couverture.png"
    bg.convert("RGB").save(out)
    print(out)


if __name__ == "__main__":
    WORK.mkdir(parents=True, exist_ok=True)
    if "--couverture" not in sys.argv:
        pictures()
    cover()
