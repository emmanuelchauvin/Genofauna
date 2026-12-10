"""Diagnostic du bilan d'énergie des prédateurs (étape 5c), à partir des
fichiers bilans-carnivores.csv écrits par « genofauna-lab evoluer ».

Usage :
    python scripts/bilan-predateurs.py target/diagnostic

Pour chaque période (pendant le plancher des prédateurs, jusqu'à 8 h ;
après ; et les 30 dernières minutes avant la disparition du dernier
carnivore de chaque réplique), toutes répliques confondues, le script
donne :
- le nombre de carnivores relevés et comment ils ont fini (faim, tués,
  vivants à la fin) ;
- la part de ceux qui ont gagné plus qu'ils n'ont dépensé, et la part des
  gains qui revient aux 10 % meilleurs chasseurs ;
- la répartition des dépenses par poste, et la part donnée aux petits ;
- le premier repas : la part des carnivores morts de faim sans jamais avoir
  mordu une proie, et le temps entre la naissance et la première proie ;
- les morts de faim : l'âge, le temps depuis la dernière proie, et les
  proies à portée de vue au moment de la mort ;
- avec la croissance des petits (colonne « juvenile », étape 5c) : la part
  des carnivores morts avant d'avoir atteint leur taille adulte ;
- avec les colonnes du tueur (étape 5c) : qui tue les carnivores tués,
  jeunes et adultes à part (classe du mordeur, adulte ou juvénile, rayon
  médian) ; avec la colonne « tueur_meme_lignee » (reconnaître les siens),
  la part des tués par un membre de leur propre lignée.

Un carnivore est rangé dans la période où il meurt (ou dans « après » s'il
vit encore à la fin). Aucune dépendance : la bibliothèque standard suffit.
"""

import csv
import pathlib
import sys

# Fin du plancher des prédateurs dans le protocole amorcé (8 h).
PLANCHER = 28800.0
# Fenêtre avant l'extinction des carnivores.
AVANT_EXTINCTION = 1800.0


def lire_repliques(dossier):
    """Lignes de chaque réplique, par numéro de réplique."""
    repliques = {}
    for chemin in sorted(pathlib.Path(dossier).glob("replique-*/bilans-carnivores.csv")):
        numero = int(chemin.parent.name.split("-")[1])
        with open(chemin, encoding="utf-8") as f:
            lignes = list(csv.DictReader(f))
        for ligne in lignes:
            for cle, valeur in ligne.items():
                if cle not in ("fin", "tueur_classe"):
                    # Colonne absente des anciens fichiers : None.
                    ligne[cle] = float(valeur) if valeur != "" else None
            ligne["replique"] = numero
        repliques[numero] = lignes
    return repliques


def mediane(valeurs):
    valeurs = sorted(v for v in valeurs if v is not None)
    if not valeurs:
        return None
    milieu = len(valeurs) // 2
    if len(valeurs) % 2:
        return valeurs[milieu]
    return (valeurs[milieu - 1] + valeurs[milieu]) / 2


def pourcent(partie, tout):
    return f"{100 * partie / tout:.0f} %" if tout else "—"


def nombre(valeur, decimales=0):
    return "—" if valeur is None else f"{valeur:.{decimales}f}"


def gains(l):
    return l["gagne_proies"] + l["gagne_carcasses"] + l["gagne_plantes"]


def decrire(titre, lignes):
    print(f"## {titre}")
    print()
    n = len(lignes)
    if n == 0:
        print("Aucun carnivore relevé.")
        print()
        return
    faim = [l for l in lignes if l["fin"] == "faim"]
    tues = [l for l in lignes if l["fin"] == "tuee"]
    vivants = [l for l in lignes if l["fin"] == "vivante"]
    print(f"- Carnivores relevés : {n} (faim {len(faim)}, tués {len(tues)}, vivants à la fin {len(vivants)})")
    print(f"- Âge médian : {nombre(mediane(l['age_s'] for l in lignes))} s ; génération 0 (réensemencés ou de départ) : {pourcent(sum(1 for l in lignes if l['generation'] == 0), n)}")

    # Bilan : gains contre dépenses.
    beneficiaires = sum(1 for l in lignes if gains(l) > l["depense_totale"])
    total_gains = sum(gains(l) for l in lignes)
    tries = sorted((gains(l) for l in lignes), reverse=True)
    dixieme = max(1, n // 10)
    print(f"- Ont gagné plus qu'ils n'ont dépensé : {pourcent(beneficiaires, n)}")
    print(f"- Part des gains prise par les 10 % meilleurs : {pourcent(sum(tries[:dixieme]), total_gains)}")
    for source in ("gagne_proies", "gagne_carcasses", "gagne_plantes"):
        print(f"  - {source} : {pourcent(sum(l[source] for l in lignes), total_gains)} des gains")

    # Dépenses.
    postes = ["depense_corps", "depense_yeux", "depense_cerveau", "depense_machoire", "depense_deplaceurs"]
    depenses = sum(l["depense_totale"] for l in lignes)
    dons = sum(l["donne_aux_petits"] for l in lignes)
    sorties = depenses + dons
    print(f"- Où va l'énergie (dépenses + dons aux petits = {sorties:.0f}) :")
    for poste in postes:
        print(f"  - {poste} : {pourcent(sum(l[poste] for l in lignes), sorties)}")
    print(f"  - donne_aux_petits : {pourcent(dons, sorties)}")
    duree = sum(l["age_s"] for l in lignes)
    if duree > 0:
        print(f"- Par seconde de vie : gains {total_gains / duree:.2f}, dépenses {depenses / duree:.2f}, dons {dons / duree:.2f}")
    print(f"- Petits par carnivore : moyenne {sum(l['descendants'] for l in lignes) / n:.2f} ; sans petit : {pourcent(sum(1 for l in lignes if l['descendants'] == 0), n)}")

    # Premier repas.
    jamais = [l for l in lignes if l["premier_repas_proie_s"] is None]
    delais = [l["premier_repas_proie_s"] - l["naissance_s"] for l in lignes if l["premier_repas_proie_s"] is not None]
    print(f"- Jamais mordu une proie avec profit : {pourcent(len(jamais), n)} ; parmi les morts de faim : {pourcent(sum(1 for l in faim if l['premier_repas_proie_s'] is None), len(faim))}")
    print(f"- Délai médian entre la naissance et la première proie : {nombre(mediane(delais))} s")

    # Morts de faim.
    if faim:
        depuis = [l["temps_s"] - l["dernier_repas_proie_s"] for l in faim if l["dernier_repas_proie_s"] is not None]
        print(f"- Morts de faim : âge médian {nombre(mediane(l['age_s'] for l in faim))} s ; temps médian depuis la dernière proie {nombre(mediane(depuis))} s")
        portee = [l["proies_a_portee"] for l in faim]
        print(f"  - proies à portée de vue à la mort : médiane {nombre(mediane(portee))} ; aucune : {pourcent(sum(1 for p in portee if p == 0), len(faim))}")
        print(f"  - réserve de naissance médiane {nombre(mediane(l['energie_naissance'] for l in faim), 1)}")

    # Croissance des petits : morts avant la taille adulte (seulement si
    # le fichier a la colonne « juvenile »).
    if lignes[0].get("juvenile") is not None:
        morts = [l for l in lignes if l["fin"] != "vivante"]
        juveniles = [l for l in morts if l["juvenile"] == 1]
        print(f"- Morts avant la taille adulte : {pourcent(len(juveniles), len(morts))} des morts"
              f" (faim {sum(1 for l in juveniles if l['fin'] == 'faim')}, tués {sum(1 for l in juveniles if l['fin'] == 'tuee')})")

    # Qui tue les carnivores (seulement si le fichier a les colonnes du tueur).
    if "tueur_classe" in lignes[0]:
        for titre, victimes in (("juvéniles", [l for l in tues if l.get("juvenile") == 1]),
                                ("adultes", [l for l in tues if l.get("juvenile") != 1])):
            if not victimes:
                continue
            print(f"- Tueurs des carnivores tués {titre} ({len(victimes)}) :")
            for classe in ("carnivore", "omnivore", "herbivore"):
                par = [l for l in victimes if l["tueur_classe"] == classe]
                if not par:
                    continue
                adultes = sum(1 for l in par if l["tueur_juvenile"] == 0)
                print(f"  - {classe} : {pourcent(len(par), len(victimes))}"
                      f" (adultes {pourcent(adultes, len(par))}, rayon médian {nombre(mediane(l['tueur_rayon'] for l in par), 2)})")
            if "tueur_meme_lignee" in victimes[0]:
                famille = sum(1 for l in victimes if l["tueur_meme_lignee"] == 1)
                print(f"  - tués par leur propre lignée : {pourcent(famille, len(victimes))}")
            inconnus = sum(1 for l in victimes if not l["tueur_classe"])
            if inconnus:
                print(f"  - inconnu : {pourcent(inconnus, len(victimes))}")
    print()


def main():
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(1)
    repliques = lire_repliques(sys.argv[1])
    if not repliques:
        print(f"aucun bilans-carnivores.csv dans {sys.argv[1]}")
        sys.exit(1)
    pendant, apres, fin = [], [], []
    print("# Bilan des prédateurs")
    print()
    for numero, lignes in sorted(repliques.items()):
        morts = [l for l in lignes if l["fin"] != "vivante"]
        derniere = max((l["temps_s"] for l in morts), default=0.0)
        survivants = sum(1 for l in lignes if l["fin"] == "vivante")
        print(f"- Réplique {numero} : {len(lignes)} carnivores, dernier mort à {derniere:.0f} s, {survivants} vivants à la fin")
        for l in lignes:
            if l["fin"] != "vivante" and l["temps_s"] <= PLANCHER:
                pendant.append(l)
            else:
                apres.append(l)
            if survivants == 0 and derniere - AVANT_EXTINCTION <= l["temps_s"] <= derniere and l["temps_s"] > PLANCHER:
                fin.append(l)
    print()
    decrire("Pendant le plancher (jusqu'à 8 h)", pendant)
    decrire("Après le plancher", apres)
    decrire("Les 30 dernières minutes avant l'extinction", fin)


if __name__ == "__main__":
    main()
