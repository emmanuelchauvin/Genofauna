"""Courbes d'évolution (étapes 5a, 5b et 5c) en SVG, à partir des stats.csv d'evoluer.

Usage :
    python scripts/courbes-evolution.py target/evo1 docs/preuves-etape-5a

Avec les colonnes de l'étape 5b (prédation), le script trace aussi la
population de chaque classe, le régime moyen, le rayon moyen des
herbivores, et la répartition du régime au fil des heures (une carte :
heures en abscisse, tranches de régime en ordonnée, toutes répliques
confondues).

Avec les colonnes de l'étape 5c (bandes nord, milieu, sud), il trace aussi
la population des herbivores et des carnivores dans chaque bande, et le
rayon moyen des herbivores au nord et au sud. Si le monde a des fourrés
(deuxième passage de la 5c), il trace les herbivores et les granules qui
sont à l'intérieur. Avec la croissance des petits (quatrième passage de la
5c), il trace les herbivores et les carnivores juvéniles, et la part des
créatures tuées qui étaient juvéniles, heure par heure.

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

# Grandeurs de l'étape 5b, tracées si stats.csv les contient.
GRANDEURS_5B = [
    ("population_herbivores", "Population : herbivores", "population-herbivores.svg"),
    ("population_omnivores", "Population : omnivores", "population-omnivores.svg"),
    ("population_carnivores", "Population : carnivores", "population-carnivores.svg"),
    ("regime_moyen", "Régime moyen (0 = herbivore pur, 1 = carnivore pur)", "regime-moyen.svg"),
    ("rayon_moyen_herbivores", "Rayon moyen des herbivores", "rayon-herbivores.svg"),
]

# Grandeurs de l'étape 5c (bandes), tracées si stats.csv les contient.
GRANDEURS_5C = [
    (f"{bande}_population_{classe}", f"Population : {nom_classe}, bande {bande}", f"population-{classe}-{bande}.svg")
    for classe, nom_classe in [("herbivores", "herbivores"), ("carnivores", "carnivores")]
    for bande in ["nord", "milieu", "sud"]
] + [
    (f"{bande}_rayon_moyen_herbivores", f"Rayon moyen des herbivores, bande {bande}", f"rayon-herbivores-{bande}.svg")
    for bande in ["nord", "sud"]
]

# Étape 5c, deuxième passage (refuges) : seulement si le monde a des fourrés
# (colonne non nulle dans au moins une réplique).
GRANDEURS_REFUGES = [
    ("herbivores_dans_fourres", "Herbivores dans les fourrés", "population-dans-fourres.svg"),
    ("granules_dans_fourres", "Granules dans les fourrés", "granules-dans-fourres.svg"),
]

# Étape 5c, croissance des petits : seulement s'il y a des juvéniles
# (colonne non nulle dans au moins une réplique).
GRANDEURS_CROISSANCE = [
    ("juveniles_herbivores", "Herbivores juvéniles", "juveniles-herbivores.svg"),
    ("juveniles_carnivores", "Carnivores juvéniles", "juveniles-carnivores.svg"),
]

# Huit teintes bien distinctes (une par réplique).
COULEURS = ["#4e79a7", "#f28e2b", "#e15759", "#76b7b2", "#59a14f", "#edc948", "#b07aa1", "#9c755f"]

LARGEUR, HAUTEUR = 640, 300
MARGE_G, MARGE_D, MARGE_H, MARGE_B = 56, 110, 36, 40


def colonne_non_nulle(repliques, colonne):
    """La colonne vaut-elle autre chose que 0 dans au moins une réplique ?"""
    for chemin in repliques:
        with open(chemin, encoding="utf-8") as f:
            if any(float(ligne[colonne]) != 0 for ligne in csv.DictReader(f)):
                return True
    return False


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


def parts_par_heure(chemin, partie, tout):
    """Pour deux colonnes cumulées, la part des nouveaux « tout » de chaque
    heure qui sont aussi des « partie » (heures sans nouveau « tout » : pas
    de point)."""
    fin_d_heure = {}
    with open(chemin, encoding="utf-8") as f:
        for ligne in csv.DictReader(f):
            temps = float(ligne["temps_s"])
            heure = int((temps - 1e-6) // 3600) + 1 if temps > 0 else 0
            fin_d_heure[heure] = (float(ligne[partie]), float(ligne[tout]))
    points = []
    precedent = fin_d_heure.get(0, (0.0, 0.0))
    for heure in sorted(h for h in fin_d_heure if h > 0):
        p, t = fin_d_heure[heure]
        if t > precedent[1]:
            points.append((heure, (p - precedent[0]) / (t - precedent[1])))
        precedent = (p, t)
    return points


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


def carte_regime(repliques):
    """Texte SVG : part des créatures dans chaque tranche de régime, par
    heure simulée, toutes répliques confondues (plus foncé = plus nombreux)."""
    tranches = [f"regime_{t}" for t in range(10)]
    totaux = {}
    for chemin in repliques:
        for t, colonne in enumerate(tranches):
            for heure, valeur in moyennes_par_heure(chemin, colonne):
                totaux.setdefault(heure, [0.0] * 10)[t] += valeur
    heures = max(totaux)
    l = LARGEUR - MARGE_G - MARGE_D
    h = HAUTEUR - MARGE_H - MARGE_B
    cl, ch = l / heures, h / 10
    parties = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{LARGEUR}" height="{HAUTEUR}" '
        f'font-family="sans-serif" font-size="12">',
        f'<rect width="{LARGEUR}" height="{HAUTEUR}" fill="white"/>',
        f'<text x="{MARGE_G}" y="22" font-size="14" font-weight="bold">'
        f"Répartition du régime (part des créatures, toutes répliques)</text>",
    ]
    for heure in range(1, heures + 1):
        valeurs = totaux.get(heure, [0.0] * 10)
        somme = sum(valeurs) or 1.0
        for t in range(10):
            part = valeurs[t] / somme
            # Blanc (0 %) à rouge sombre (100 %), en racine pour voir les petites parts.
            k = part ** 0.5
            r, g, b = int(255 - 115 * k), int(255 - 235 * k), int(255 - 235 * k)
            x = MARGE_G + (heure - 1) * cl
            y = MARGE_H + (9 - t) * ch
            parties.append(f'<rect x="{x:.1f}" y="{y:.1f}" width="{cl + 0.5:.1f}" height="{ch + 0.5:.1f}" fill="rgb({r},{g},{b})"/>')
        parties.append(f'<text x="{MARGE_G + (heure - 0.5) * cl:.1f}" y="{MARGE_H + h + 16}" text-anchor="middle" fill="#555">{heure}</text>')
    for t in range(0, 11, 2):
        y = MARGE_H + (10 - t) * ch
        parties.append(f'<text x="{MARGE_G - 6}" y="{y + 4:.1f}" text-anchor="end" fill="#555">{t / 10:.1f}</text>')
    parties.append(f'<text x="{MARGE_G + l / 2:.1f}" y="{HAUTEUR - 6}" text-anchor="middle" fill="#555">heure simulée</text>')
    parties.append(f'<text x="{MARGE_G + l + 12}" y="{MARGE_H + 10}">régime</text>')
    parties.append(f'<text x="{MARGE_G + l + 12}" y="{MARGE_H + 28}" fill="#555">en ordonnée ;</text>')
    parties.append(f'<text x="{MARGE_G + l + 12}" y="{MARGE_H + 46}" fill="#555">foncé = beaucoup</text>')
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
    with open(repliques[0], encoding="utf-8") as f:
        colonnes = next(csv.reader(f))
    grandeurs = GRANDEURS + [g for g in GRANDEURS_5B + GRANDEURS_5C if g[0] in colonnes]
    grandeurs += [g for g in GRANDEURS_REFUGES if g[0] in colonnes and colonne_non_nulle(repliques, g[0])]
    croissance = [g for g in GRANDEURS_CROISSANCE if g[0] in colonnes and colonne_non_nulle(repliques, g[0])]
    grandeurs += croissance
    for colonne, titre, fichier in grandeurs:
        series = {f"réplique {p.parent.name.split('-')[1]}": moyennes_par_heure(p, colonne) for p in repliques}
        (sortie / fichier).write_text(figure(series, titre), encoding="utf-8")
        print(f"{sortie / fichier}")
    if croissance and "tuees_juveniles" in colonnes:
        series = {
            f"réplique {p.parent.name.split('-')[1]}": parts_par_heure(p, "tuees_juveniles", "morts_tuees")
            for p in repliques
        }
        fichier = sortie / "tuees-juveniles.svg"
        fichier.write_text(figure(series, "Part des créatures tuées qui étaient juvéniles"), encoding="utf-8")
        print(f"{fichier}")
    if "regime_0" in colonnes:
        (sortie / "regime-repartition.svg").write_text(carte_regime(repliques), encoding="utf-8")
        print(f"{sortie / 'regime-repartition.svg'}")


if __name__ == "__main__":
    main()
