// Composants vectoriels UI Toolkit (Painter2D) pour la Grande Grille Citoyenne :
// - `JaugeIgVE` : jauge officielle de l'Indice Genofauna (`IG 0 → 10 000+`, 10 Paliers)
//   + jalons dorés pour les capacités OOD isolées débloquées sur le Substrat V2
// - `BadgesPaliersVE` : rangée compacte de badges par palier (P1, P2, P3, P4)
// - `RadarSixAxesVE` : radar cognitif à 6 axes (`Éco, Adapt, Comm, Soc, Outil, Cult`)

using UnityEngine;
using UnityEngine.UIElements;

namespace Genofauna.Planete3D
{
    public sealed class JaugeIgVE : VisualElement
    {
        private uint igScore = 3396;
        private int palierAtteint = 3;
        // Badges isolés OOD vérifiés (Substrat V2 : 4/4 P1 Vocal, P2 Social 67.3/100, P3 Outils 100/100, P4 Coop 82.9/100).
        private readonly bool[] badgesOod = new bool[10];

        public JaugeIgVE()
        {
            badgesOod[0] = true;
            badgesOod[1] = true;
            badgesOod[2] = true;
            badgesOod[3] = true;
            badgesOod[4] = true;
            style.height = 38f;
            style.minHeight = 38f;
            pickingMode = PickingMode.Ignore;
            generateVisualContent += Dessiner;
        }

        public void DefinirValeur(uint ig, int palier)
        {
            igScore = ig;
            palierAtteint = Mathf.Clamp(palier, 0, 9);
            MarkDirtyRepaint();
        }

        public void DefinirBadgesOod(bool p1, bool p2, bool p3, bool p4)
        {
            badgesOod[1] = p1;
            badgesOod[2] = p2;
            badgesOod[3] = p3;
            badgesOod[4] = p4;
            MarkDirtyRepaint();
        }

        private void Dessiner(MeshGenerationContext ctx)
        {
            float w = contentRect.width;
            float h = contentRect.height;
            if (w < 40f || h < 16f) return;

            Painter2D p = ctx.painter2D;
            float barY = 8f;
            float barH = 12f;

            // Fond sombre de la barre.
            p.fillColor = new Color(0.08f, 0.12f, 0.18f, 1f);
            p.BeginPath();
            p.MoveTo(new Vector2(0f, barY));
            p.LineTo(new Vector2(w, barY));
            p.LineTo(new Vector2(w, barY + barH));
            p.LineTo(new Vector2(0f, barY + barH));
            p.ClosePath();
            p.Fill();

            // Remplissage lumineux proportionnel à IG / 10 000.
            float frac = Mathf.Clamp01(igScore / 10000f);
            float fillW = Mathf.Max(4f, w * frac);
            p.fillColor = new Color(0.18f, 0.78f, 0.96f, 0.95f);
            p.BeginPath();
            p.MoveTo(new Vector2(0f, barY));
            p.LineTo(new Vector2(fillW, barY));
            p.LineTo(new Vector2(fillW, barY + barH));
            p.LineTo(new Vector2(0f, barY + barH));
            p.ClosePath();
            p.Fill();

            // Halo d'extrémité doré.
            p.fillColor = new Color(1.0f, 0.84f, 0.24f, 0.98f);
            p.BeginPath();
            p.Arc(new Vector2(fillW, barY + barH * 0.5f), 5.5f, 0f, 360f);
            p.Fill();

            // Jalons des 10 Paliers (0..9 : Horizon Proto-Humain).
            // Vert émeraude = palier cumulatif atteint ; Or = badge OOD isolé validé (Substrat V2).
            for (int k = 0; k <= 10; k++)
            {
                float x = w * (k / 10f);
                bool atteint = k <= palierAtteint;
                bool oodSeul = !atteint && k < badgesOod.Length && badgesOod[k];
                p.strokeColor = atteint
                    ? new Color(0.32f, 0.96f, 0.66f, 0.95f)
                    : (oodSeul ? new Color(1.0f, 0.80f, 0.24f, 0.95f) : new Color(0.32f, 0.42f, 0.54f, 0.65f));
                p.lineWidth = (k == 9 || k == 10 || oodSeul) ? 2f : 1.2f;
                p.BeginPath();
                p.MoveTo(new Vector2(x, barY - 3f));
                p.LineTo(new Vector2(x, barY + barH + 7f));
                p.Stroke();

                if (oodSeul)
                {
                    p.fillColor = new Color(1.0f, 0.80f, 0.24f, 0.95f);
                    p.BeginPath();
                    p.Arc(new Vector2(x, barY + barH + 7f), 3.2f, 0f, 360f);
                    p.Fill();
                }
            }
        }
    }

    /// <summary>
    /// Rangée compacte des badges isolés par palier (Substrat V2), affichée en
    /// complément de la jauge cumulative `IG` sans diluer le score global.
    /// </summary>
    public sealed class BadgesPaliersVE : VisualElement
    {
        private readonly Label[] pilules = new Label[4];

        public BadgesPaliersVE()
        {
            style.flexDirection = FlexDirection.Row;
            style.flexWrap = Wrap.Wrap;
            style.marginTop = 2f;
            style.marginBottom = 6f;
            pickingMode = PickingMode.Ignore;

            for (int i = 0; i < 4; i++)
            {
                var l = new Label { pickingMode = PickingMode.Ignore };
                l.style.fontSize = 9;
                l.style.unityFontStyleAndWeight = FontStyle.Bold;
                l.style.paddingLeft = 6f;
                l.style.paddingRight = 6f;
                l.style.paddingTop = 2f;
                l.style.paddingBottom = 2f;
                l.style.marginRight = 4f;
                l.style.marginBottom = 3f;
                l.style.borderTopLeftRadius = 8f;
                l.style.borderTopRightRadius = 8f;
                l.style.borderBottomLeftRadius = 8f;
                l.style.borderBottomRightRadius = 8f;
                l.style.borderTopWidth = 1f;
                l.style.borderBottomWidth = 1f;
                l.style.borderLeftWidth = 1f;
                l.style.borderRightWidth = 1f;
                Add(l);
                pilules[i] = l;
            }
            DefinirBadges(true, true, true, true, false);
        }

        public void DefinirBadges(bool p1, bool p2, bool p3, bool p4, bool en)
        {
            AppliquerPilule(0, en ? (p1 ? "P1 Vocal ✓" : "P1 Vocal ·") : (p1 ? "P1 Vocal ✓" : "P1 Vocal ·"), p1, false);
            AppliquerPilule(1, en ? (p2 ? "P2 Soc ✓ 67" : "P2 Soc ~") : (p2 ? "P2 Soc ✓ 67" : "P2 Soc ~"), p2, !p2);
            AppliquerPilule(2, en ? (p3 ? "P3 Tool ✓ 100" : "P3 Tool ·") : (p3 ? "P3 Outil ✓ 100" : "P3 Outil ·"), p3, false);
            AppliquerPilule(3, en ? (p4 ? "P4 Coop ✓ 83" : "P4 Coop ·") : (p4 ? "P4 Coop ✓ 83" : "P4 Coop ·"), p4, false);
        }

        private void AppliquerPilule(int idx, string texte, bool valide, bool preEmergence)
        {
            Label l = pilules[idx];
            l.text = texte;
            Color bord = valide
                ? new Color(0.22f, 0.86f, 0.52f, 0.80f)
                : (preEmergence ? new Color(0.22f, 0.78f, 0.96f, 0.70f) : new Color(0.28f, 0.36f, 0.46f, 0.55f));
            l.style.backgroundColor = valide
                ? new Color(0.10f, 0.34f, 0.24f, 0.85f)
                : (preEmergence ? new Color(0.09f, 0.24f, 0.36f, 0.80f) : new Color(0.08f, 0.11f, 0.16f, 0.75f));
            l.style.color = valide
                ? new Color(0.32f, 0.96f, 0.66f, 1f)
                : (preEmergence ? new Color(0.42f, 0.86f, 1f, 1f) : new Color(0.58f, 0.66f, 0.74f, 1f));
            l.style.borderTopColor = bord;
            l.style.borderBottomColor = bord;
            l.style.borderLeftColor = bord;
            l.style.borderRightColor = bord;
        }
    }

    public sealed class RadarSixAxesVE : VisualElement
    {
        private RadarSixAxesGrille radar = new RadarSixAxesGrille();
        private static readonly string[] Libelles = { "Éco", "Adapt", "Comm", "Soc", "Outil", "Cult" };
        private readonly Label[] labels = new Label[6];

        public RadarSixAxesVE()
        {
            style.height = 148f;
            style.minHeight = 148f;
            pickingMode = PickingMode.Ignore;

            for (int i = 0; i < 6; i++)
            {
                var l = new Label(Libelles[i]) { pickingMode = PickingMode.Ignore };
                l.style.position = Position.Absolute;
                l.style.fontSize = 10;
                l.style.color = new Color(0.68f, 0.78f, 0.88f);
                l.style.unityTextAlign = TextAnchor.MiddleCenter;
                l.style.width = 40f;
                l.style.height = 14f;
                Add(l);
                labels[i] = l;
            }
            generateVisualContent += Dessiner;
            RegisterCallback<GeometryChangedEvent>(_ => PositionnerLabels());
        }

        public void DefinirRadar(RadarSixAxesGrille r)
        {
            radar = r ?? new RadarSixAxesGrille();
            PositionnerLabels();
            MarkDirtyRepaint();
        }

        private Vector2 PointAxe(Vector2 centre, float rMax, int i, float frac)
        {
            float ang = -Mathf.PI * 0.5f + i * (Mathf.PI * 2f / 6f);
            return new Vector2(centre.x + rMax * frac * Mathf.Cos(ang), centre.y + rMax * frac * Mathf.Sin(ang));
        }

        private void PositionnerLabels()
        {
            float w = contentRect.width;
            float h = contentRect.height;
            if (w < 40f || h < 40f) return;
            Vector2 c = new Vector2(w * 0.5f, h * 0.52f);
            float rMax = Mathf.Min(w * 0.34f, h * 0.36f);
            for (int i = 0; i < 6; i++)
            {
                Vector2 p = PointAxe(c, rMax, i, 1.28f);
                labels[i].style.left = p.x - 20f;
                labels[i].style.top = p.y - 7f;
            }
        }

        private void Dessiner(MeshGenerationContext ctx)
        {
            float w = contentRect.width;
            float h = contentRect.height;
            if (w < 40f || h < 40f) return;

            Painter2D p = ctx.painter2D;
            Vector2 c = new Vector2(w * 0.5f, h * 0.52f);
            float rMax = Mathf.Min(w * 0.34f, h * 0.36f);

            // Grille hexagonale 33 %, 66 %, 100 %.
            p.strokeColor = new Color(0.24f, 0.34f, 0.46f, 0.65f);
            p.lineWidth = 1f;
            float[] niveaux = { 0.33f, 0.66f, 1.0f };
            for (int n = 0; n < niveaux.Length; n++)
            {
                p.BeginPath();
                for (int i = 0; i < 6; i++)
                {
                    Vector2 pt = PointAxe(c, rMax, i, niveaux[n]);
                    if (i == 0) p.MoveTo(pt);
                    else p.LineTo(pt);
                }
                p.ClosePath();
                p.Stroke();
            }
            for (int i = 0; i < 6; i++)
            {
                p.BeginPath();
                p.MoveTo(c);
                p.LineTo(PointAxe(c, rMax, i, 1f));
                p.Stroke();
            }

            // Polygone des 6 scores cognitifs.
            float[] vals = { radar.eco, radar.adapt, radar.comm, radar.soc, radar.outil, radar.cult };
            p.fillColor = new Color(0.18f, 0.76f, 0.96f, 0.30f);
            p.strokeColor = new Color(0.24f, 0.88f, 1.0f, 0.95f);
            p.lineWidth = 2f;
            p.BeginPath();
            for (int i = 0; i < 6; i++)
            {
                float f = Mathf.Max(0.05f, Mathf.Clamp01(vals[i] / 100f));
                Vector2 pt = PointAxe(c, rMax, i, f);
                if (i == 0) p.MoveTo(pt);
                else p.LineTo(pt);
            }
            p.ClosePath();
            p.Fill();
            p.Stroke();
        }
    }
}
