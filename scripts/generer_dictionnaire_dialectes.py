#!/usr/bin/env python3
"""Génère une figure vectorielle SVG (publication-ready, sans dépendance externe)
du Dictionnaire des Dialectes et du Test Causal de Playback Vocal (Étape 13).

Usage :
  python scripts/generer_dictionnaire_dialectes.py \
      target/grand-run-etape13b-100h/playback-100h.json \
      --controle target/grand-run-etape13b-100h/playback-controle-12b.json \
      --sortie target/grand-run-etape13b-100h/dictionnaire-dialectes-100h.svg
"""

import argparse
import html
import json
import math
import pathlib


SIGNALS = ["Silence", "SigA", "SigB", "A+B"]
CONTEXTS = ["Calme", "Danger", "Faim", "Niche", "Chasse"]
BIOME_COLORS = {
    "savane": "#d97706",
    "foret": "#15803d",
    "polaire": "#0284c7",
    "aride": "#b45309",
}


def lerp_hex(c1, c2, t):
    t = max(0.0, min(1.0, t))
    r1, g1, b1 = int(c1[1:3], 16), int(c1[3:5], 16), int(c1[5:7], 16)
    r2, g2, b2 = int(c2[1:3], 16), int(c2[3:5], 16), int(c2[5:7], 16)
    r = int(round(r1 + (r2 - r1) * t))
    g = int(round(g1 + (g2 - g1) * t))
    b = int(round(b1 + (b2 - b1) * t))
    return f"#{r:02x}{g:02x}{b:02x}"


def agg_channel(stimuli, prefix):
    """Agrège gauche/droite pour un canal (A_gauche+A_droite ou B_gauche+B_droite)."""
    sel = [s for s in stimuli if s["nom"].startswith(prefix)]
    if not sel:
        return None
    n = len(sel)
    return {
        "rep_tot": sum(s["pct_repondants_total"] for s in sel) / n,
        "rep_mot": sum(s["pct_repondants_moteur"] for s in sel) / n,
        "rep_nic": sum(s["pct_repondants_niche"] for s in sel) / n,
        "rep_ech": sum(s["pct_repondants_echo"] for s in sel) / n,
        "d_vit": sum(s["delta_vitesse_moy"] for s in sel) / n,
        "d_att": sum(s["delta_attraction_moy"] for s in sel) / n,
        "d_nic": sum(s["delta_niche_moy"] for s in sel) / n,
        "d_ea": sum(s["delta_echo_a_moy"] for s in sel) / n,
        "d_eb": sum(s["delta_echo_b_moy"] for s in sel) / n,
        "l1": sum(s["amplitude_l1_moy"] for s in sel) / n,
    }


def render_svg(data, controle=None, titre=None):
    biomes = data.get("biomes", [])
    n_b = max(1, len(biomes))
    col_w = 340
    gap = 20
    margin_x = 28
    width = margin_x * 2 + n_b * col_w + (n_b - 1) * gap
    height = 760

    out = []
    out.append(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
        f'viewBox="0 0 {width} {height}" font-family="Segoe UI, Arial, sans-serif">'
    )
    out.append(f'<rect width="{width}" height="{height}" fill="#0f172a"/>')

    # En-tête
    main_title = titre or "Genofauna — Dictionnaire des Dialectes &amp; Preuve Causale de Playback Vocal (Étape 13b)"
    out.append(
        f'<text x="{margin_x}" y="38" fill="#f8fafc" font-size="22" font-weight="700">{html.escape(main_title)}</text>'
    )
    ctrl_txt = ""
    if controle and controle.get("biomes"):
        cb = controle["biomes"][0]
        c_max_rep = max((s["pct_repondants_total"] for s in cb["stimuli"]), default=0.0)
        ctrl_txt = f" · Contrôle négatif (12b) : {c_max_rep:.1f}% répondants, CIC = {cb['cic_bits']:.3f} b"
    sub = (
        f"Source : {data.get('source', '')} · Observation : {data.get('duree_observation_s', 0):.0f} s · "
        f"Appel playback : {data.get('pas_playback', 15)} pas (0,5 s){ctrl_txt}"
    )
    out.append(f'<text x="{margin_x}" y="62" fill="#94a3b8" font-size="13">{html.escape(sub)}</text>')

    # Bandeau de section 1
    out.append(
        f'<text x="{margin_x}" y="94" fill="#38bdf8" font-size="14" font-weight="700">'
        f'1. CE QU’ILS DISENT — Distribution P(Signal | Contexte écologique) &amp; Information Mutuelle I(S;C)</text>'
    )
    # Bandeau de section 2
    y_sec2 = 418
    out.append(
        f'<text x="{margin_x}" y="{y_sec2}" fill="#f59e0b" font-size="14" font-weight="700">'
        f'2. EFFET CAUSAL DU PLAYBACK — Variation moyenne vs Silence (entrées sensorielles gelées, appel 0,5 s)</text>'
    )

    for idx, b in enumerate(biomes):
        x0 = margin_x + idx * (col_w + gap)
        nom = b["nom"]
        accent = BIOME_COLORS.get(nom.lower(), "#38bdf8")

        # Carte biome haut (Heatmap)
        y_top = 108
        card_h1 = 285
        out.append(
            f'<rect x="{x0}" y="{y_top}" width="{col_w}" height="{card_h1}" rx="10" '
            f'fill="#1e293b" stroke="#334155" stroke-width="1.2"/>'
        )
        out.append(
            f'<rect x="{x0}" y="{y_top}" width="{col_w}" height="4" rx="2" fill="{accent}"/>'
        )
        out.append(
            f'<text x="{x0 + 14}" y="{y_top + 26}" fill="#f8fafc" font-size="16" font-weight="700">'
            f'{html.escape(nom.upper())} (n={b["population_observee"]})</text>'
        )
        out.append(
            f'<text x="{x0 + 14}" y="{y_top + 46}" fill="#cbd5e1" font-size="11.5">'
            f'Dialogue câblé : {b["pct_dialogue"]:.1f}% · I(S;C) = {b["im_emission_bits"]:.3f} b · '
            f'I(R;A) = {b["im_reception_bits"]:.3f} b</text>'
        )

        # Matrice 4x5 : P(Signal | Contexte) normalisée par colonne
        mat = b["matrice_emission_contexte"]
        col_sums = [sum(mat[r][c] for r in range(4)) for c in range(5)]
        gx = x0 + 62
        gy = y_top + 78
        cw = 52
        ch = 44

        for c, cname in enumerate(CONTEXTS):
            cx = gx + c * cw + cw / 2
            out.append(
                f'<text x="{cx:.1f}" y="{gy - 10}" fill="#94a3b8" font-size="11" text-anchor="middle">{cname}</text>'
            )
            tot_c = col_sums[c]
            out.append(
                f'<text x="{cx:.1f}" y="{gy + 4 * ch + 16}" fill="#64748b" font-size="9.5" text-anchor="middle">n={tot_c}</text>'
            )

        for r, sname in enumerate(SIGNALS):
            ry = gy + r * ch
            out.append(
                f'<text x="{gx - 8}" y="{ry + ch / 2 + 4:.1f}" fill="#e2e8f0" font-size="11.5" '
                f'font-weight="600" text-anchor="end">{sname}</text>'
            )
            for c in range(5):
                tot_c = col_sums[c]
                p = (mat[r][c] / tot_c) if tot_c > 0 else 0.0
                base_col = "#0ea5e9" if r == 1 else ("#f59e0b" if r == 2 else ("#a855f7" if r == 3 else "#475569"))
                fill = lerp_hex("#0f172a", base_col, math.sqrt(p))
                tx_col = "#f8fafc" if p > 0.25 else "#94a3b8"
                out.append(
                    f'<rect x="{gx + c * cw + 2}" y="{ry + 2}" width="{cw - 4}" height="{ch - 4}" '
                    f'rx="4" fill="{fill}" stroke="#334155" stroke-width="0.6"/>'
                )
                label_p = f"{100.0 * p:.0f}%" if tot_c > 0 else "—"
                out.append(
                    f'<text x="{gx + c * cw + cw / 2:.1f}" y="{ry + ch / 2 + 4:.1f}" '
                    f'fill="{tx_col}" font-size="11.5" font-weight="600" text-anchor="middle">{label_p}</text>'
                )

        # Carte biome bas (Barres causales Playback)
        y_bot = y_sec2 + 14
        card_h2 = 304
        out.append(
            f'<rect x="{x0}" y="{y_bot}" width="{col_w}" height="{card_h2}" rx="10" '
            f'fill="#1e293b" stroke="#334155" stroke-width="1.2"/>'
        )
        out.append(
            f'<rect x="{x0}" y="{y_bot}" width="{col_w}" height="4" rx="2" fill="{accent}"/>'
        )
        stim_a = agg_channel(b["stimuli"], "A_")
        stim_b = agg_channel(b["stimuli"], "B_")
        rep_a = stim_a["rep_tot"] if stim_a else 0.0
        rep_b = stim_b["rep_tot"] if stim_b else 0.0
        out.append(
            f'<text x="{x0 + 14}" y="{y_bot + 26}" fill="#f8fafc" font-size="14" font-weight="700">'
            f'CIC causal = {b["cic_bits"]:.3f} bit</text>'
        )
        out.append(
            f'<text x="{x0 + 14}" y="{y_bot + 44}" fill="#cbd5e1" font-size="11">'
            f'Répondants — SigA : {rep_a:.1f}% · SigB : {rep_b:.1f}%</text>'
        )

        # Légende SigA / SigB
        out.append(f'<rect x="{x0 + 14}" y="{y_bot + 54}" width="10" height="10" rx="2" fill="#38bdf8"/>')
        out.append(f'<text x="{x0 + 28}" y="{y_bot + 63}" fill="#cbd5e1" font-size="10.5">Playback SigA</text>')
        out.append(f'<rect x="{x0 + 124}" y="{y_bot + 54}" width="10" height="10" rx="2" fill="#f59e0b"/>')
        out.append(f'<text x="{x0 + 138}" y="{y_bot + 63}" fill="#cbd5e1" font-size="10.5">Playback SigB</text>')

        rows_spec = [
            ("Δ Vitesse", "d_vit"),
            ("Attract. (+)/Fuite (-)", "d_att"),
            ("Δ Action Niche", "d_nic"),
            ("Δ Écho SigA", "d_ea"),
            ("Δ Écho SigB", "d_eb"),
        ]
        # Échelle dynamique par biome (min 0.05 pour rester lisible)
        max_abs = 0.05
        for _, key in rows_spec:
            if stim_a:
                max_abs = max(max_abs, abs(stim_a[key]))
            if stim_b:
                max_abs = max(max_abs, abs(stim_b[key]))
        scale_max = math.ceil(max_abs * 20.0) / 20.0

        bx_zero = x0 + 216
        half_w = 104
        by_start = y_bot + 84
        row_step = 42

        # Axe zéro vertical
        out.append(
            f'<line x1="{bx_zero}" y1="{by_start - 6}" x2="{bx_zero}" y2="{by_start + 5 * row_step - 8}" '
            f'stroke="#64748b" stroke-width="1" stroke-dasharray="3,3"/>'
        )

        for r_i, (lbl, key) in enumerate(rows_spec):
            ry = by_start + r_i * row_step
            out.append(
                f'<text x="{x0 + 12}" y="{ry + 16}" fill="#e2e8f0" font-size="11">{lbl}</text>'
            )
            for s_obj, color, dy in ((stim_a, "#38bdf8", 0), (stim_b, "#f59e0b", 13)):
                if not s_obj:
                    continue
                val = s_obj[key]
                bw = min(half_w, abs(val) / scale_max * half_w)
                rx = bx_zero if val >= 0 else bx_zero - bw
                out.append(
                    f'<rect x="{rx:.1f}" y="{ry + dy}" width="{max(1.5, bw):.1f}" height="10" rx="2" fill="{color}"/>'
                )
                txt_x = (bx_zero + bw + 4) if val >= 0 else (bx_zero - bw - 4)
                anchor = "start" if val >= 0 else "end"
                if abs(val) >= 0.002:
                    out.append(
                        f'<text x="{txt_x:.1f}" y="{ry + dy + 8.5:.1f}" fill="{color}" font-size="9" '
                        f'text-anchor="{anchor}">{val:+.3f}</text>'
                    )

        out.append(
            f'<text x="{bx_zero}" y="{y_bot + card_h2 - 8}" fill="#64748b" font-size="9.5" text-anchor="middle">'
            f'Échelle : ±{scale_max:.2f}</text>'
        )

    out.append("</svg>")
    return "\n".join(out)


def main():
    p = argparse.ArgumentParser(description="Génère le SVG du dictionnaire des dialectes (Étape 13).")
    p.add_argument("playback_json", help="Fichier JSON produit par `genofauna-lab playback`")
    p.add_argument("--controle", help="Fichier JSON optionnel du contrôle négatif (12b)")
    p.add_argument("--titre", help="Titre personnalisé de la figure")
    p.add_argument("--sortie", required=True, help="Fichier SVG de sortie")
    args = p.parse_args()

    data = json.loads(pathlib.Path(args.playback_json).read_text(encoding="utf-8"))
    ctrl = (
        json.loads(pathlib.Path(args.controle).read_text(encoding="utf-8"))
        if args.controle
        else None
    )
    svg = render_svg(data, ctrl, args.titre)
    out_path = pathlib.Path(args.sortie)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(svg, encoding="utf-8")
    print(f"Figure SVG écrite dans : {out_path}")


if __name__ == "__main__":
    main()
