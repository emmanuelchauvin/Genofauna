// Générateur procédural de maillages organiques continus (lofting d'anneaux
// musculaires + BoneWeight normalisés pour squelette canonique à 22 os) avec
// cache par `SignatureMorphologique3D` et 3 niveaux LOD (Étape 19bis-c).
//
// Repère local unifié (rayon = 1.0) : avant = +Z, haut = +Y, droite = +X.
// - `uv0` = (hauteur dos/ventre [0..1], coordonnée longitudinale [0..1])
// - `uv2` = (coordonnée longitudinale [-1 queue .. +1 tête], zone : 0 corps, 0.55 SSS, 1.0 oeil)
// - `uv3` = (décalage de phase rad pour marche GPU LOD1/LOD2, poids patte [0..1])
// - `color` = teinte anatomique locale (carapace, griffes, bec, crocs, marques venin)

using System;
using System.Collections.Generic;
using UnityEngine;
using UnityEngine.Rendering;

namespace Genofauna.Planete3D.Faune
{
    public static class IndicesOsFaune
    {
        public const int NombreOs = 22;

        public const int Racine = 0;
        public const int Bassin = 1;
        public const int Colonne = 2;
        public const int Thorax = 3;
        public const int Cou = 4;
        public const int Tete = 5;
        public const int Machoire = 6;
        public const int Queue1 = 7;
        public const int Queue2 = 8;
        public const int Queue3 = 9;
        public const int AvHancheG = 10;
        public const int AvGenouG = 11;
        public const int AvHancheD = 12;
        public const int AvGenouD = 13;
        public const int ArHancheG = 14;
        public const int ArGenouG = 15;
        public const int ArHancheD = 16;
        public const int ArGenouD = 17;
        public const int SupBaseG = 18;
        public const int SupBoutG = 19;
        public const int SupBaseD = 20;
        public const int SupBoutD = 21;

        public static readonly int[] Parents =
        {
            -1, // 0 Racine
            Racine, // 1 Bassin
            Bassin, // 2 Colonne
            Colonne, // 3 Thorax
            Thorax, // 4 Cou
            Cou, // 5 Tete
            Tete, // 6 Machoire
            Bassin, // 7 Queue1
            Queue1, // 8 Queue2
            Queue2, // 9 Queue3
            Thorax, // 10 AvHancheG
            AvHancheG, // 11 AvGenouG
            Thorax, // 12 AvHancheD
            AvHancheD, // 13 AvGenouD
            Bassin, // 14 ArHancheG
            ArHancheG, // 15 ArGenouG
            Bassin, // 16 ArHancheD
            ArHancheD, // 17 ArGenouD
            Thorax, // 18 SupBaseG
            SupBaseG, // 19 SupBoutG
            Thorax, // 20 SupBaseD
            SupBaseD, // 21 SupBoutD
        };

        public static readonly string[] Noms =
        {
            "Racine", "Bassin", "Colonne", "Thorax", "Cou", "Tete", "Machoire",
            "Queue1", "Queue2", "Queue3",
            "AvHancheG", "AvGenouG", "AvHancheD", "AvGenouD",
            "ArHancheG", "ArGenouG", "ArHancheD", "ArGenouD",
            "SupBaseG", "SupBoutG", "SupBaseD", "SupBoutD",
        };
    }

    public sealed class JeuMaillagesCreature : IDisposable
    {
        public SignatureMorphologique3D Signature;
        public Mesh MeshLod0Skinned;
        public Mesh MeshLod1Instancie;
        public Mesh MeshLod2Instancie;
        public Vector3[] PosOsBind;
        public Vector3[] PosPiedsBind;
        public float[] LongCuisseBind;
        public float[] LongTibiaBind;
        public Matrix4x4[] BindPoses;

        public void Dispose()
        {
            Detruire(MeshLod0Skinned);
            Detruire(MeshLod1Instancie);
            Detruire(MeshLod2Instancie);
            MeshLod0Skinned = null;
            MeshLod1Instancie = null;
            MeshLod2Instancie = null;
        }

        private static void Detruire(Mesh m)
        {
            if (m == null) return;
            if (Application.isPlaying) UnityEngine.Object.Destroy(m);
            else UnityEngine.Object.DestroyImmediate(m);
        }
    }

    public sealed class CacheMaillagesFaune3D : IDisposable
    {
        private readonly Dictionary<SignatureMorphologique3D, JeuMaillagesCreature> cache =
            new Dictionary<SignatureMorphologique3D, JeuMaillagesCreature>(32);

        private readonly List<Vector3> som = new List<Vector3>(2048);
        private readonly List<Vector3> nor = new List<Vector3>(2048);
        private readonly List<Color> col = new List<Color>(2048);
        private readonly List<Vector2> uv0 = new List<Vector2>(2048);
        private readonly List<Vector2> uv2 = new List<Vector2>(2048);
        private readonly List<Vector2> uv3 = new List<Vector2>(2048);
        private readonly List<BoneWeight> bws = new List<BoneWeight>(2048);
        private readonly List<int> idx = new List<int>(4096);

        public int NombreEntrees => cache.Count;

        public JeuMaillagesCreature Obtenir(in ProfilMorphologique3D profil)
        {
            if (cache.TryGetValue(profil.Signature, out JeuMaillagesCreature jeu))
                return jeu;

            jeu = ConstruireJeu(in profil);
            cache.Add(profil.Signature, jeu);
            return jeu;
        }

        public void Dispose()
        {
            foreach (KeyValuePair<SignatureMorphologique3D, JeuMaillagesCreature> kv in cache)
                kv.Value?.Dispose();
            cache.Clear();
        }

        private JeuMaillagesCreature ConstruireJeu(in ProfilMorphologique3D p)
        {
            Vector3[] posOs = CalculerPosOsBind(in p, out Vector3[] posPieds, out float[] longCuisse, out float[] longTibia);
            var bindPoses = new Matrix4x4[IndicesOsFaune.NombreOs];
            for (int i = 0; i < IndicesOsFaune.NombreOs; i++)
                bindPoses[i] = Matrix4x4.Translate(-posOs[i]);

            Mesh m0 = ConstruireMaillage(in p, posOs, posPieds, bindPoses, 0);
            Mesh m1 = ConstruireMaillage(in p, posOs, posPieds, null, 1);
            Mesh m2 = ConstruireMaillage(in p, posOs, posPieds, null, 2);

            return new JeuMaillagesCreature
            {
                Signature = p.Signature,
                MeshLod0Skinned = m0,
                MeshLod1Instancie = m1,
                MeshLod2Instancie = m2,
                PosOsBind = posOs,
                PosPiedsBind = posPieds,
                LongCuisseBind = longCuisse,
                LongTibiaBind = longTibia,
                BindPoses = bindPoses,
            };
        }

        private static void CalculerMembreRepos(
            in ProfilMorphologique3D p, Vector3 hanche, float cote, bool estAvant, bool ecarte,
            out Vector3 genou, out Vector3 pied, out float l1, out float l2)
        {
            float ecartPied = ecarte ? 0.48f : 0.04f;
            pied = new Vector3(hanche.x + cote * ecartPied, 0.02f, hanche.z);
            float dRepos = Mathf.Max(0.24f, Vector3.Distance(hanche, pied));
            l1 = dRepos * 0.59f;
            l2 = dRepos * 0.61f;
            Vector3 pole = SqueletteCreature3D.CalculerPoleMembre(p.Archetype, cote, estAvant, ecarte);
            genou = SqueletteCreature3D.ResoudreIk2Os(hanche, pied, l1, l2, pole);
        }

        private static Vector3[] CalculerPosOsBind(
            in ProfilMorphologique3D p,
            out Vector3[] posPieds,
            out float[] longCuisse,
            out float[] longTibia)
        {
            var os = new Vector3[IndicesOsFaune.NombreOs];
            posPieds = new Vector3[IndicesOsFaune.NombreOs];
            longCuisse = new float[IndicesOsFaune.NombreOs];
            longTibia = new float[IndicesOsFaune.NombreOs];

            float y = p.GardeAuSol;
            float lc = p.LongCorps;
            float lw = p.LargCorps;
            float lh = p.HautCorps;

            os[IndicesOsFaune.Racine] = Vector3.zero;
            os[IndicesOsFaune.Bassin] = new Vector3(0f, y, -lc * 0.42f);
            os[IndicesOsFaune.Colonne] = new Vector3(0f, y + lh * 0.06f, 0f);
            os[IndicesOsFaune.Thorax] = new Vector3(0f, y + lh * 0.08f, lc * 0.42f);

            float elevCou = p.Archetype == ArchetypeLocomotion.Nageur ? 0f : p.LongCou * 0.48f;
            os[IndicesOsFaune.Cou] = os[IndicesOsFaune.Thorax] + new Vector3(0f, elevCou * 0.45f, lc * 0.25f + p.LongCou * 0.35f);
            os[IndicesOsFaune.Tete] = os[IndicesOsFaune.Thorax] + new Vector3(0f, elevCou, lc * 0.30f + p.LongCou);
            os[IndicesOsFaune.Machoire] = os[IndicesOsFaune.Tete] + new Vector3(0f, -p.RayonTete * 0.30f, p.RayonTete * 0.36f);

            os[IndicesOsFaune.Queue1] = os[IndicesOsFaune.Bassin] + new Vector3(0f, -lh * 0.04f, -p.LongQueue * 0.34f);
            os[IndicesOsFaune.Queue2] = os[IndicesOsFaune.Queue1] + new Vector3(0f, -lh * 0.04f, -p.LongQueue * 0.34f);
            os[IndicesOsFaune.Queue3] = os[IndicesOsFaune.Queue2] + new Vector3(0f, 0f, -p.LongQueue * 0.32f);

            // Hanches / genoux / pieds de repos avec longueurs exactement appariées à l'IK 2-os.
            bool ecarte = p.Archetype == ArchetypeLocomotion.Hexapode;
            float ecartAv = ecarte ? lw * 0.92f : lw * 0.62f;
            float ecartAr = ecarte ? lw * 0.90f : lw * 0.58f;
            float zAv = os[IndicesOsFaune.Thorax].z;
            float zAr = os[IndicesOsFaune.Bassin].z;
            float yHanche = y - lh * 0.18f;

            os[IndicesOsFaune.AvHancheG] = new Vector3(-ecartAv, yHanche, zAv);
            CalculerMembreRepos(in p, os[IndicesOsFaune.AvHancheG], -1f, true, ecarte,
                out os[IndicesOsFaune.AvGenouG], out posPieds[IndicesOsFaune.AvGenouG],
                out longCuisse[IndicesOsFaune.AvHancheG], out longTibia[IndicesOsFaune.AvGenouG]);

            os[IndicesOsFaune.AvHancheD] = new Vector3(ecartAv, yHanche, zAv);
            CalculerMembreRepos(in p, os[IndicesOsFaune.AvHancheD], 1f, true, ecarte,
                out os[IndicesOsFaune.AvGenouD], out posPieds[IndicesOsFaune.AvGenouD],
                out longCuisse[IndicesOsFaune.AvHancheD], out longTibia[IndicesOsFaune.AvGenouD]);

            os[IndicesOsFaune.ArHancheG] = new Vector3(-ecartAr, yHanche, zAr);
            CalculerMembreRepos(in p, os[IndicesOsFaune.ArHancheG], -1f, false, ecarte,
                out os[IndicesOsFaune.ArGenouG], out posPieds[IndicesOsFaune.ArGenouG],
                out longCuisse[IndicesOsFaune.ArHancheG], out longTibia[IndicesOsFaune.ArGenouG]);

            os[IndicesOsFaune.ArHancheD] = new Vector3(ecartAr, yHanche, zAr);
            CalculerMembreRepos(in p, os[IndicesOsFaune.ArHancheD], 1f, false, ecarte,
                out os[IndicesOsFaune.ArGenouD], out posPieds[IndicesOsFaune.ArGenouD],
                out longCuisse[IndicesOsFaune.ArHancheD], out longTibia[IndicesOsFaune.ArGenouD]);

            // Membres supérieurs : ailes, bras préhensiles, nageoires pectorales ou pattes médianes.
            if (p.Archetype == ArchetypeLocomotion.Volant)
            {
                float env = p.EnvergureAile;
                os[IndicesOsFaune.SupBaseG] = os[IndicesOsFaune.Thorax] + new Vector3(-lw * 0.72f, lh * 0.28f, 0.05f);
                os[IndicesOsFaune.SupBoutG] = os[IndicesOsFaune.SupBaseG] + new Vector3(-env * 0.50f, 0.18f, -0.15f);
                os[IndicesOsFaune.SupBaseD] = os[IndicesOsFaune.Thorax] + new Vector3(lw * 0.72f, lh * 0.28f, 0.05f);
                os[IndicesOsFaune.SupBoutD] = os[IndicesOsFaune.SupBaseD] + new Vector3(env * 0.50f, 0.18f, -0.15f);
            }
            else if (p.Archetype == ArchetypeLocomotion.ExotiquePrehensile)
            {
                os[IndicesOsFaune.SupBaseG] = os[IndicesOsFaune.Thorax] + new Vector3(-lw * 0.74f, lh * 0.12f, 0.18f);
                os[IndicesOsFaune.SupBoutG] = os[IndicesOsFaune.SupBaseG] + new Vector3(-0.18f, -0.18f, 0.52f);
                os[IndicesOsFaune.SupBaseD] = os[IndicesOsFaune.Thorax] + new Vector3(lw * 0.74f, lh * 0.12f, 0.18f);
                os[IndicesOsFaune.SupBoutD] = os[IndicesOsFaune.SupBaseD] + new Vector3(0.18f, -0.18f, 0.52f);
            }
            else if (p.Archetype == ArchetypeLocomotion.Nageur)
            {
                os[IndicesOsFaune.SupBaseG] = os[IndicesOsFaune.Thorax] + new Vector3(-lw * 0.80f, -lh * 0.10f, 0.08f);
                os[IndicesOsFaune.SupBoutG] = os[IndicesOsFaune.SupBaseG] + new Vector3(-0.62f, -0.06f, -0.35f);
                os[IndicesOsFaune.SupBaseD] = os[IndicesOsFaune.Thorax] + new Vector3(lw * 0.80f, -lh * 0.10f, 0.08f);
                os[IndicesOsFaune.SupBoutD] = os[IndicesOsFaune.SupBaseD] + new Vector3(0.62f, -0.06f, -0.35f);
            }
            else
            {
                float zMil = 0.5f * (zAv + zAr);
                float ecartMil = ecarte ? lw * 0.98f : lw * 0.60f;
                os[IndicesOsFaune.SupBaseG] = new Vector3(-ecartMil, yHanche, zMil);
                CalculerMembreRepos(in p, os[IndicesOsFaune.SupBaseG], -1f, false, ecarte,
                    out os[IndicesOsFaune.SupBoutG], out posPieds[IndicesOsFaune.SupBoutG],
                    out longCuisse[IndicesOsFaune.SupBaseG], out longTibia[IndicesOsFaune.SupBoutG]);

                os[IndicesOsFaune.SupBaseD] = new Vector3(ecartMil, yHanche, zMil);
                CalculerMembreRepos(in p, os[IndicesOsFaune.SupBaseD], 1f, false, ecarte,
                    out os[IndicesOsFaune.SupBoutD], out posPieds[IndicesOsFaune.SupBoutD],
                    out longCuisse[IndicesOsFaune.SupBaseD], out longTibia[IndicesOsFaune.SupBoutD]);
            }

            return os;
        }

        private Mesh ConstruireMaillage(in ProfilMorphologique3D p, Vector3[] os, Vector3[] posPieds, Matrix4x4[] bindPoses, int lod)
        {
            som.Clear(); nor.Clear(); col.Clear(); uv0.Clear(); uv2.Clear(); uv3.Clear(); bws.Clear(); idx.Clear();

            bool avecBones = lod == 0 && bindPoses != null;
            int segsRadial = lod == 0 ? 14 : (lod == 1 ? 8 : 5);
            int segsMembre = lod == 0 ? 8 : 5;

            // 1. Corps organique continu par lofting (queue3 -> bassin -> colonne -> thorax -> cou -> tête -> museau).
            ConstruireCorpsLofte(in p, os, segsRadial, lod);

            // 2. Mâchoire inférieure articulée & ornements buccaux (bec / crocs / trompe).
            ConstruireTeteDetails(in p, os, lod);

            // 3. Yeux brillants dérivés du génome (`NbPairesYeux`, `AngleOeilPrincipal`).
            if (lod <= 1)
                ConstruireYeux(in p, os);

            // 4. Carapace dorsale, crête exotique, marques venin.
            if (p.Carapace > 0.14f)
                ConstruireCarapace(in p, os, lod);
            if (p.ACreteExotique && lod <= 1)
                ConstruireCreteDorsale(in p, os);
            if (p.Venin > 0.25f && lod == 0)
                ConstruireGlandesVenin(in p, os);

            // 5. Membres / ailes / nageoires selon l'archétype.
            if (p.Archetype == ArchetypeLocomotion.Nageur)
            {
                ConstruireNageoires(in p, os, lod);
            }
            else if (p.Archetype == ArchetypeLocomotion.Volant)
            {
                ConstruireAiles(in p, os, lod);
                ConstruireMembre2Os(os[IndicesOsFaune.ArHancheG], os[IndicesOsFaune.ArGenouG], posPieds[IndicesOsFaune.ArGenouG],
                    0.12f, 0.07f, 0.045f, IndicesOsFaune.ArHancheG, IndicesOsFaune.ArGenouG, segsMembre, new Color(0.76f, 0.68f, 0.56f), lod, 0f);
                ConstruireMembre2Os(os[IndicesOsFaune.ArHancheD], os[IndicesOsFaune.ArGenouD], posPieds[IndicesOsFaune.ArGenouD],
                    0.12f, 0.07f, 0.045f, IndicesOsFaune.ArHancheD, IndicesOsFaune.ArGenouD, segsMembre, new Color(0.76f, 0.68f, 0.56f), lod, Mathf.PI);
            }
            else if (p.Archetype == ArchetypeLocomotion.Bipede)
            {
                ConstruireMembre2Os(os[IndicesOsFaune.ArHancheG], os[IndicesOsFaune.ArGenouG], posPieds[IndicesOsFaune.ArGenouG],
                    0.22f, 0.14f, 0.09f, IndicesOsFaune.ArHancheG, IndicesOsFaune.ArGenouG, segsMembre, Color.white, lod, 0f);
                ConstruireMembre2Os(os[IndicesOsFaune.ArHancheD], os[IndicesOsFaune.ArGenouD], posPieds[IndicesOsFaune.ArGenouD],
                    0.22f, 0.14f, 0.09f, IndicesOsFaune.ArHancheD, IndicesOsFaune.ArGenouD, segsMembre, Color.white, lod, Mathf.PI);
            }
            else if (p.Archetype == ArchetypeLocomotion.Quadrupede || p.Archetype == ArchetypeLocomotion.ExotiquePrehensile || p.Archetype == ArchetypeLocomotion.Hexapode)
            {
                float ep = Mathf.Lerp(0.19f, 0.12f, p.Elancement);
                bool hex = p.Archetype == ArchetypeLocomotion.Hexapode;
                float pAvG = 0f;
                float pArD = hex ? Mathf.PI : 0.22f * Mathf.PI;
                float pAvD = Mathf.PI;
                float pArG = hex ? 0f : 1.22f * Mathf.PI;

                ConstruireMembre2Os(os[IndicesOsFaune.AvHancheG], os[IndicesOsFaune.AvGenouG], posPieds[IndicesOsFaune.AvGenouG],
                    ep, ep * 0.68f, ep * 0.46f, IndicesOsFaune.AvHancheG, IndicesOsFaune.AvGenouG, segsMembre, Color.white, lod, pAvG);
                ConstruireMembre2Os(os[IndicesOsFaune.AvHancheD], os[IndicesOsFaune.AvGenouD], posPieds[IndicesOsFaune.AvGenouD],
                    ep, ep * 0.68f, ep * 0.46f, IndicesOsFaune.AvHancheD, IndicesOsFaune.AvGenouD, segsMembre, Color.white, lod, pAvD);
                ConstruireMembre2Os(os[IndicesOsFaune.ArHancheG], os[IndicesOsFaune.ArGenouG], posPieds[IndicesOsFaune.ArGenouG],
                    ep * 1.08f, ep * 0.72f, ep * 0.48f, IndicesOsFaune.ArHancheG, IndicesOsFaune.ArGenouG, segsMembre, Color.white, lod, pArG);
                ConstruireMembre2Os(os[IndicesOsFaune.ArHancheD], os[IndicesOsFaune.ArGenouD], posPieds[IndicesOsFaune.ArGenouD],
                    ep * 1.08f, ep * 0.72f, ep * 0.48f, IndicesOsFaune.ArHancheD, IndicesOsFaune.ArGenouD, segsMembre, Color.white, lod, pArD);

                if (p.Archetype == ArchetypeLocomotion.ExotiquePrehensile)
                {
                    // Paire de bras préhensiles articulés orientés vers l'avant (outils P3/P4).
                    ConstruireBrasPrehensile(os[IndicesOsFaune.SupBaseG], os[IndicesOsFaune.SupBoutG], -1f, IndicesOsFaune.SupBaseG, IndicesOsFaune.SupBoutG, segsMembre);
                    ConstruireBrasPrehensile(os[IndicesOsFaune.SupBaseD], os[IndicesOsFaune.SupBoutD], 1f, IndicesOsFaune.SupBaseD, IndicesOsFaune.SupBoutD, segsMembre);
                }
                else if (hex)
                {
                    // Tripode alterné : SupG dans groupe B (PI), SupD dans groupe A (0).
                    ConstruireMembre2Os(os[IndicesOsFaune.SupBaseG], os[IndicesOsFaune.SupBoutG], posPieds[IndicesOsFaune.SupBoutG],
                        ep * 0.94f, ep * 0.62f, ep * 0.42f, IndicesOsFaune.SupBaseG, IndicesOsFaune.SupBoutG, segsMembre, Color.white, lod, Mathf.PI);
                    ConstruireMembre2Os(os[IndicesOsFaune.SupBaseD], os[IndicesOsFaune.SupBoutD], posPieds[IndicesOsFaune.SupBoutD],
                        ep * 0.94f, ep * 0.62f, ep * 0.42f, IndicesOsFaune.SupBaseD, IndicesOsFaune.SupBoutD, segsMembre, Color.white, lod, 0f);
                }
            }

            var mesh = new Mesh { name = $"Faune_{p.Archetype}_LOD{lod}_{p.Signature.Cle:X}" };
            if (som.Count > 65000) mesh.indexFormat = IndexFormat.UInt32;
            mesh.SetVertices(som);
            mesh.SetNormals(nor);
            mesh.SetColors(col);
            mesh.SetUVs(0, uv0);
            mesh.SetUVs(1, uv2);
            mesh.SetUVs(2, uv3);
            mesh.SetTriangles(idx, 0, true);
            if (avecBones)
            {
                mesh.boneWeights = bws.ToArray();
                mesh.bindposes = bindPoses;
            }
            mesh.RecalculateBounds();
            return mesh;
        }

        private void ConstruireCorpsLofte(in ProfilMorphologique3D p, Vector3[] os, int segsRad, int lod)
        {
            Vector3 q3 = os[IndicesOsFaune.Queue3];
            Vector3 q2 = os[IndicesOsFaune.Queue2];
            Vector3 q1 = os[IndicesOsFaune.Queue1];
            Vector3 bas = os[IndicesOsFaune.Bassin];
            Vector3 colPt = os[IndicesOsFaune.Colonne];
            Vector3 tho = os[IndicesOsFaune.Thorax];
            Vector3 cou = os[IndicesOsFaune.Cou];
            Vector3 tete = os[IndicesOsFaune.Tete];
            Vector3 museau = tete + new Vector3(0f, -p.RayonTete * 0.08f, p.RayonTete * (p.EstCarnivore ? 1.25f : 1.02f));

            float lw = p.LargCorps;
            float lh = p.HautCorps;
            float rt = p.RayonTete;
            float rQ0 = lw * 0.34f;
            float waist = p.Archetype == ArchetypeLocomotion.Hexapode ? 0.56f : 0.84f;

            // Anneaux du corps continu : position, demi-largeur, demi-hauteur, osA, osB, poidsA, uvLong.
            var anneaux = new List<(Vector3 pos, float rx, float ry, int osA, int osB, float wA, float uLong)>(14);
            anneaux.Add((q3 + new Vector3(0f, 0f, -0.10f), 0.03f, 0.03f, IndicesOsFaune.Queue3, IndicesOsFaune.Queue2, 1f, -1.0f));
            anneaux.Add((q3, rQ0 * 0.24f, rQ0 * 0.24f, IndicesOsFaune.Queue3, IndicesOsFaune.Queue2, 0.80f, -0.86f));
            if (lod == 0)
                anneaux.Add((Vector3.Lerp(q3, q2, 0.5f), rQ0 * 0.42f, rQ0 * 0.40f, IndicesOsFaune.Queue2, IndicesOsFaune.Queue3, 0.65f, -0.72f));
            anneaux.Add((q2, rQ0 * 0.62f, rQ0 * 0.58f, IndicesOsFaune.Queue2, IndicesOsFaune.Queue1, 0.72f, -0.60f));
            anneaux.Add((q1, rQ0 * 0.90f, rQ0 * 0.82f, IndicesOsFaune.Queue1, IndicesOsFaune.Bassin, 0.68f, -0.44f));
            anneaux.Add((bas, lw * 0.88f, lh * 0.84f, IndicesOsFaune.Bassin, IndicesOsFaune.Colonne, 0.78f, -0.26f));
            if (lod <= 1)
                anneaux.Add((colPt, lw * waist, lh * waist * 0.98f, IndicesOsFaune.Colonne, IndicesOsFaune.Thorax, 0.65f, 0.0f));
            anneaux.Add((tho, lw * 1.04f, lh * 1.02f, IndicesOsFaune.Thorax, IndicesOsFaune.Colonne, 0.82f, 0.24f));
            if (lod == 0)
                anneaux.Add((Vector3.Lerp(tho, cou, 0.55f), lw * 0.70f, lh * 0.72f, IndicesOsFaune.Thorax, IndicesOsFaune.Cou, 0.55f, 0.42f));
            anneaux.Add((cou, rt * 0.62f, rt * 0.64f, IndicesOsFaune.Cou, IndicesOsFaune.Tete, 0.62f, 0.58f));
            anneaux.Add((tete, rt * 0.92f, rt * 0.84f, IndicesOsFaune.Tete, IndicesOsFaune.Cou, 0.88f, 0.78f));
            anneaux.Add((Vector3.Lerp(tete, museau, 0.65f), rt * 0.56f, rt * 0.48f, IndicesOsFaune.Tete, IndicesOsFaune.Tete, 1f, 0.92f));
            anneaux.Add((museau, 0.04f, 0.04f, IndicesOsFaune.Tete, IndicesOsFaune.Tete, 1f, 1.0f));

            AjouterTubeLofte(anneaux, segsRad, Color.white, 0.0f);
        }

        private void ConstruireTeteDetails(in ProfilMorphologique3D p, Vector3[] os, int lod)
        {
            Vector3 tete = os[IndicesOsFaune.Tete];
            Vector3 mach = os[IndicesOsFaune.Machoire];
            float rt = p.RayonTete;

            // Mâchoire inférieure articulée (os Machoire).
            Color cMach = new Color(0.88f, 0.85f, 0.78f);
            Vector3 boutMach = mach + new Vector3(0f, -rt * 0.08f, rt * (p.EstCarnivore ? 0.84f : 0.62f));
            AjouterSegmentOs(mach, boutMach, rt * 0.34f, rt * 0.14f, IndicesOsFaune.Machoire, IndicesOsFaune.Tete, 0.9f, lod == 0 ? 7 : 4, cMach, 0.0f, 0.82f);

            // Bec, crocs ou oreilles selon TypeBouche / Machoire.
            if (p.TypeBouche == 1 && p.Machoire < 0.12f)
            {
                Color cBec = new Color(0.92f, 0.74f, 0.30f);
                AjouterSegmentOs(tete + new Vector3(0f, -rt * 0.04f, rt * 0.78f),
                    tete + new Vector3(0f, -rt * 0.14f, rt * 1.48f), rt * 0.22f, 0.02f,
                    IndicesOsFaune.Tete, IndicesOsFaune.Tete, 1f, 5, cBec, 0.0f, 0.96f);
            }
            else if (p.Machoire >= 0.08f || p.TypeBouche == 2)
            {
                Color cCroc = new Color(0.96f, 0.92f, 0.80f);
                float longC = rt * (0.58f + 0.50f * p.Machoire);
                for (int s = -1; s <= 1; s += 2)
                {
                    Vector3 bC = tete + new Vector3(s * rt * 0.34f, -rt * 0.14f, rt * 0.76f);
                    Vector3 tC = bC + new Vector3(s * rt * 0.10f, -longC * 0.34f, longC * 0.72f);
                    AjouterSegmentOs(bC, tC, rt * 0.09f, 0.02f, IndicesOsFaune.Tete, IndicesOsFaune.Machoire, 0.85f, 4, cCroc, 0.0f, 0.94f);
                }
            }
            else if (p.TypeBouche == 3)
            {
                Color cTrompe = new Color(0.90f, 0.76f, 0.74f);
                AjouterSegmentOs(tete + new Vector3(0f, -rt * 0.08f, rt * 0.78f),
                    tete + new Vector3(0f, -rt * 0.36f, rt * 1.38f), rt * 0.18f, rt * 0.11f,
                    IndicesOsFaune.Tete, IndicesOsFaune.Tete, 1f, 5, cTrompe, 0.55f, 0.96f);
            }
            else if (lod == 0 && p.Archetype != ArchetypeLocomotion.Nageur)
            {
                // Oreilles sensibles translucides (SSS).
                for (int s = -1; s <= 1; s += 2)
                {
                    Vector3 bO = tete + new Vector3(s * rt * 0.50f, rt * 0.52f, -rt * 0.22f);
                    Vector3 tO = bO + new Vector3(s * rt * 0.28f, rt * 0.54f, -rt * 0.24f);
                    AjouterSegmentOs(bO, tO, rt * 0.14f, 0.03f, IndicesOsFaune.Tete, IndicesOsFaune.Tete, 1f, 4, Color.white, 0.55f, 0.75f);
                }
            }
        }

        private void ConstruireYeux(in ProfilMorphologique3D p, Vector3[] os)
        {
            Vector3 tete = os[IndicesOsFaune.Tete];
            float rt = p.RayonTete;
            for (int pIdx = 0; pIdx < p.NbPairesYeux; pIdx++)
            {
                float ang = pIdx == 0 ? p.AngleOeilPrincipal : Mathf.Clamp(p.AngleOeilPrincipal + pIdx * 0.42f, 0.22f, 1.55f);
                float av = Mathf.Cos(ang) * 0.78f;
                float lat = Mathf.Max(0.28f, Mathf.Sin(ang) * 0.86f);
                float hO = pIdx == 0 ? 0.36f : 0.28f;
                float rO = p.EchelleOeil * (pIdx == 0 ? 1.0f : 0.72f);

                for (int s = -1; s <= 1; s += 2)
                {
                    Vector3 cO = tete + new Vector3(s * rt * lat, rt * hO, rt * av);
                    AjouterSphereOeil(cO, rO, IndicesOsFaune.Tete);
                }
            }
        }

        private void ConstruireCarapace(in ProfilMorphologique3D p, Vector3[] os, int lod)
        {
            Vector3 centre = Vector3.Lerp(os[IndicesOsFaune.Bassin], os[IndicesOsFaune.Thorax], 0.5f)
                + new Vector3(0f, p.HautCorps * 0.48f, 0f);
            Color cCar = new Color(0.62f, 0.58f, 0.50f);
            int segs = lod == 0 ? 10 : 6;
            float rx = p.LargCorps * (1.02f + 0.16f * p.Carapace);
            float ry = p.HautCorps * (0.42f + 0.26f * p.Carapace);
            float rz = p.LongCorps * (0.64f + 0.14f * p.Carapace);
            AjouterEllipsoideOs(centre, rx, ry, rz, IndicesOsFaune.Colonne, IndicesOsFaune.Thorax, 0.65f, segs, cCar, 0.0f, 0.0f);
        }

        private void ConstruireCreteDorsale(in ProfilMorphologique3D p, Vector3[] os)
        {
            Color cCrete = p.EstRecurrent ? new Color(0.98f, 0.86f, 0.44f) : new Color(0.82f, 0.76f, 0.68f);
            Vector3 p0 = os[IndicesOsFaune.Thorax] + new Vector3(0f, p.HautCorps * 0.88f, 0.10f);
            Vector3 p1 = os[IndicesOsFaune.Colonne] + new Vector3(0f, p.HautCorps * 0.80f, -0.05f);
            AjouterSegmentOs(p0, p0 + new Vector3(0f, 0.40f, -0.18f), 0.12f, 0.02f, IndicesOsFaune.Thorax, IndicesOsFaune.Thorax, 1f, 4, cCrete, 0.55f, 0.25f);
            AjouterSegmentOs(p1, p1 + new Vector3(0f, 0.30f, -0.16f), 0.10f, 0.02f, IndicesOsFaune.Colonne, IndicesOsFaune.Colonne, 1f, 4, cCrete, 0.55f, 0.0f);
        }

        private void ConstruireGlandesVenin(in ProfilMorphologique3D p, Vector3[] os)
        {
            Color cVen = new Color(0.76f, 0.22f, 0.96f);
            Vector3 p0 = os[IndicesOsFaune.Thorax] + new Vector3(0f, p.HautCorps * 0.92f, 0.05f);
            AjouterEllipsoideOs(p0, 0.16f, 0.12f, 0.22f, IndicesOsFaune.Thorax, IndicesOsFaune.Thorax, 1f, 6, cVen, 0.55f, 0.2f);
        }

        private void ConstruireNageoires(in ProfilMorphologique3D p, Vector3[] os, int lod)
        {
            // Dorsale + pectorales + caudale en croissant (SSS membrane).
            Color cNag = new Color(0.84f, 0.94f, 0.98f);
            Vector3 pDors = os[IndicesOsFaune.Colonne] + new Vector3(0f, p.HautCorps * 0.78f, 0f);
            AjouterAileronOs(pDors, Vector3.up, Vector3.back, 0.58f, 0.68f, IndicesOsFaune.Colonne, cNag, 0.55f, 0.0f);

            AjouterAileronOs(os[IndicesOsFaune.SupBaseG], new Vector3(-0.92f, -0.16f, -0.35f).normalized, Vector3.back, 0.68f, 0.38f, IndicesOsFaune.SupBaseG, cNag, 0.55f, 0.2f);
            AjouterAileronOs(os[IndicesOsFaune.SupBaseD], new Vector3(0.92f, -0.16f, -0.35f).normalized, Vector3.back, 0.68f, 0.38f, IndicesOsFaune.SupBaseD, cNag, 0.55f, 0.2f);

            Vector3 q3 = os[IndicesOsFaune.Queue3];
            AjouterAileronOs(q3, new Vector3(0f, 0.72f, -0.69f), Vector3.up, 0.56f, 0.36f, IndicesOsFaune.Queue3, cNag, 0.55f, -0.95f);
            AjouterAileronOs(q3, new Vector3(0f, -0.68f, -0.73f), Vector3.down, 0.44f, 0.30f, IndicesOsFaune.Queue3, cNag, 0.55f, -0.95f);
        }

        private void ConstruireAiles(in ProfilMorphologique3D p, Vector3[] os, int lod)
        {
            float env = p.EnvergureAile;
            int segs = lod == 0 ? 6 : 4;
            for (int s = -1; s <= 1; s += 2)
            {
                int osBase = s < 0 ? IndicesOsFaune.SupBaseG : IndicesOsFaune.SupBaseD;
                int osBout = s < 0 ? IndicesOsFaune.SupBoutG : IndicesOsFaune.SupBoutD;
                Vector3 epaule = os[osBase];
                Vector3 coude = os[osBout];
                Vector3 pointe = coude + new Vector3(s * env * 0.56f, 0.10f, -0.28f);
                Vector3 bordAr = epaule + new Vector3(s * env * 0.14f, -0.05f, -p.LongCorps * 0.72f);
                Vector3 bordAr2 = coude + new Vector3(0f, -0.04f, -p.LongCorps * 0.52f);

                AjouterSegmentOs(epaule, coude, 0.11f, 0.08f, osBase, osBout, 0.70f, segs, Color.white, 0.55f, 0.15f);
                AjouterSegmentOs(coude, pointe, 0.08f, 0.03f, osBout, osBout, 1f, segs, new Color(0.84f, 0.80f, 0.76f), 0.55f, 0.10f);

                AjouterTriangleDoubleOs(epaule, coude, bordAr, osBase, osBout, 0.65f, Color.white, 0.55f, 0.1f);
                AjouterTriangleDoubleOs(coude, bordAr2, bordAr, osBout, osBase, 0.65f, Color.white, 0.55f, 0.0f);
                AjouterTriangleDoubleOs(coude, pointe, bordAr2, osBout, osBout, 1f, new Color(0.82f, 0.78f, 0.74f), 0.55f, -0.1f);
            }
            // Éventail caudal.
            Vector3 q2 = os[IndicesOsFaune.Queue2];
            AjouterTriangleDoubleOs(q2, q2 + new Vector3(-0.48f, 0.02f, -0.62f), q2 + new Vector3(0.48f, 0.02f, -0.62f),
                IndicesOsFaune.Queue2, IndicesOsFaune.Queue3, 0.55f, Color.white, 0.55f, -0.82f);
        }

        private void ConstruireBrasPrehensile(Vector3 basePt, Vector3 boutPt, float cote, int osBase, int osBout, int segs)
        {
            Vector3 coude = Vector3.Lerp(basePt, boutPt, 0.52f) + new Vector3(cote * 0.10f, -0.12f, 0.04f);
            AjouterSegmentOs(basePt, coude, 0.12f, 0.085f, osBase, osBout, 0.78f, segs, Color.white, 0.0f, 0.35f);
            AjouterSegmentOs(coude, boutPt, 0.085f, 0.06f, osBout, osBout, 1f, segs, new Color(0.86f, 0.82f, 0.76f), 0.0f, 0.45f);
            // Pince/main à 2 doigts organiques.
            Vector3 main = boutPt + new Vector3(-cote * 0.04f, -0.02f, 0.18f);
            AjouterSegmentOs(boutPt, main, 0.05f, 0.02f, osBout, osBout, 1f, 4, new Color(0.76f, 0.70f, 0.62f), 0.55f, 0.50f);
        }

        private void ConstruireMembre2Os(
            Vector3 hanche, Vector3 genou, Vector3 pied,
            float rHanche, float rGenou, float rPied,
            int osHanche, int osGenou, int segs, Color teinte, int lod, float phaseGpu)
        {
            BoneWeight bwHanche = FaireBw(osHanche, osGenou, 1.0f);
            BoneWeight bwGenou = FaireBw(osHanche, osGenou, 0.50f);
            BoneWeight bwPied = FaireBw(osGenou, osHanche, 1.0f);

            AjouterSegmentMembre(hanche, genou, rHanche, rGenou, bwHanche, bwGenou,
                new Vector2(phaseGpu, 0.0f), new Vector2(phaseGpu, 0.52f), segs, teinte);
            AjouterSegmentMembre(genou, pied, rGenou, rPied, bwGenou, bwPied,
                new Vector2(phaseGpu, 0.52f), new Vector2(phaseGpu, 1.0f), segs, teinte * 0.90f);
            if (lod <= 1)
            {
                Vector3 avantPied = pied + new Vector3(0f, 0.02f, rPied * 2.2f);
                AjouterSegmentMembre(pied, avantPied, rPied * 1.15f, rPied * 0.55f, bwPied, bwPied,
                    new Vector2(phaseGpu, 1.0f), new Vector2(phaseGpu, 1.0f), 4, teinte * 0.76f);
            }
        }

        private void AjouterSegmentMembre(
            Vector3 a, Vector3 bPt, float rA, float rB,
            BoneWeight bwA, BoneWeight bwB,
            Vector2 uv3A, Vector2 uv3B,
            int segs, Color teinte)
        {
            Vector3 axe = bPt - a;
            float len = axe.magnitude;
            if (len < 1e-4f) return;
            Vector3 f = axe / len;
            Vector3 refUp = Mathf.Abs(f.y) < 0.90f ? Vector3.up : Vector3.forward;
            Vector3 rt = Vector3.Cross(refUp, f).normalized;
            Vector3 up = Vector3.Cross(f, rt).normalized;

            int debut = som.Count;
            for (int i = 0; i <= segs; i++)
            {
                float u = (float)i / segs;
                float ang = u * Mathf.PI * 2f;
                Vector3 dir = rt * Mathf.Cos(ang) + up * Mathf.Sin(ang);
                float hDos = dir.y * 0.5f + 0.5f;
                som.Add(a + dir * rA); nor.Add(dir); col.Add(teinte); uv0.Add(new Vector2(hDos, 0f)); uv2.Add(Vector2.zero); uv3.Add(uv3A); bws.Add(bwA);
                som.Add(bPt + dir * rB); nor.Add(dir); col.Add(teinte); uv0.Add(new Vector2(hDos, 1f)); uv2.Add(Vector2.zero); uv3.Add(uv3B); bws.Add(bwB);
            }
            for (int i = 0; i < segs; i++)
            {
                int a0 = debut + i * 2, b0 = a0 + 1, a1 = a0 + 2, b1 = a0 + 3;
                idx.Add(a0); idx.Add(b0); idx.Add(b1);
                idx.Add(a0); idx.Add(b1); idx.Add(a1);
            }
        }

        // -------------------------------------------------------------------
        // Primitives géométriques skinnées
        // -------------------------------------------------------------------

        private void AjouterTubeLofte(
            List<(Vector3 pos, float rx, float ry, int osA, int osB, float wA, float uLong)> anneaux,
            int segsRad, Color teinte, float zone)
        {
            int debut = som.Count;
            for (int r = 0; r < anneaux.Count; r++)
            {
                var a = anneaux[r];
                var bw = FaireBw(a.osA, a.osB, a.wA);
                float v = (float)r / Mathf.Max(1, anneaux.Count - 1);
                for (int i = 0; i <= segsRad; i++)
                {
                    float ang = (float)i / segsRad * Mathf.PI * 2f;
                    float ca = Mathf.Cos(ang);
                    float sa = Mathf.Sin(ang);
                    Vector3 loc = new Vector3(ca * a.rx, sa * a.ry, 0f);
                    Vector3 n = new Vector3(ca / Mathf.Max(0.02f, a.rx), sa / Mathf.Max(0.02f, a.ry), 0f).normalized;
                    som.Add(a.pos + loc);
                    nor.Add(n);
                    col.Add(teinte);
                    // uv0.x = hauteur dos/ventre [0 ventre .. 1 dos]
                    uv0.Add(new Vector2(sa * 0.5f + 0.5f, v));
                    uv2.Add(new Vector2(a.uLong, zone));
                    uv3.Add(Vector2.zero);
                    bws.Add(bw);
                }
            }
            int stride = segsRad + 1;
            for (int r = 0; r < anneaux.Count - 1; r++)
            {
                int r0 = debut + r * stride;
                int r1 = r0 + stride;
                for (int i = 0; i < segsRad; i++)
                {
                    int i00 = r0 + i, i10 = i00 + 1, i01 = r1 + i, i11 = i01 + 1;
                    idx.Add(i00); idx.Add(i11); idx.Add(i10);
                    idx.Add(i00); idx.Add(i01); idx.Add(i11);
                }
            }
        }

        private void AjouterSegmentOs(
            Vector3 a, Vector3 bPt, float rA, float rB, int osA, int osB, float wA,
            int segs, Color teinte, float zone, float uLong)
        {
            Vector3 axe = bPt - a;
            float len = axe.magnitude;
            if (len < 1e-4f) return;
            Vector3 f = axe / len;
            Vector3 refUp = Mathf.Abs(f.y) < 0.90f ? Vector3.up : Vector3.forward;
            Vector3 rt = Vector3.Cross(refUp, f).normalized;
            Vector3 up = Vector3.Cross(f, rt).normalized;
            BoneWeight bw0 = FaireBw(osA, osB, wA);
            BoneWeight bw1 = FaireBw(osB, osA, wA);

            int debut = som.Count;
            for (int i = 0; i <= segs; i++)
            {
                float u = (float)i / segs;
                float ang = u * Mathf.PI * 2f;
                Vector3 dir = rt * Mathf.Cos(ang) + up * Mathf.Sin(ang);
                float hDos = dir.y * 0.5f + 0.5f;
                som.Add(a + dir * rA); nor.Add(dir); col.Add(teinte); uv0.Add(new Vector2(hDos, 0f)); uv2.Add(new Vector2(uLong, zone)); uv3.Add(Vector2.zero); bws.Add(bw0);
                som.Add(bPt + dir * rB); nor.Add(dir); col.Add(teinte); uv0.Add(new Vector2(hDos, 1f)); uv2.Add(new Vector2(uLong, zone)); uv3.Add(Vector2.zero); bws.Add(bw1);
            }
            for (int i = 0; i < segs; i++)
            {
                int a0 = debut + i * 2, b0 = a0 + 1, a1 = a0 + 2, b1 = a0 + 3;
                idx.Add(a0); idx.Add(b0); idx.Add(b1);
                idx.Add(a0); idx.Add(b1); idx.Add(a1);
            }
        }

        private void AjouterEllipsoideOs(
            Vector3 centre, float rx, float ry, float rz, int osA, int osB, float wA,
            int segs, Color teinte, float zone, float uLong)
        {
            BoneWeight bw = FaireBw(osA, osB, wA);
            int rings = Mathf.Max(3, segs / 2);
            int debut = som.Count;
            for (int r = 0; r <= rings; r++)
            {
                float phi = Mathf.PI * r / rings;
                float sinP = Mathf.Sin(phi), cosP = Mathf.Cos(phi);
                for (int i = 0; i <= segs; i++)
                {
                    float theta = Mathf.PI * 2f * i / segs;
                    Vector3 n = new Vector3(sinP * Mathf.Cos(theta), cosP, sinP * Mathf.Sin(theta));
                    som.Add(centre + new Vector3(n.x * rx, n.y * ry, n.z * rz));
                    nor.Add(n);
                    col.Add(teinte);
                    uv0.Add(new Vector2(n.y * 0.5f + 0.5f, (float)r / rings));
                    uv2.Add(new Vector2(uLong, zone));
                    uv3.Add(Vector2.zero);
                    bws.Add(bw);
                }
            }
            int stride = segs + 1;
            for (int r = 0; r < rings; r++)
            {
                int r0 = debut + r * stride, r1 = r0 + stride;
                for (int i = 0; i < segs; i++)
                {
                    int i00 = r0 + i, i10 = i00 + 1, i01 = r1 + i, i11 = i01 + 1;
                    idx.Add(i00); idx.Add(i10); idx.Add(i11);
                    idx.Add(i00); idx.Add(i11); idx.Add(i01);
                }
            }
        }

        private void AjouterSphereOeil(Vector3 centre, float rayon, int osTete)
        {
            BoneWeight bw = FaireBw(osTete, osTete, 1f);
            const int segs = 8;
            const int rings = 5;
            int debut = som.Count;
            for (int r = 0; r <= rings; r++)
            {
                float phi = Mathf.PI * r / rings;
                float sinP = Mathf.Sin(phi), cosP = Mathf.Cos(phi);
                for (int i = 0; i <= segs; i++)
                {
                    float theta = Mathf.PI * 2f * i / segs;
                    Vector3 n = new Vector3(sinP * Mathf.Cos(theta), cosP, sinP * Mathf.Sin(theta));
                    som.Add(centre + n * rayon);
                    nor.Add(n);
                    col.Add(Color.white);
                    // UV centré sur la face frontale/latérale pour la pupille.
                    uv0.Add(new Vector2(n.x * 0.5f + 0.5f, n.y * 0.5f + 0.5f));
                    uv2.Add(new Vector2(0.85f, 1.0f));
                    uv3.Add(Vector2.zero);
                    bws.Add(bw);
                }
            }
            int stride = segs + 1;
            for (int r = 0; r < rings; r++)
            {
                int r0 = debut + r * stride, r1 = r0 + stride;
                for (int i = 0; i < segs; i++)
                {
                    int i00 = r0 + i, i10 = i00 + 1, i01 = r1 + i, i11 = i01 + 1;
                    idx.Add(i00); idx.Add(i10); idx.Add(i11);
                    idx.Add(i00); idx.Add(i11); idx.Add(i01);
                }
            }
        }

        private void AjouterAileronOs(Vector3 basePt, Vector3 dir, Vector3 sensUp, float longueur, float largeur, int osIdx, Color teinte, float zone, float uLong)
        {
            Vector3 pTip = basePt + dir * longueur;
            Vector3 pBord = basePt + sensUp * (largeur * 0.5f) - dir * (largeur * 0.25f);
            AjouterTriangleDoubleOs(basePt, pTip, pBord, osIdx, osIdx, 1f, teinte, zone, uLong);
        }

        private void AjouterTriangleDoubleOs(Vector3 a, Vector3 b, Vector3 c, int osA, int osB, float wA, Color teinte, float zone, float uLong)
        {
            Vector3 n = Vector3.Cross(b - a, c - a).normalized;
            if (n.sqrMagnitude < 0.01f) n = Vector3.up;
            BoneWeight bw = FaireBw(osA, osB, wA);
            int k = som.Count;
            som.Add(a); som.Add(b); som.Add(c);
            nor.Add(n); nor.Add(n); nor.Add(n);
            col.Add(teinte); col.Add(teinte); col.Add(teinte);
            uv0.Add(new Vector2(0.5f, 0f)); uv0.Add(new Vector2(0.75f, 1f)); uv0.Add(new Vector2(0.25f, 0.5f));
            uv2.Add(new Vector2(uLong, zone)); uv2.Add(new Vector2(uLong, zone)); uv2.Add(new Vector2(uLong, zone));
            uv3.Add(Vector2.zero); uv3.Add(Vector2.zero); uv3.Add(Vector2.zero);
            bws.Add(bw); bws.Add(bw); bws.Add(bw);
            idx.Add(k); idx.Add(k + 1); idx.Add(k + 2);

            int k2 = som.Count;
            som.Add(a); som.Add(c); som.Add(b);
            nor.Add(-n); nor.Add(-n); nor.Add(-n);
            col.Add(teinte * 0.90f); col.Add(teinte * 0.90f); col.Add(teinte * 0.90f);
            uv0.Add(new Vector2(0.5f, 0f)); uv0.Add(new Vector2(0.25f, 0.5f)); uv0.Add(new Vector2(0.75f, 1f));
            uv2.Add(new Vector2(uLong, zone)); uv2.Add(new Vector2(uLong, zone)); uv2.Add(new Vector2(uLong, zone));
            uv3.Add(Vector2.zero); uv3.Add(Vector2.zero); uv3.Add(Vector2.zero);
            bws.Add(bw); bws.Add(bw); bws.Add(bw);
            idx.Add(k2); idx.Add(k2 + 1); idx.Add(k2 + 2);
        }

        private static BoneWeight FaireBw(int osA, int osB, float wA)
        {
            float wa = Mathf.Clamp01(wA);
            float wb = 1f - wa;
            return new BoneWeight
            {
                boneIndex0 = osA,
                weight0 = wa,
                boneIndex1 = osB,
                weight1 = wb,
                boneIndex2 = 0,
                weight2 = 0f,
                boneIndex3 = 0,
                weight3 = 0f,
            };
        }
    }
}
