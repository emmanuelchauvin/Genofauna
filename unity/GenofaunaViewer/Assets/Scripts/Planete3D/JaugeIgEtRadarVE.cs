// Composants vectoriels UI Toolkit (Painter2D) pour la Grande Grille Citoyenne :
// - `JaugeIgVE` : jauge officielle de l'Indice Genofauna (`IG 0 → 10 000+`, 10 Paliers)
// - `RadarSixAxesVE` : radar cognitif à 6 axes (`Éco, Adapt, Comm, Soc, Outil, Cult`)

using UnityEngine;
using UnityEngine.UIElements;

namespace Genofauna.Planete3D
{
    public sealed class JaugeIgVE : VisualElement
    {
        private uint igScore = 1439;
        private int palierAtteint = 1;

        public JaugeIgVE()
        {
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
            for (int k = 0; k <= 10; k++)
            {
                float x = w * (k / 10f);
                bool atteint = k <= palierAtteint;
                p.strokeColor = atteint ? new Color(0.32f, 0.96f, 0.66f, 0.95f) : new Color(0.32f, 0.42f, 0.54f, 0.65f);
                p.lineWidth = k == 9 || k == 10 ? 2f : 1.2f;
                p.BeginPath();
                p.MoveTo(new Vector2(x, barY - 3f));
                p.LineTo(new Vector2(x, barY + barH + 7f));
                p.Stroke();
            }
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
