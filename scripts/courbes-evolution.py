"""Courbes d'évolution (étape 5a) en SVG, à partir des stats.csv d'evoluer.

Usage :
    python scripts/courbes-evolution.py target/evo1 docs/preuves-etape-5a

Pour chaque grandeur, une figure : une ligne par réplique, une valeur par
heure simulée (moyenne des relevés de l'heure). Aucune dépendance : la
bibliothèque standard de Python suffit.
"""

import csv
import pathlib
import sys

# Grandeurs tracées : (colonne de stats.csv, titre, nom du fichier).
GRANDEURS = [
    ("cables_actifs_moyens", "Câbles actifs (moyenne de la population)", "cables.svg"),
    ("neurones_caches_moyens", "Neurones cachés (moyenne de la population)", "neurones.svg"),
    ("granules_par_minute_de_vie", "Granules mangées par minute de vie", "granules-par-minute.svg"),
    ("population", "Population", "population.svg"),
    ("rayon_moyen", "Rayon moyen", "rayon.svg"),
]

# Huit teintes bien distinctes (une par réplique).
COULEURS = ["#4e79a7", "#f28e2b", "#e15759", "#76b7b2", "#59a14f", "#edc948", "#b07aa1", "#9c755f"]

LARGEUR, HAUTEUR = 640, 300
MARGE_G, MARGE_D, MARGE_H, MARGE_B = 56, 110, 36, 40


def moyennes_par_heure(chemin, colonne):
    """Moyenne de la colonne pour chaque heure simulée (relevés après 0 s)."""
    sommes, nombres = {}, {}
    with open(chemin, encoding="utf-8") as f:
        for ligne in csv.DictReader(f):
            temps = float(ligne["temps_s"])
            if temps <= 0:
                continue
            heure = int((temps - 1e-6) // 3600) + 1
            sommes[heure] = sommes.get(heure, 0.0) + float(ligne[colonne])
            nombres[heure] = nombres.get(heure, 0) + 1
    return [(h, sommes[h] / nombres[h]) for h in sorted(sommes)]


def figure(series, titre):
    """Texte SVG : une ligne par réplique, heures en abscisse."""
    heures = max(h for s in series.values() for h, _ in s)
    maximum = max(v for s in series.values() for _, v in s) or 1.0
    l = LARGEUR - MARGE_G - MARGE_D
    h = HAUTEUR - MARGE_H - MARGE_B

    def x(heure):
        return MARGE_G + (heure - 1) / max(1, heures - 1) * l

    def y(valeur):
        return MARGE_H + h - valeur / maximum * h

    parties = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{LARGEUR}" height="{HAUTEUR}" '
        f'font-family="sans-serif" font-size="12">',
        f'<rect width="{LARGEUR}" height="{HAUTEUR}" fill="white"/>',
        f'<text x="{MARGE_G}" y="22" font-size="14" font-weight="bold">{titre}</text>',
    ]
    # Graduations horizontales (0, 1/4, 1/2, 3/4, max).
    for k in range(5):
        valeur = maximum * k / 4
        parties.append(f'<line x1="{MARGE_G}" x2="{MARGE_G + l}" y1="{y(valeur):.1f}" y2="{y(valeur):.1f}" stroke="#e5e5e5"/>')
        parties.append(f'<text x="{MARGE_G - 6}" y="{y(valeur) + 4:.1f}" text-anchor="end" fill="#555">{valeur:.3g}</text>')
    for heure in range(1, heures + 1):
        parties.append(f'<text x="{x(heure):.1f}" y="{MARGE_H + h + 16}" text-anchor="middle" fill="#555">{heure}</text>')
    parties.append(f'<text x="{MARGE_G + l / 2:.1f}" y="{HAUTEUR - 6}" text-anchor="middle" fill="#555">heure simulée</text>')
    for rang, (nom, serie) in enumerate(series.items()):
        couleur = COULEURS[rang % len(COULEURS)]
        points = " ".join(f"{x(hh):.1f},{y(v):.1f}" for hh, v in serie)
        parties.append(f'<polyline points="{points}" fill="none" stroke="{couleur}" stroke-width="2"/>')
        yl = MARGE_H + 6 + rang * 18
        parties.append(f'<line x1="{MARGE_G + l + 12}" x2="{MARGE_G + l + 30}" y1="{yl}" y2="{yl}" stroke="{couleur}" stroke-width="3"/>')
        parties.append(f'<text x="{MARGE_G + l + 36}" y="{yl + 4}">{nom}</text>')
    parties.append("</svg>")
    return "\n".join(parties) + "\n"


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(1)
    dossier, sortie = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
    repliques = sorted(dossier.glob("replique-*/stats.csv"), key=lambda p: int(p.parent.name.split("-")[1]))
    if not repliques:
        sys.exit(f"aucun stats.csv dans {dossier}/replique-*/")
    sortie.mkdir(parents=True, exist_ok=True)
    for colonne, titre, fichier in GRANDEURS:
        series = {f"réplique {p.parent.name.split('-')[1]}": moyennes_par_heure(p, colonne) for p in repliques}
        (sortie / fichier).write_text(figure(series, titre), encoding="utf-8")
        print(f"{sortie / fichier}")


if __name__ == "__main__":
    main()
