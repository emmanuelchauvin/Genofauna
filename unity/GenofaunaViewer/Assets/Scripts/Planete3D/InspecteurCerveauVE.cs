// Inspecteur cérébral vectoriel interactif (UI Toolkit `Painter2D`, Étape 16).
//
// Fonctionnalités :
// - Zoom fluide à la molette (0,5× → 4,0×) centré sur le curseur ;
// - Déplacement libre (clic gauche glissé) + double-clic pour recentrer ;
// - Survol d'un neurone : surbrillance de ses câbles entrants/sortants et
//   infobulle complète (type, ID, constante de temps τ, biais, état live, câbles) ;
// - Légende intégrée : câbles excitateurs (vert), inhibiteurs (rouge),
//   récurrents CTRNN (or/ambre) et boucles sur soi vectorielles.

using System;
using System.Collections.Generic;
using Genofauna.Continent;
using UnityEngine;
using UnityEngine.UIElements;

namespace Genofauna.Planete3D
{
    public sealed class InspecteurCerveauVE : VisualElement
    {
        private DetailCreature detail;
        private float zoom = 1f;
        private Vector2 pan = Vector2.zero;
        private bool enGlissement;
        private Vector2 dernierPointeur;
        private int neuroneSurvole = -1;

        private readonly List<int> colEntrees = new List<int>(32);
        private readonly List<int> colCaches = new List<int>(64);
        private readonly List<int> colSorties = new List<int>(8);
        private Vector2[] positionsLocales = Array.Empty<Vector2>();
        private Vector2[] positionsEcran = Array.Empty<Vector2>();
        private readonly List<Label> etiquettesPool = new List<Label>(96);
        private readonly VisualElement calqueEtiquettes;

        public event Action<string> SurInfoSurvol;

        public float Zoom => zoom;

        public InspecteurCerveauVE()
        {
            style.backgroundColor = new Color(0.04f, 0.06f, 0.10f, 0.96f);
            style.borderTopWidth = 1f;
            style.borderBottomWidth = 1f;
            style.borderLeftWidth = 1f;
            style.borderRightWidth = 1f;
            Color bord = new Color(0.18f, 0.28f, 0.40f, 0.85f);
            style.borderTopColor = bord;
            style.borderBottomColor = bord;
            style.borderLeftColor = bord;
            style.borderRightColor = bord;
            style.borderTopLeftRadius = 8f;
            style.borderTopRightRadius = 8f;
            style.borderBottomLeftRadius = 8f;
            style.borderBottomRightRadius = 8f;
            style.overflow = Overflow.Hidden;
            pickingMode = PickingMode.Position;

            calqueEtiquettes = new VisualElement
            {
                pickingMode = PickingMode.Ignore
            };
            calqueEtiquettes.style.position = Position.Absolute;
            calqueEtiquettes.style.left = 0f;
            calqueEtiquettes.style.top = 0f;
            calqueEtiquettes.style.right = 0f;
            calqueEtiquettes.style.bottom = 0f;
            Add(calqueEtiquettes);

            generateVisualContent += DessinerReseau;
            RegisterCallback<WheelEvent>(SurMolette);
            RegisterCallback<PointerDownEvent>(SurPointeurBas);
            RegisterCallback<PointerMoveEvent>(SurPointeurDeplace);
            RegisterCallback<PointerUpEvent>(SurPointeurHaut);
            RegisterCallback<PointerLeaveEvent>(_ =>
            {
                enGlissement = false;
                if (neuroneSurvole != -1)
                {
                    neuroneSurvole = -1;
                    SurInfoSurvol?.Invoke("Molette : zoom · Glisser : déplacer · Survoler un neurone");
                    MarkDirtyRepaint();
                }
            });
        }

        public void DefinirDetail(DetailCreature d)
        {
            detail = d;
            MarkDirtyRepaint();
            MettreAJourEtiquettes();
        }

        public void ReinitialiserVue()
        {
            zoom = 1f;
            pan = Vector2.zero;
            MarkDirtyRepaint();
            MettreAJourEtiquettes();
        }

        public void AjusterZoom(float facteur)
        {
            zoom = Mathf.Clamp(zoom * facteur, 0.5f, 4.0f);
            MarkDirtyRepaint();
            MettreAJourEtiquettes();
        }

        private void SurMolette(WheelEvent evt)
        {
            float facteur = evt.delta.y < 0f ? 1.15f : 1f / 1.15f;
            float nouveauZoom = Mathf.Clamp(zoom * facteur, 0.5f, 4.0f);
            Vector2 centre = new Vector2(contentRect.width * 0.5f, contentRect.height * 0.5f);
            Vector2 rel = evt.localMousePosition - centre - pan;
            float ratio = nouveauZoom / Mathf.Max(0.01f, zoom);
            pan -= rel * (ratio - 1f);
            zoom = nouveauZoom;
            MarkDirtyRepaint();
            MettreAJourEtiquettes();
            evt.StopPropagation();
        }

        private void SurPointeurBas(PointerDownEvent evt)
        {
            if (evt.button != 0) return;
            if (evt.clickCount >= 2)
            {
                ReinitialiserVue();
                evt.StopPropagation();
                return;
            }
            enGlissement = true;
            dernierPointeur = evt.localPosition;
            this.CapturePointer(evt.pointerId);
            evt.StopPropagation();
        }

        private void SurPointeurDeplace(PointerMoveEvent evt)
        {
            Vector2 p = evt.localPosition;
            if (enGlissement)
            {
                pan += p - dernierPointeur;
                dernierPointeur = p;
                MarkDirtyRepaint();
                MettreAJourEtiquettes();
                evt.StopPropagation();
                return;
            }

            int trouve = TrouverNeuroneProche(p);
            if (trouve != neuroneSurvole)
            {
                neuroneSurvole = trouve;
                SurInfoSurvol?.Invoke(DecrireNeurone(trouve));
                MarkDirtyRepaint();
            }
        }

        private void SurPointeurHaut(PointerUpEvent evt)
        {
            if (!enGlissement) return;
            enGlissement = false;
            if (this.HasPointerCapture(evt.pointerId))
                this.ReleasePointer(evt.pointerId);
            evt.StopPropagation();
        }

        private int TrouverNeuroneProche(Vector2 pos)
        {
            if (detail == null || positionsEcran == null) return -1;
            float rayonSq = Mathf.Max(10f, 9f * zoom) * Mathf.Max(10f, 9f * zoom);
            int meilleur = -1;
            float bestD2 = rayonSq;
            for (int i = 0; i < positionsEcran.Length; i++)
            {
                if (!EstVisible(i)) continue;
                float d2 = (positionsEcran[i] - pos).sqrMagnitude;
                if (d2 < bestD2)
                {
                    bestD2 = d2;
                    meilleur = i;
                }
            }
            return meilleur;
        }

        private bool EstVisible(int idx)
        {
            if (detail == null) return false;
            if (idx >= detail.nb_entrees) return true;
            return colEntrees.Contains(idx);
        }

        private string DecrireNeurone(int idx)
        {
            if (detail == null || idx < 0)
                return $"Zoom ×{zoom:0.0} · Molette : zoom · Glisser : déplacer · Double-clic : centrer";

            int nE = detail.nb_entrees;
            int nS = detail.nb_sorties;
            int deg = 0;
            if (detail.cables != null)
            {
                foreach (DetailCable cb in detail.cables)
                    if (cb.actif && (cb.source == idx || cb.cible == idx)) deg++;
            }

            if (idx < nE)
            {
                float v = (detail.entrees != null && idx < detail.entrees.Length) ? detail.entrees[idx] : 0f;
                return $"Entrée [{NomEntreeCourt(detail, idx)}] · val={v:0.00} · {deg} câbles";
            }
            if (idx < nE + nS)
            {
                int k = idx - nE;
                float v = (detail.commandes != null && k < detail.commandes.Length) ? detail.commandes[k] : 0f;
                return $"Sortie [{NomSortie(detail, k)}] · cmd={v:0.00} · {deg} câbles";
            }
            int kc = idx - nE - nS;
            if (detail.neurones_caches != null && kc >= 0 && kc < detail.neurones_caches.Length)
            {
                DetailNeuroneCache nc = detail.neurones_caches[kc];
                return $"Caché #{nc.id} · τ={FormaterTau(nc.tau)} · biais={nc.biais:+0.00;-0.00;0} · h={nc.etat:+0.00;-0.00;0} · {deg} câbles";
            }
            return "";
        }

        private void CalculerDisposition(float w, float h)
        {
            colEntrees.Clear();
            colCaches.Clear();
            colSorties.Clear();
            if (detail == null || w < 40f || h < 40f) return;

            int nE = detail.nb_entrees;
            int nS = detail.nb_sorties;
            int nC = detail.neurones_caches != null ? detail.neurones_caches.Length : 0;
            int total = nE + nS + nC;
            if (total <= 0) return;

            if (positionsLocales.Length != total)
            {
                positionsLocales = new Vector2[total];
                positionsEcran = new Vector2[total];
            }

            var entreeActive = new bool[nE];
            if (detail.cables != null)
            {
                foreach (DetailCable cb in detail.cables)
                    if (cb.actif && cb.source >= 0 && cb.source < nE) entreeActive[cb.source] = true;
            }
            for (int i = 0; i < nE; i++) if (entreeActive[i]) colEntrees.Add(i);
            for (int i = 0; i < nC; i++) colCaches.Add(nE + nS + i);
            for (int i = 0; i < nS; i++) colSorties.Add(nE + i);

            float margeY = 18f;
            PlacerColonne(colEntrees, 64f, margeY, h - margeY);
            if (colCaches.Count > 18)
            {
                var g0 = new List<int>(); var g1 = new List<int>(); var g2 = new List<int>();
                for (int i = 0; i < colCaches.Count; i++)
                {
                    if (i % 3 == 0) g0.Add(colCaches[i]);
                    else if (i % 3 == 1) g1.Add(colCaches[i]);
                    else g2.Add(colCaches[i]);
                }
                PlacerColonne(g0, w * 0.40f, margeY, h - margeY);
                PlacerColonne(g1, w * 0.56f, margeY, h - margeY);
                PlacerColonne(g2, w * 0.72f, margeY, h - margeY);
            }
            else if (colCaches.Count > 8)
            {
                var g0 = new List<int>(); var g1 = new List<int>();
                for (int i = 0; i < colCaches.Count; i++)
                {
                    if ((i & 1) == 0) g0.Add(colCaches[i]);
                    else g1.Add(colCaches[i]);
                }
                PlacerColonne(g0, w * 0.46f, margeY, h - margeY);
                PlacerColonne(g1, w * 0.66f, margeY, h - margeY);
            }
            else
            {
                PlacerColonne(colCaches, w * 0.56f, margeY, h - margeY);
            }
            PlacerColonne(colSorties, w - 52f, margeY + 8f, h - margeY - 8f);

            Vector2 centre = new Vector2(w * 0.5f, h * 0.5f);
            for (int i = 0; i < total; i++)
            {
                positionsEcran[i] = centre + (positionsLocales[i] - centre) * zoom + pan;
            }
        }

        private void PlacerColonne(List<int> indices, float x, float yMin, float yMax)
        {
            int n = indices.Count;
            for (int i = 0; i < n; i++)
                positionsLocales[indices[i]] = new Vector2(x, Mathf.Lerp(yMin, yMax, n == 1 ? 0.5f : (float)i / (n - 1)));
        }

        private void DessinerReseau(MeshGenerationContext ctx)
        {
            float w = contentRect.width;
            float h = contentRect.height;
            if (detail == null || w < 30f || h < 30f) return;

            CalculerDisposition(w, h);
            int nE = detail.nb_entrees;
            int nS = detail.nb_sorties;
            int nC = detail.neurones_caches != null ? detail.neurones_caches.Length : 0;
            int total = nE + nS + nC;
            if (total == 0) return;

            Painter2D p = ctx.painter2D;

            // Grille de fond discrète.
            p.strokeColor = new Color(0.12f, 0.17f, 0.24f, 0.35f);
            p.lineWidth = 1f;
            float pas = 28f * zoom;
            if (pas >= 12f)
            {
                for (float gx = Mathf.Repeat(pan.x, pas); gx < w; gx += pas)
                {
                    p.BeginPath(); p.MoveTo(new Vector2(gx, 0f)); p.LineTo(new Vector2(gx, h)); p.Stroke();
                }
                for (float gy = Mathf.Repeat(pan.y, pas); gy < h; gy += pas)
                {
                    p.BeginPath(); p.MoveTo(new Vector2(0f, gy)); p.LineTo(new Vector2(w, gy)); p.Stroke();
                }
            }

            // 1. Câbles actifs (excitateurs, inhibiteurs, récurrents).
            if (detail.cables != null)
            {
                foreach (DetailCable cb in detail.cables)
                {
                    if (!cb.actif || cb.source < 0 || cb.source >= total || cb.cible < 0 || cb.cible >= total) continue;
                    bool lieSurvole = neuroneSurvole >= 0 && (cb.source == neuroneSurvole || cb.cible == neuroneSurvole);
                    float alphaMul = neuroneSurvole >= 0 ? (lieSurvole ? 1.0f : 0.16f) : 0.80f;
                    float ep = Mathf.Clamp((0.9f + Mathf.Abs(cb.poids) * 0.65f) * Mathf.Sqrt(zoom), 0.8f, 4.5f);
                    if (lieSurvole) ep *= 1.45f;

                    Color col = cb.recurrent
                        ? (cb.poids >= 0f ? new Color(1.0f, 0.80f, 0.22f, alphaMul) : new Color(1.0f, 0.44f, 0.16f, alphaMul))
                        : (cb.poids >= 0f ? new Color(0.24f, 0.88f, 0.52f, alphaMul) : new Color(0.95f, 0.30f, 0.34f, alphaMul));

                    p.strokeColor = col;
                    p.lineWidth = ep;
                    Vector2 a = positionsEcran[cb.source];
                    Vector2 b = positionsEcran[cb.cible];
                    if (cb.source == cb.cible)
                    {
                        float rB = 7.5f * Mathf.Sqrt(zoom);
                        p.BeginPath();
                        p.Arc(a + new Vector2(0f, -rB * 1.15f), rB, 0f, 360f);
                        p.Stroke();
                    }
                    else
                    {
                        Vector2 mid = (a + b) * 0.5f;
                        Vector2 ctrl = cb.recurrent
                            ? mid + new Vector2(0f, -18f * Mathf.Sqrt(zoom))
                            : mid + new Vector2(0f, (a.y - b.y) * 0.08f);
                        p.BeginPath();
                        p.MoveTo(a);
                        p.QuadraticCurveTo(ctrl, b);
                        p.Stroke();
                    }
                }
            }

            float rBase = Mathf.Clamp(5.5f * Mathf.Sqrt(zoom), 4.5f, 11f);

            // 2. Neurones d'entrée.
            foreach (int idx in colEntrees)
            {
                float v = (detail.entrees != null && idx < detail.entrees.Length) ? Mathf.Clamp01(detail.entrees[idx]) : 0f;
                bool interne = idx >= detail.nb_yeux * detail.nb_canaux;
                Color c = interne
                    ? Color.Lerp(new Color(0.32f, 0.24f, 0.52f), new Color(0.92f, 0.60f, 1.0f), v)
                    : Color.Lerp(new Color(0.18f, 0.30f, 0.40f), new Color(0.36f, 0.96f, 0.58f), v);
                DessinerNoeud(p, positionsEcran[idx], rBase, c, idx == neuroneSurvole);
            }

            // 3. Neurones cachés CTRNN.
            for (int k = 0; k < nC; k++)
            {
                int idx = nE + nS + k;
                DetailNeuroneCache nc = detail.neurones_caches[k];
                float act = Mathf.Clamp(nc.etat, -1f, 1f);
                Color c = act >= 0f
                    ? Color.Lerp(new Color(0.24f, 0.28f, 0.36f), new Color(1.0f, 0.84f, 0.22f), act)
                    : Color.Lerp(new Color(0.24f, 0.28f, 0.36f), new Color(0.22f, 0.68f, 1.0f), -act);
                DessinerNoeud(p, positionsEcran[idx], rBase * 1.15f, c, idx == neuroneSurvole);
            }

            // 4. Neurones de sortie.
            for (int k = 0; k < nS; k++)
            {
                int idx = nE + k;
                float v = (detail.commandes != null && k < detail.commandes.Length) ? Mathf.Clamp01(detail.commandes[k]) : 0f;
                Color c = Color.Lerp(new Color(0.18f, 0.26f, 0.34f), new Color(0.18f, 0.92f, 0.88f), v);
                DessinerNoeud(p, positionsEcran[idx], rBase * 1.25f, c, idx == neuroneSurvole);
            }
        }

        private static void DessinerNoeud(Painter2D p, Vector2 pos, float r, Color fill, bool survole)
        {
            p.fillColor = fill;
            p.BeginPath();
            p.Arc(pos, r, 0f, 360f);
            p.Fill();

            p.strokeColor = survole ? Color.white : new Color(0.82f, 0.90f, 0.98f, 0.55f);
            p.lineWidth = survole ? 2.2f : 1.0f;
            p.BeginPath();
            p.Arc(pos, r, 0f, 360f);
            p.Stroke();
        }

        private void MettreAJourEtiquettes()
        {
            float w = contentRect.width;
            float h = contentRect.height;
            if (detail == null || w < 30f || h < 30f)
            {
                MasquerEtiquettesDepuis(0);
                return;
            }
            CalculerDisposition(w, h);
            int u = 0;
            int nE = detail.nb_entrees;
            int nS = detail.nb_sorties;
            int nC = detail.neurones_caches != null ? detail.neurones_caches.Length : 0;

            foreach (int idx in colEntrees)
            {
                PlacerEtiquette(ref u, positionsEcran[idx] + new Vector2(-58f, -7f), 48f, NomEntreeCourt(detail, idx), TextAnchor.MiddleRight, new Color(0.76f, 0.86f, 0.94f));
            }
            for (int k = 0; k < nS; k++)
            {
                int idx = nE + k;
                PlacerEtiquette(ref u, positionsEcran[idx] + new Vector2(11f, -7f), 46f, NomSortie(detail, k), TextAnchor.MiddleLeft, new Color(0.62f, 0.96f, 0.92f));
            }
            if (nC <= 24 || zoom >= 1.3f)
            {
                for (int k = 0; k < nC; k++)
                {
                    int idx = nE + nS + k;
                    DetailNeuroneCache nc = detail.neurones_caches[k];
                    PlacerEtiquette(ref u, positionsEcran[idx] + new Vector2(9f, -7f), 38f, FormaterTau(nc.tau), TextAnchor.MiddleLeft, new Color(0.98f, 0.88f, 0.52f));
                }
            }
            MasquerEtiquettesDepuis(u);
        }

        private void PlacerEtiquette(ref int idxPool, Vector2 pos, float largeur, string texte, TextAnchor align, Color couleur)
        {
            while (etiquettesPool.Count <= idxPool)
            {
                var lbl = new Label { pickingMode = PickingMode.Ignore };
                lbl.style.position = Position.Absolute;
                lbl.style.fontSize = 10;
                lbl.style.height = 14f;
                lbl.style.marginLeft = 0f; lbl.style.marginRight = 0f;
                lbl.style.marginTop = 0f; lbl.style.marginBottom = 0f;
                lbl.style.paddingLeft = 0f; lbl.style.paddingRight = 0f;
                lbl.style.paddingTop = 0f; lbl.style.paddingBottom = 0f;
                calqueEtiquettes.Add(lbl);
                etiquettesPool.Add(lbl);
            }
            Label l = etiquettesPool[idxPool++];
            l.style.display = DisplayStyle.Flex;
            l.style.left = pos.x;
            l.style.top = pos.y;
            l.style.width = largeur;
            l.style.unityTextAlign = align;
            l.style.color = couleur;
            l.text = texte;
        }

        private void MasquerEtiquettesDepuis(int debut)
        {
            for (int i = debut; i < etiquettesPool.Count; i++)
                etiquettesPool[i].style.display = DisplayStyle.None;
        }

        public static string NomSortie(DetailCreature d, int k)
        {
            if (d != null && d.noms_sorties != null && k >= 0 && k < d.noms_sorties.Length && !string.IsNullOrEmpty(d.noms_sorties[k]))
                return d.noms_sorties[k];
            return NomSortie(k);
        }

        public static string NomSortie(int k)
        {
            switch (k)
            {
                case 0: return "Mot G";
                case 1: return "Mot D";
                case 2: return "Cri";
                case 3: return "Niche";
                case 4: return "SigA";
                case 5: return "SigB";
                case 6: return "Voc0";
                case 7: return "Voc1";
                case 8: return "Voc2";
                case 9: return "Outil";
                case 10: return "MemP";
                case 11: return "MemW0";
                case 12: return "MemW1";
                case 13: return "Preh";
                case 14: return "Imp";
                case 15: return "Liais";
                default: return $"S{k}";
            }
        }

        public static string FormaterTau(float tau)
        {
            if (tau <= 0f) return "inst.";
            if (tau >= 10f) return $"{tau:0}s";
            if (tau >= 1f) return $"{tau:0.0}s";
            return $"{tau:0.00}s";
        }

        public static string NomEntreeCourt(DetailCreature d, int idx)
        {
            int nYeux = d.nb_yeux * d.nb_canaux;
            if (idx >= nYeux)
            {
                int offset = idx - nYeux;
                if (d.noms_entrees_internes != null && offset >= 0 && offset < d.noms_entrees_internes.Length && !string.IsNullOrEmpty(d.noms_entrees_internes[offset]))
                    return d.noms_entrees_internes[offset];
                switch (offset)
                {
                    case 0: return "Faim";
                    case 1: return "Peur";
                    case 2: return "Fatig.";
                    case 3: return "Transp.";
                    case 4: return "Abri";
                    case 5: return "CapNid";
                    case 6: return "EcA";
                    case 7: return "EcB";
                    case 8: return "CapS";
                    case 9: return "EcAG";
                    case 10: return "EcAD";
                    case 11: return "EcBG";
                    case 12: return "EcBD";
                    case 13: return "Rep";
                    case 14: return "Fam";
                    case 15: return "RepG";
                    case 16: return "RepD";
                    case 17: return "PortOut";
                    case 18: return "CapOut";
                    case 19: return "CapCoq";
                    case 20: return "OutG";
                    case 21: return "OutD";
                    case 22: return "CoqG";
                    case 23: return "CoqD";
                    case 24: return "Sig0";
                    case 25: return "Sig1";
                    case 26: return "Sig2";
                    case 27: return "MemV0";
                    case 28: return "MemV1";
                    case 29: return "MemCf";
                    case 30: return "MemG";
                    case 31: return "MemD";
                    case 32: return "Val";
                    case 33: return "ObjG";
                    case 34: return "ObjD";
                    case 35: return "ObjLG";
                    case 36: return "ObjLD";
                    case 37: return "PortObj";
                    case 38: return "Masse";
                    case 39: return "Durete";
                    case 40: return "ObjE";
                    default: return $"Int{offset}";
                }
            }
            int oeil = idx / Math.Max(1, d.nb_canaux);
            int canal = idx % Math.Max(1, d.nb_canaux);
            string cote = (oeil % 2 == 0) ? "G" : "D";
            string c = canal == 0 ? "nr" : (canal == 1 ? "pr" : (canal == 2 ? "dg" : "al"));
            return $"{cote}{oeil / 2 + 1}.{c}";
        }
    }
}
