"""Refait docs/apercu-visuel.html et les schémas des deux applis.

    python docs/outils/planche.py

Les couleurs et les mesures sont lues dans src/theme.rs : la planche ne peut pas mentir.
DotReader est pris dans le dossier voisin ../dotreader, s'il existe.
"""
import re
from html import escape
from pathlib import Path

ICI = Path(__file__).resolve().parents[2]
LECTEUR = ICI.parent / "dotreader"


def palettes(theme):
    s = theme.read_text(encoding="utf8")
    r = {}
    for nom, corps in re.findall(r"const (\w+): Pal = Pal \{(.*?)\n\};", s, re.S):
        r[nom] = {k: "#" + v for k, v in re.findall(r"(\w+): hex\(0x(\w{6})\)", corps)}
    return r


def jetons(theme, module):
    bloc = re.search(r"pub mod %s \{(.*?)\n\}" % module, theme.read_text(encoding="utf8"), re.S)[1]
    return {k: float(v) for k, v in re.findall(r"pub const (\w+): f32 = ([\d.]+);", bloc)}


def contraste(a, b):
    def lum(c):
        v = [int(c[i : i + 2], 16) / 255 for i in (1, 3, 5)]
        v = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in v]
        return 0.2126 * v[0] + 0.7152 * v[1] + 0.0722 * v[2] + 0.05
    a, b = lum(a), lum(b)
    return max(a, b) / min(a, b)


# ---------- schémas ----------

COL, LARG, GAUCHE = 172, 148, 118
COULOIR, BOITE = 112, 62


def schema(titre, couloirs, boites, fleches, colonnes, haut):
    """boites : clé → (colonne, couloir, titre, note, sorte) ; fleches : (points, pointillé, texte)."""
    w, h = GAUCHE + colonnes * COL + 12, haut + len(couloirs) * COULOIR + 14
    o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" role="img" aria-label="{escape(titre)}" font-family="Barlow, Bahnschrift, \'Segoe UI\', sans-serif">',
         '<defs><marker id="f" viewBox="0 0 10 10" refX="8" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M1.5 1.5 8.5 5 1.5 8.5Z" fill="#c63d00" stroke="#c63d00" stroke-width="1.5" stroke-linejoin="round"/></marker></defs>',
         f'<rect width="{w}" height="{h}" rx="16" fill="#e9e9e6"/>']
    for i, c in enumerate(couloirs):
        y = haut + i * COULOIR
        o.append(f'<rect x="12" y="{y}" width="{w - 24}" height="{COULOIR - 10}" rx="12" fill="#f4f4f1"/>')
        for j, l in enumerate(c.split("|")):
            o.append(f'<text x="26" y="{y + 47 + j * 16}" font-size="13" font-weight="600" fill="#66665f">{escape(l)}</text>')
    for pts, tirets, texte in fleches:
        d = "M" + " L".join(f"{x} {y}" for x, y in pts)
        o.append(f'<path d="{d}" fill="none" stroke="#c63d00" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"{" stroke-dasharray=\'5 5\'" if tirets else ""} marker-end="url(#f)"/>')
        if texte:
            (x1, y1), (x2, _) = pts[1], pts[2]
            o.append(f'<text x="{(x1 + x2) / 2}" y="{y1 - 7}" text-anchor="middle" font-size="12" fill="#66665f">{escape(texte)}</text>')
    for col, couloir, t, note, sorte in boites.values():
        x, y = GAUCHE + col * COL, haut + couloir * COULOIR + (COULOIR - 10 - BOITE) / 2
        fond, encre, second = {"accent": ("#ff4f00", "#111111", "#111111"), "nuit": ("#121212", "#f0f0ea", "#b4b4ae")}.get(sorte, ("#fafaf8", "#141414", "#66665f"))
        o.append(f'<rect x="{x}" y="{y + 2.5}" width="{LARG}" height="{BOITE}" rx="12" fill="#c4c4bf"/><rect x="{x}" y="{y}" width="{LARG}" height="{BOITE}" rx="12" fill="{fond}"/>')
        o.append(f'<text x="{x + LARG / 2}" y="{y + 27}" text-anchor="middle" font-size="14" font-weight="600" fill="{encre}">{escape(t)}</text>')
        o.append(f'<text x="{x + LARG / 2}" y="{y + 45}" text-anchor="middle" font-size="12" fill="{second}">{escape(note)}</text>')
    return "\n".join(o) + "\n</svg>\n"


def relie(boites, haut):
    def bord(cle, cote):
        col, couloir = boites[cle][:2]
        x, y = GAUCHE + col * COL, haut + couloir * COULOIR + (COULOIR - 10 - BOITE) / 2
        return {"g": (x - 3, y + BOITE / 2), "d": (x + LARG, y + BOITE / 2), "h": (x + LARG / 2, y - 3), "b": (x + LARG / 2, y + BOITE + 3)}[cote]

    def f(a, ca, b, cb, tirets=False, texte="", par=None):
        p, q = bord(a, ca), bord(b, cb)
        if par is not None:  # détour par une hauteur donnée
            pts = [p, (p[0], par), (q[0], par), q]
        elif p[0] == q[0] or p[1] == q[1]:
            pts = [p, q]
        else:  # un seul coude
            pts = [p, (q[0], p[1]), q] if ca in "gd" else [p, (p[0], q[1]), q]
        return pts, tirets, texte
    return f


def trajet_morceau():
    b = {
        "action": (0, 0, "Action", "clic, menu, touche", "accent"),
        "index": (1, 0, "App::play_index", "choisit le morceau", ""),
        "load": (2, 0, "Player::load", "génération + 1", ""),
        "source": (2, 1, "Ouvre la source", "fichier ou yt-dlp", ""),
        "decode": (3, 1, "AudioDecoder", "symphonia", ""),
        "poll": (3, 0, "Player::poll", "à chaque image", ""),
        "sink": (4, 2, "Sink + Tap", "copie le signal", ""),
        "son": (3, 2, "Carte son", "cpal", "nuit"),
        "visu": (5, 0, "Visualiseur", "écran à points", "nuit"),
    }
    f = relie(b, 46)
    return schema("Trajet d'un morceau, du clic à la carte son", ["Interface", "Chargement", "Audio"], b, [
        f("action", "d", "index", "g"), f("index", "d", "load", "g"), f("load", "b", "source", "h"), f("source", "d", "decode", "g"),
        f("decode", "h", "poll", "b"), f("poll", "d", "sink", "h"), f("sink", "g", "son", "d"), f("sink", "d", "visu", "b"),
        f("poll", "h", "index", "h", True, "Sink vide : morceau suivant", 28)], 6, 46)


def trajet_article():
    b = {
        "actu": (0, 0, "App::actualise", "au plus 6 à la fois", "accent"),
        "lit": (0, 1, "reseau::lit_flux", "télécharge", ""),
        "lu": (1, 1, "Lecture du flux", "RSS, Atom, encodage", ""),
        "recoit": (1, 0, "App::recoit", "par un canal", ""),
        "fusion": (2, 0, "modele::fusionne", "sans doublon", ""),
        "cache": (2, 2, "articles.json", "200 par flux", ""),
        "blocs": (3, 0, "texte::blocs", "HTML vers blocs", ""),
        "complet": (3, 1, "complet", "si c'est un extrait", ""),
        "dessin": (4, 0, "lecture::article", "dessine le texte", "nuit"),
        "images": (4, 1, "images", "télécharge, décode", ""),
        "dossier": (4, 2, "images/", "200 Mo au plus", ""),
        "css": (5, 0, "css::Feuille", "règles de l'utilisateur", ""),
        "reg": (5, 2, "reglages.json", "propre à la machine", ""),
    }
    f = relie(b, 12)
    return schema("Trajet d'un article, du flux à l'écran", ["Interface", "Autres threads", "Disque"], b, [
        f("actu", "b", "lit", "h"), f("lit", "d", "lu", "g"), f("lu", "h", "recoit", "b"), f("recoit", "d", "fusion", "g"),
        f("fusion", "b", "cache", "h"), f("fusion", "d", "blocs", "g"), f("complet", "h", "blocs", "b"), f("blocs", "d", "dessin", "g"),
        f("images", "h", "dessin", "b"), f("dossier", "h", "images", "b"), f("reg", "h", "css", "b"), f("css", "g", "dessin", "d")], 6, 12)


# ---------- icônes : mêmes points que src/app/icones.rs et src/dessin.rs ----------

L = 'fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"'
P = 'fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linejoin="round"'
ICONES = [
    ("lecture", f'<path {P} d="M-4.5-8.5 10.5 0-4.5 8.5Z"/>'),
    ("pause", '<rect x="-7.5" y="-9" width="5" height="18" rx="1.8" fill="currentColor"/><rect x="2.5" y="-9" width="5" height="18" rx="1.8" fill="currentColor"/>'),
    ("suivant", f'<path {P} d="M-6.5-6 3.6 0-6.5 6Z"/><rect x="5.5" y="-7.5" width="3" height="15" rx="1.5" fill="currentColor"/>'),
    ("fermer", f'<path {L} d="M-4-4 4 4M-4 4 4-4"/>'),
    ("ajouter", f'<path {L} d="M-4.5 0H4.5M0-4.5V4.5"/>'),
    ("menu", f'<path {L} d="M-6.5-4.5H6.5M-6.5 0H6.5M-6.5 4.5H6.5"/>'),
    ("déplier", f'<path {L} d="M-4-2 0 2 4-2"/>'),
    ("exporter", f'<path {L} d="M0-6.5V2.4M-3.2-.8 0 2.4 3.2-.8M-6.5 2.8V6.5H6.5V2.8"/>'),
    ("plus tard", f'<path {L} d="M-4.5-6.5H4.5V6.5L0 2.5-4.5 6.5Z"/>'),
    ("plein écran", f'<path {L} d="M-1.7-5.5H-5.5V-1.7M1.7-5.5H5.5V-1.7M-1.7 5.5H-5.5V1.7M1.7 5.5H5.5V1.7"/>'),
]

NOMS = {"body": "boîtier", "panel": "panneau", "key": "touche", "key_shadow": "ombre", "ombre": "ombre", "key_down": "survol", "survol": "survol", "ink": "texte", "lire": "texte d'article", "dim": "texte secondaire",
        "line": "filet", "accent": "accent", "accent_texte": "accent, en texte", "on_accent": "sur l'accent", "sur_accent": "sur l'accent", "disp_bg": "écran", "dot_on": "point allumé", "dot_off": "point éteint", "dot_dim": "point atténué"}


def theme_html(appli, nom, p):
    sur = p.get("on_accent") or p["sur_accent"]
    lignes = []
    for k, v in p.items():
        if k not in NOMS or (k == "accent_texte" and v == p["accent"]):
            continue
        c = contraste(v, p["body"]) if k in ("ink", "lire", "dim", "accent_texte") else contraste(v, p["accent"]) if v == sur and k in ("on_accent", "sur_accent") else None
        lignes.append(f'<li><i style="background:{v}"></i><span>{NOMS[k]}</span><code>{v}</code><b>{f"{c:.1f}".replace(".", ",") if c else ""}</b></li>')
    ombre = "" if p["body"] < "#8" else f"box-shadow:0 2.5px 0 {p.get('key_shadow') or p['ombre']};"
    bord = f"border:1px solid {p['line']};" if not ombre else ""
    return f'''<section class="theme" style="background:{p['body']};color:{p['ink']};--dim:{p['dim']};--line:{p['line']}">
<h3>{appli} <span>{nom.lower().capitalize()}</span></h3>
<div class="touches"><b style="background:{p['key']};{ombre}{bord}">Aa</b><b style="background:{p['accent']};color:{sur};{ombre}">▶</b><em style="background:{p['ink']};color:{p['body']}">Choisi</em><em style="border:1px solid {p['line']}">Autre</em></div>
<ul>{"".join(lignes)}</ul></section>'''


def page():
    t1, t2 = ICI / "src/theme.rs", LECTEUR / "src/theme.rs"
    themes = [("DotPlayer", n, p) for n, p in palettes(t1).items()]
    corps, rond = jetons(t1, "corps"), jetons(t1, "rond")
    if t2.exists():
        themes += [("DotReader", n, p) for n, p in palettes(t2).items()]
        corps = dict(sorted({**corps, **jetons(t2, "corps")}.items(), key=lambda e: e[1]))
    n = lambda v: f"{v:g}".replace(".", ",")
    roles = {"ETIQUETTE": "étiquettes en capitales, durées", "NOTE": "texte secondaire, compteurs", "COURANT": "listes, explications", "TEXTE": "boutons, réglages, noms des flux", "SECTION": "titres de section", "PAGE": "titres de page"}
    usages = {"PETIT": "vignettes, cases, entrées de menu", "MOYEN": "lignes, champs, petites touches", "TOUCHE": "grandes touches, menus", "PANNEAU": "écran, panneaux, fenêtres"}
    article = f"<h2>Trajet d'un article (DotReader)</h2><div class='schema'>{trajet_article()}</div>" if t2.exists() else ""
    return f'''<!doctype html>
<html lang="fr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>DotPlayer et DotReader : design system</title>
<style>
*{{box-sizing:border-box}}body{{margin:0;padding:48px clamp(20px,5vw,72px) 80px;background:#f4f4f1;color:#141414;font:16px/1.5 Barlow,Bahnschrift,"Segoe UI",sans-serif}}
h1{{font-size:28px;line-height:1.2;margin:0 0 8px}}h2{{font-size:20px;margin:56px 0 16px}}h3{{font-size:15px;margin:0 0 14px}}h3 span{{color:var(--dim);font-weight:400}}p{{max-width:68ch;margin:0 0 12px;color:#4b4b46}}
code{{font:12px "IBM Plex Mono",Consolas,monospace}}
.themes{{display:grid;grid-template-columns:repeat(auto-fill,minmax(270px,1fr));gap:16px}}.theme{{border-radius:{n(rond["PANNEAU"])}px;padding:20px;outline:1px solid #d2d2cd}}
.touches{{display:flex;gap:8px;align-items:center;margin-bottom:16px}}.touches b{{width:44px;height:40px;border-radius:{n(rond["TOUCHE"])}px;display:grid;place-items:center;font-size:15px}}.touches b+b{{width:56px}}.touches em{{font-style:normal;font-size:14px;padding:5px 12px;border-radius:99px}}
ul{{list-style:none;margin:0;padding:0;font-size:14px}}li{{display:grid;grid-template-columns:18px 1fr auto 34px;gap:10px;align-items:center;padding:4px 0;border-top:1px solid var(--line)}}li i{{width:18px;height:18px;border-radius:6px;box-shadow:inset 0 0 0 1px #8886}}li code{{color:var(--dim)}}li b{{text-align:right;font-weight:600;font-size:12px}}
.rangee{{display:flex;flex-wrap:wrap;gap:12px 32px;align-items:end}}.rangee div{{display:grid;gap:6px}}.rangee small{{color:#66665f;font-size:14px;max-width:22ch}}
.carre{{width:88px;height:64px;background:#fafaf8;box-shadow:0 2.5px 0 #c4c4bf}}.icones{{display:grid;grid-template-columns:repeat(auto-fill,minmax(96px,1fr));gap:12px}}.icones div{{background:#fafaf8;border-radius:12px;box-shadow:0 2.5px 0 #c4c4bf;padding:14px 6px 10px;text-align:center;font-size:14px}}.icones svg{{width:48px;height:48px;display:block;margin:0 auto 4px}}
.schema{{overflow-x:auto}}.schema svg{{display:block;max-width:100%;height:auto}}img{{max-width:100%;height:auto;border-radius:12px}}
</style></head><body>
<h1>Design system de DotPlayer et DotReader</h1>
<p>Deux appareils de la même famille : mêmes gris, mêmes arrondis, mêmes traits. Chaque appli garde sa couleur d'accent. Page faite par <code>docs/outils/planche.py</code> à partir de <code>src/theme.rs</code>.</p>
<h2>Couleurs</h2>
<p>Le nombre à droite est le contraste avec le fond. Un texte doit atteindre 4,5. L'accent vif sert aux touches et aux repères ; pour écrire, on prend « accent, en texte ». DotPlayer le calcule, car l'accent s'y choisit librement.</p>
<div class="themes">{"".join(theme_html(*t) for t in themes)}</div>
<h2>Corps de texte</h2>
<div class="rangee">{"".join(f'<div><span style="font-size:{n(v).replace(",", ".")}px;line-height:1.2">Écouter, lire</span><code>{k} {n(v)}</code><small>{roles[k]}</small></div>' for k, v in corps.items())}</div>
<h2>Arrondis</h2>
<div class="rangee">{"".join(f'<div><span class="carre" style="border-radius:{n(v)}px"></span><code>{k} {n(v)}</code><small>{usages[k]}</small></div>' for k, v in rond.items())}</div>
<h2>Icônes</h2>
<p>Traits de 1,5 px aux bouts ronds, formes pleines aux coins adoucis. Elles sont dessinées par le code, sans fichier d'image.</p>
<div class="icones">{"".join(f'<div><svg viewBox="-14 -14 28 28" aria-hidden="true">{d}</svg>{nom}</div>' for nom, d in ICONES)}</div>
<h2>DotPlayer dans ses trois thèmes</h2>
<img src="images/themes.png" alt="DotPlayer en Clair, Sombre et Phosphore">
<h2>Trajet d'un morceau (DotPlayer)</h2>
<div class="schema">{trajet_morceau()}</div>
{article}
</body></html>
'''


def ecrit(f, s):
    f.write_text(s, encoding="utf8", newline="\n")
    print(f)


ecrit(ICI / "docs/images/trajet-morceau.svg", trajet_morceau())
ecrit(ICI / "docs/apercu-visuel.html", page())
if LECTEUR.exists():
    ecrit(LECTEUR / "docs/captures/trajet-article.svg", trajet_article())
