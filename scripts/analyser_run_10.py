#!/usr/bin/env python3
"""Outil d'analyse automatique d'un run d'archipel Genofauna (Étape 10 + MODES).

Usage :
    python scripts/analyser_run_10.py target/evolution-10-complet-120h
    python scripts/analyser_run_10.py target/evolution-10-complet-120h \\
        --markdown docs/PREUVES-ETAPE-10.md \\
        --extraire-champions genomes/champions-10

Fonctionnalités :
- Lit tous les `<ilot>/stats.csv` (avec support complet des colonnes MODES et
  rétrocompatibilité avec les runs antérieurs) ;
- Lit `<ilot>/population-final.json` (ou se replie automatiquement sur
  `population-checkpoint.json` si le run a été interrompu) ;
- Produit un rapport console + Markdown complet (bilan par îlot, trajectoire
  temporelle MODES, distribution des traits 10a/10b/10c, diagnostic de
  stagnation/progression) ;
- Extrait optionnellement les meilleurs champions vivants de chaque niche
  écologique (terrestre, carnivore, oiseau, poisson, requin, camouflé, venimeux).
"""

import argparse
import csv
import json
import os
import sys
from collections import Counter


def float_or(row, key, default=0.0):
    val = row.get(key, "")
    if val is None or val == "":
        return default
    try:
        return float(val)
    except ValueError:
        return default


def avg(rows, key):
    vals = [float_or(r, key) for r in rows if key in r and r[key] != ""]
    return sum(vals) / len(vals) if vals else 0.0


def classe_genome(g):
    if g.get("machoire") is None:
        return "herbivore"
    reg = float(g.get("regime", 0.0))
    if reg < 0.25:
        return "herbivore"
    if reg > 0.75:
        return "carnivore"
    return "omnivore"


def nb_cables_actifs(g):
    return sum(1 for c in g.get("cables", []) if c.get("actif", True))


def score_champion(entree):
    g = entree.get("genome", {})
    desc = float(entree.get("descendants", 0))
    gen = float(entree.get("generation", 0))
    cab = float(nb_cables_actifs(g))
    caches = float(len(g.get("neurones_caches", [])))
    return desc * 4.0 + cab * 0.6 + caches * 1.2 + min(gen, 5000.0) * 0.01


def diagnostiquer_dynamique(rows):
    if len(rows) < 12:
        return "run court"
    n = len(rows)
    t1 = rows[n // 6 : n // 3]
    t3 = rows[2 * n // 3 :]
    pop_fin = avg(t3, "population")
    if pop_fin < 20:
        return "effondrement"
    has_modes = "complexite_effective" in rows[0]
    if has_modes:
        c1, c3 = avg(t1, "complexite_effective"), avg(t3, "complexite_effective")
        h1, h3 = avg(t1, "entropie_niches"), avg(t3, "entropie_niches")
        if c3 > c1 * 1.10 or h3 > h1 + 0.15:
            return "progression"
        if c3 < c1 * 0.80 and h3 < h1 - 0.15:
            return "régression"
        return "équilibre dynamique"
    c1, c3 = avg(t1, "cables_actifs_moyens"), avg(t3, "cables_actifs_moyens")
    if c3 > c1 * 1.10:
        return "progression"
    if c3 < c1 * 0.80:
        return "régression"
    return "équilibre dynamique"


def analyser_ilot(dir_ilot, nom_ilot):
    stats_path = os.path.join(dir_ilot, "stats.csv")
    if not os.path.exists(stats_path):
        return None
    with open(stats_path, encoding="utf-8") as f:
        rows = list(csv.DictReader(f))
    if not rows:
        return None

    tail = rows[-60:] if len(rows) >= 60 else rows
    has_modes = "nb_especes" in rows[0]
    has_thermo = "profondeur_cerveau_moy" in rows[0]
    t_fin_h = float_or(rows[-1], "temps_s") / 3600.0
    pop_moy = avg(tail, "population")
    natifs_moy = avg(tail, "natifs")
    pct_natifs = (100.0 * natifs_moy / pop_moy) if pop_moy > 0 else 0.0

    # Thermometre d'intelligence : comparaison 1er tiers vs dernier tiers
    thermo = {}
    if has_thermo:
        n_r = len(rows)
        t_deb = rows[1 : max(2, n_r // 3)] if n_r >= 6 else rows
        t_fin = rows[2 * n_r // 3 :] if n_r >= 6 else rows
        def ratio_fruits(seg):
            fr = sum(float_or(r, "repas_fruits_periode") for r in seg)
            tx = sum(float_or(r, "repas_toxiques_periode") for r in seg)
            return (100.0 * fr / (fr + tx)) if (fr + tx) > 0 else 0.0
        def pct_type_morsure(seg, col):
            tot = sum(float_or(r, "morsures_periode") for r in seg)
            part = sum(float_or(r, col) for r in seg)
            return (100.0 * part / tot) if tot > 0 else 0.0
        thermo = {
            "caches_deb": avg(t_deb, "neurones_caches_actifs_moy"),
            "caches_fin": avg(t_fin, "neurones_caches_actifs_moy"),
            "prof_deb": avg(t_deb, "profondeur_cerveau_moy"),
            "prof_fin": avg(t_fin, "profondeur_cerveau_moy"),
            "fac_deb": avg(t_deb, "facultes_actives_moy"),
            "fac_fin": avg(t_fin, "facultes_actives_moy"),
            "fruits_deb": ratio_fruits(t_deb),
            "fruits_fin": ratio_fruits(t_fin),
            "embuscade_fin": pct_type_morsure(t_fin, "morsures_embuscade_periode"),
            "meute_fin": pct_type_morsure(t_fin, "morsures_meute_periode"),
            "social_fin": sum(float_or(r, "apprentissages_sociaux_periode") for r in t_fin),
            "hebb_fin": avg(t_fin, "plasticite_hebb_moy"),
            "derive_fin": avg(t_fin, "derive_synaptique_moy"),
            "tau_deb": avg(t_deb, "tau_moy"),
            "tau_fin": avg(t_fin, "tau_moy"),
            "nids_fin": avg(t_fin, "nb_nids"),
            "porteurs_fin": avg(t_fin, "pct_porteurs"),
            "im_em_fin": avg(t_fin, "im_emission_bits"),
            "im_rec_fin": avg(t_fin, "im_reception_bits"),
            "sig_a_fin": avg(t_fin, "pct_signal_a"),
            "sig_b_fin": avg(t_fin, "pct_signal_b"),
            "imit_tot": sum(float_or(r, "imitations_periode") for r in rows),
        }

    # Population JSON (final prioritaire, sinon checkpoint)
    pop_source = None
    entrees = []
    for fname in ("population-final.json", "population-checkpoint.json"):
        p = os.path.join(dir_ilot, fname)
        if os.path.exists(p) and os.path.getsize(p) > 2:
            with open(p, encoding="utf-8") as f:
                entrees = json.load(f)
            pop_source = fname
            break

    traits = {}
    if entrees:
        n_e = len(entrees)
        for k in (
            "vision_nocturne",
            "plasticite_delta",
            "carapace",
            "aquatique",
            "vol",
            "camouflage",
            "venin",
        ):
            traits[k] = sum(float(e["genome"].get(k, 0.0)) for e in entrees) / n_e
        traits["pct_oiseaux"] = (
            100.0 * sum(1 for e in entrees if float(e["genome"].get("vol", 0.0)) >= 0.30) / n_e
        )
        traits["pct_aquatiques"] = (
            100.0
            * sum(1 for e in entrees if float(e["genome"].get("aquatique", 0.0)) >= 0.50)
            / n_e
        )
        traits["pct_camoufles"] = (
            100.0
            * sum(1 for e in entrees if float(e["genome"].get("camouflage", 0.0)) >= 0.30)
            / n_e
        )
        traits["pct_venimeux"] = (
            100.0 * sum(1 for e in entrees if float(e["genome"].get("venin", 0.0)) >= 0.30) / n_e
        )

    return {
        "nom": nom_ilot,
        "rows": rows,
        "has_modes": has_modes,
        "t_fin_h": t_fin_h,
        "pop": pop_moy,
        "H": avg(tail, "herbivores"),
        "O": avg(tail, "omnivores"),
        "C": avg(tail, "carnivores"),
        "gen": avg(tail, "generation_moyenne"),
        "cables": avg(tail, "cables_actifs_moyens"),
        "cables_rec": avg(tail, "cables_rec_moy"),
        "ctrnn": avg(tail, "pct_recurrent"),
        "tau": avg(tail, "tau_moy"),
        "pct_natifs": pct_natifs,
        "energie": avg(tail, "energie_ilot"),
        "nb_especes": avg(tail, "nb_especes") if has_modes else 0.0,
        "entropie_especes": avg(tail, "entropie_especes") if has_modes else 0.0,
        "nb_niches": avg(tail, "nb_niches") if has_modes else 0.0,
        "entropie_niches": avg(tail, "entropie_niches") if has_modes else 0.0,
        "lignees_pers": avg(tail, "lignees_persistantes") if has_modes else 0.0,
        "complexite_eff": avg(tail, "complexite_effective") if has_modes else 0.0,
        "morphos": avg(tail, "diversite_morphologique") if has_modes else 0.0,
        "dynamique": diagnostiquer_dynamique(rows),
        "pop_source": pop_source,
        "entrees": entrees,
        "traits": traits,
        "thermo": thermo,
    }


def extraire_champions(analyses, dossier_sortie):
    os.makedirs(dossier_sortie, exist_ok=True)
    toutes = []
    for a in analyses:
        for e in a["entrees"]:
            toutes.append((a["nom"], e))
    if not toutes:
        return {}

    categories = {
        "herbivore-terrestre-10.json": lambda g: classe_genome(g) == "herbivore"
        and float(g.get("vol", 0.0)) < 0.30
        and float(g.get("aquatique", 0.0)) < 0.50,
        "omnivore-10.json": lambda g: classe_genome(g) == "omnivore",
        "carnivore-meute-10.json": lambda g: classe_genome(g) == "carnivore"
        and float(g.get("aquatique", 0.0)) < 0.50,
        "oiseau-10.json": lambda g: float(g.get("vol", 0.0)) >= 0.30,
        "poisson-10.json": lambda g: classe_genome(g) == "herbivore"
        and float(g.get("aquatique", 0.0)) >= 0.50,
        "requin-10.json": lambda g: classe_genome(g) == "carnivore"
        and float(g.get("aquatique", 0.0)) >= 0.50,
        "camoufle-10.json": lambda g: float(g.get("camouflage", 0.0)) >= 0.35,
        "venimeux-10.json": lambda g: float(g.get("venin", 0.0)) >= 0.35,
    }

    extraits = {}
    for nom_f, pred in categories.items():
        cands = [(ilot, e) for ilot, e in toutes if pred(e.get("genome", {}))]
        if not cands:
            continue
        best_ilot, best = max(cands, key=lambda x: score_champion(x[1]))
        out_path = os.path.join(dossier_sortie, nom_f)
        with open(out_path, "w", encoding="utf-8") as f:
            json.dump(best["genome"], f, indent=2)
        extraits[nom_f] = (
            best_ilot,
            best.get("id", 0),
            best.get("descendants", 0),
            nb_cables_actifs(best["genome"]),
            len(best["genome"].get("neurones_caches", [])),
        )
    return extraits


def generer_markdown(dossier_run, analyses, extraits):
    lignes = []
    t_max = max((a["t_fin_h"] for a in analyses), default=0.0)
    e_tot = sum(a["energie"] for a in analyses)
    lignes.append(f"# Bilan d'évolution — `{dossier_run}`\n")
    lignes.append(
        f"- **Durée simulée :** `{t_max:.1f} h` · **Îlots :** `{len(analyses)}` · **Énergie totale :** `{e_tot:.0f}`\n"
    )

    lignes.append("## 1. Bilan par îlot (moyenne fin de run)\n")
    lignes.append(
        "| Îlot | Durée | Pop (H / O / C) | Natifs | Gén. | Câbles (réc.) | CTRNN | τ moy | Dynamique |"
    )
    lignes.append("|---|---:|---|---:|---:|---|---:|---:|---|")
    for a in analyses:
        lignes.append(
            f"| **{a['nom']}** | {a['t_fin_h']:.1f} h | {a['pop']:.0f} ({a['H']:.0f}/{a['O']:.0f}/{a['C']:.0f}) | "
            f"{a['pct_natifs']:.0f} % | {a['gen']:.0f} | {a['cables']:.1f} ({a['cables_rec']:.2f}) | "
            f"{a['ctrnn']:.0f} % | {a['tau']:.1f} s | {a['dynamique']} |"
        )
    lignes.append("")

    if any(a["has_modes"] for a in analyses):
        lignes.append("## 2. Télémétrie MODES (spéciation, niches, persistance & complexité)\n")
        lignes.append(
            "| Îlot | Espèces | Entropie esp. | Niches | Entropie niches | Lignées pers. (≥5g) | Complexité eff. | Morphos |"
        )
        lignes.append("|---|---:|---:|---:|---:|---:|---:|---:|")
        for a in analyses:
            lignes.append(
                f"| **{a['nom']}** | {a['nb_especes']:.1f} | {a['entropie_especes']:.2f} b | "
                f"{a['nb_niches']:.1f} | {a['entropie_niches']:.2f} b | {a['lignees_pers']:.0f} | "
                f"{a['complexite_eff']:.1f} | {a['morphos']:.0f} |"
            )
        lignes.append("")

    if any(a["traits"] for a in analyses):
        lignes.append("## 3. Traits évolués (population finale / checkpoint)\n")
        lignes.append(
            "| Îlot | Source | Noct. | DeltaNet | Carap. | Aq. (≥50%) | Vol (≥30%) | Camouf. (≥30%) | Venin (≥30%) |"
        )
        lignes.append("|---|---|---:|---:|---:|---:|---:|---:|---:|")
        for a in analyses:
            t = a["traits"]
            if not t:
                continue
            lignes.append(
                f"| **{a['nom']}** | `{a['pop_source']}` | {t['vision_nocturne']:.2f} | "
                f"{t['plasticite_delta']:.2f} | {t['carapace']:.2f} | "
                f"{t['aquatique']:.2f} ({t['pct_aquatiques']:.0f}%) | "
                f"{t['vol']:.2f} ({t['pct_oiseaux']:.0f}%) | "
                f"{t['camouflage']:.2f} ({t['pct_camoufles']:.0f}%) | "
                f"{t['venin']:.2f} ({t['pct_venimeux']:.0f}%) |"
            )
        lignes.append("")

    if any(a["thermo"] for a in analyses):
        lignes.append("## 4. Thermomètre d'intelligence & complexité (début → fin)\n")
        lignes.append(
            "| Îlot | Cachés actifs | Profondeur | Facultés (/8) | τ CTRNN (s) | Fruits/(F+T) | Embuscade | Meute | Hebb (Δw) | Nids (porteurs) | Proto-lang I(S;C)/I(R;A) | Imitations |"
        )
        lignes.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for a in analyses:
            th = a["thermo"]
            if not th:
                continue
            lignes.append(
                f"| **{a['nom']}** | {th['caches_deb']:.2f} → {th['caches_fin']:.2f} | "
                f"{th['prof_deb']:.2f} → {th['prof_fin']:.2f} | "
                f"{th['fac_deb']:.2f} → {th['fac_fin']:.2f} | "
                f"{th['tau_deb']:.2f} → {th['tau_fin']:.2f} | "
                f"{th['fruits_deb']:.1f}% → {th['fruits_fin']:.1f}% | "
                f"{th['embuscade_fin']:.1f}% | {th['meute_fin']:.1f}% | "
                f"{th['hebb_fin']:.2f} ({th['derive_fin']:.4f}) | "
                f"{th['nids_fin']:.1f} ({th['porteurs_fin']:.1f}%) | "
                f"{th['im_em_fin']:.3f} / {th['im_rec_fin']:.3f} b | "
                f"{th['imit_tot']:.0f} |"
            )
        lignes.append("")

    if extraits:
        lignes.append("## 5. Champions extraits par niche\n")
        lignes.append("| Fichier | Îlot | ID | Descendants | Câbles | Cachés |")
        lignes.append("|---|---|---:|---:|---:|---:|")
        for nom_f, (ilot, cid, desc, cab, cac) in extraits.items():
            lignes.append(f"| `{nom_f}` | {ilot} | #{cid} | {desc} | {cab} | {cac} |")
        lignes.append("")

    return "\n".join(lignes)


def main():
    parser = argparse.ArgumentParser(
        description="Analyse automatique d'un run d'archipel Genofauna (MODES + extraction champions)."
    )
    parser.add_argument("dossier_run", help="Dossier du run (ex. target/evolution-10-complet-120h)")
    parser.add_argument("--markdown", help="Écrit le rapport complet dans ce fichier Markdown")
    parser.add_argument(
        "--extraire-champions",
        help="Extrait les meilleurs champions de chaque niche dans ce dossier",
    )
    args = parser.parse_args()

    if not os.path.isdir(args.dossier_run):
        print(f"Erreur : dossier introuvable : {args.dossier_run}", file=sys.stderr)
        sys.exit(1)

    analyses = []
    for nom in sorted(os.listdir(args.dossier_run)):
        p = os.path.join(args.dossier_run, nom)
        if os.path.isdir(p):
            res = analyser_ilot(p, nom)
            if res is not None:
                analyses.append(res)

    if not analyses:
        print(f"Erreur : aucun <ilot>/stats.csv valide dans {args.dossier_run}", file=sys.stderr)
        sys.exit(1)

    extraits = {}
    if args.extraire_champions:
        extraits = extraire_champions(analyses, args.extraire_champions)

    md = generer_markdown(args.dossier_run, analyses, extraits)
    print(md)

    if args.markdown:
        os.makedirs(os.path.dirname(os.path.abspath(args.markdown)), exist_ok=True)
        with open(args.markdown, "w", encoding="utf-8", newline="\n") as f:
            f.write(md)
        print(f"\nRapport écrit dans : {args.markdown}")


if __name__ == "__main__":
    main()
