// Tests EditMode pour les Étapes 19bis-b+ (flore botanique CC0 alpha-cutout)
// et 19bis-c (xénofaune naturaliste, squelettes 22 os, IK 2-os, cache zéro-GC
// et LOD hybride 3 niveaux).

using System;
using Genofauna.Continent;
using Genofauna.Planete3D;
using Genofauna.Planete3D.Faune;
using NUnit.Framework;
using UnityEngine;

namespace Genofauna.Tests
{
    public class TestsFauneEtFlorePbr19BisC
    {
        [Test]
        public void TexturesBotaniquesCc0EtShaderFlorePbrSontValides()
        {
            string[] textures =
            {
                "Flore/EcorceDiff", "Flore/EcorceNorm",
                "Flore/FeuillesAtlas", "Flore/FeuillesNorm",
                "Flore/ConifereAtlas", "Flore/ConifereNorm",
                "Flore/FougereAtlas", "Flore/FougereNorm",
                "Flore/HerbeSavaneAtlas", "Flore/HerbeVerteAtlas", "Flore/HerbeNorm",
            };
            foreach (string chemin in textures)
            {
                Texture2D tex = Resources.Load<Texture2D>(chemin);
                Assert.IsNotNull(tex, $"Texture botanique CC0 manquante : Resources/{chemin}");
                Assert.GreaterOrEqual(tex.width, 256);
            }

            Shader sh = Shader.Find("Genofauna/FlorePBR");
            Assert.IsNotNull(sh, "Shader Genofauna/FlorePBR introuvable");
            Assert.IsTrue(sh.isSupported, "Shader Genofauna/FlorePBR non supporté");
            Assert.GreaterOrEqual(sh.passCount, 4, "4 passes attendues sur Genofauna/FlorePBR");

            var mat = new Material(sh) { enableInstancing = true };
            try
            {
                Assert.IsTrue(mat.enableInstancing);
                Assert.IsTrue(mat.HasProperty("_Cutoff"));
                Assert.IsTrue(mat.HasProperty("_CouleurInstance"));
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(mat);
            }

            using var biblio = new BibliothequeMaillagesFlore3D();
            biblio.ObtenirDecorParties(TypeDecorInstancie.CheneA, false, out Mesh tronc, out Mesh feuilL0, out CategorieMateriauFlore cat);
            biblio.ObtenirDecorParties(TypeDecorInstancie.CheneA, true, out _, out Mesh feuilL1, out _);
            Assert.AreEqual(CategorieMateriauFlore.Feuilles, cat);
            Assert.IsNotNull(tronc);
            Assert.IsNotNull(feuilL0);
            Assert.IsNotNull(feuilL1);
            Assert.Greater(feuilL0.vertexCount, feuilL1.vertexCount, "LOD0 doit être plus détaillé que LOD1");

            // Vérifie les 19 essences d'arbres (tronc écorce PBR + cartes LOD0/LOD1 valides sans NaN).
            int nbArbres = 0;
            foreach (TypeDecorInstancie type in Enum.GetValues(typeof(TypeDecorInstancie)))
            {
                if (!BibliothequeMaillagesFlore3D.EstArbre(type)) continue;
                nbArbres++;
                biblio.ObtenirDecorParties(type, false, out Mesh t, out Mesh f0, out _);
                biblio.ObtenirDecorParties(type, true, out _, out Mesh f1, out _);
                Assert.IsNotNull(t, $"Tronc manquant sur {type}");
                Assert.IsNotNull(f0, $"Feuillage LOD0 manquant sur {type}");
                Assert.IsNotNull(f1, $"Feuillage LOD1 manquant sur {type}");
                Assert.Greater(f0.vertexCount, f1.vertexCount, $"LOD0 doit dépasser LOD1 sur {type}");
                foreach (Vector3 v in f0.vertices)
                    Assert.IsFalse(float.IsNaN(v.x) || float.IsNaN(v.y) || float.IsNaN(v.z), $"NaN sur {type}");
            }
            Assert.AreEqual(19, nbArbres, "19 essences d'arbres attendues");
        }

        [Test]
        public void ShaderFaunePbrEstSupporteEtInstanciable()
        {
            Shader sh = Shader.Find("Genofauna/FaunePBR");
            Assert.IsNotNull(sh, "Shader Genofauna/FaunePBR introuvable");
            Assert.IsTrue(sh.isSupported, "Shader Genofauna/FaunePBR non supporté");
            Assert.GreaterOrEqual(sh.passCount, 4, "4 passes attendues sur Genofauna/FaunePBR");

            var mat = new Material(sh) { enableInstancing = true };
            try
            {
                Assert.IsTrue(mat.enableInstancing);
                Assert.IsTrue(mat.HasProperty("_CouleurCorps"));
                Assert.IsTrue(mat.HasProperty("_CouleurDos"));
                Assert.IsTrue(mat.HasProperty("_CouleurVentre"));
                Assert.IsTrue(mat.HasProperty("_ParamsPeau"));
                Assert.IsTrue(mat.HasProperty("_ParamsAnim"));
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(mat);
            }
        }

        [Test]
        public void MorphologieConvertitChampions8PattesEnExotiquePrehensileSansAraignee()
        {
            // Profil du champion-palier4-19q (PairesPattes=4, faible Segmentation).
            var champ = new GfCreature
            {
                PairesPattes = 4,
                Segmentation = 0.25f,
                Carapace = 0.10f,
                Elancement = 0.90f,
                TypeBouche = 1,
                NbYeux = 4,
                Rayon = 1.1f,
                RayonAdulte = 1.1f,
            };
            Assert.AreEqual(ArchetypeLocomotion.ExotiquePrehensile, MorphologieCreature3D.DeterminerArchetype(in champ));

            // Si vraiment segmenté/carapacé -> Hexapode (3 paires max).
            var arthro = champ;
            arthro.Segmentation = 0.72f;
            Assert.AreEqual(ArchetypeLocomotion.Hexapode, MorphologieCreature3D.DeterminerArchetype(in arthro));

            // Autres archétypes clés.
            var nageur = new GfCreature { Aquatique = 0.90f, PairesPattes = 2 };
            Assert.AreEqual(ArchetypeLocomotion.Nageur, MorphologieCreature3D.DeterminerArchetype(in nageur));

            var volant = new GfCreature { Vol = 0.75f, PairesPattes = 2 };
            Assert.AreEqual(ArchetypeLocomotion.Volant, MorphologieCreature3D.DeterminerArchetype(in volant));

            var bipede = new GfCreature { PairesPattes = 1 };
            Assert.AreEqual(ArchetypeLocomotion.Bipede, MorphologieCreature3D.DeterminerArchetype(in bipede));

            var quad = new GfCreature { PairesPattes = 2 };
            Assert.AreEqual(ArchetypeLocomotion.Quadrupede, MorphologieCreature3D.DeterminerArchetype(in quad));

            var rampant = new GfCreature { PairesPattes = 0 };
            Assert.AreEqual(ArchetypeLocomotion.Rampant, MorphologieCreature3D.DeterminerArchetype(in rampant));

            // Proportions néoténiques juvéniles (tête plus grande que l'adulte).
            var adulte = quad; adulte.Rayon = 1.2f; adulte.RayonAdulte = 1.2f; adulte.EnCroissance = 0;
            var juv = quad; juv.Rayon = 0.65f; juv.RayonAdulte = 1.2f; juv.EnCroissance = 1;
            var pAd = MorphologieCreature3D.Construire(in adulte);
            var pJu = MorphologieCreature3D.Construire(in juv);
            Assert.IsTrue(pJu.EstJuvenile);
            Assert.Greater(pJu.RayonTete, pAd.RayonTete);
        }

        [Test]
        public void GenerateurMaillageOrganiqueProduitTousArchetypesSansNaNPoidsNormalisesEtCache()
        {
            GfCreature[] exemples =
            {
                new GfCreature { PairesPattes = 0, LongueurQueue = 0.8f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 1, LongueurCou = 0.6f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 2, Machoire = 0.7f, Classe = 2, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 4, Segmentation = 0.1f, Elancement = 0.9f, Venin = 0.5f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 3, Segmentation = 0.8f, Carapace = 0.7f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { Aquatique = 0.9f, LongueurQueue = 0.9f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { Vol = 0.8f, TypeBouche = 1, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 2, EnCroissance = 1, Rayon = 0.6f, RayonAdulte = 1.2f },
            };

            using var cache = new CacheMaillagesFaune3D();
            foreach (GfCreature c in exemples)
            {
                ProfilMorphologique3D profil = MorphologieCreature3D.Construire(in c);
                JeuMaillagesCreature jeu = cache.Obtenir(in profil);
                Assert.IsNotNull(jeu.MeshLod0Skinned);
                Assert.IsNotNull(jeu.MeshLod1Instancie);
                Assert.IsNotNull(jeu.MeshLod2Instancie);
                Assert.AreEqual(IndicesOsFaune.NombreOs, jeu.BindPoses.Length);

                // Réutilisation exacte du cache pour une même signature.
                JeuMaillagesCreature jeu2 = cache.Obtenir(in profil);
                Assert.AreSame(jeu, jeu2);

                Mesh[] lods = { jeu.MeshLod0Skinned, jeu.MeshLod1Instancie, jeu.MeshLod2Instancie };
                foreach (Mesh m in lods)
                {
                    Assert.Greater(m.vertexCount, 0);
                    Assert.Greater(m.triangles.Length, 0);
                    foreach (Vector3 v in m.vertices)
                    {
                        Assert.IsFalse(float.IsNaN(v.x) || float.IsNaN(v.y) || float.IsNaN(v.z), $"NaN sur {m.name}");
                    }
                }

                BoneWeight[] bws = jeu.MeshLod0Skinned.boneWeights;
                Assert.AreEqual(jeu.MeshLod0Skinned.vertexCount, bws.Length);
                foreach (BoneWeight bw in bws)
                {
                    float somme = bw.weight0 + bw.weight1 + bw.weight2 + bw.weight3;
                    Assert.AreEqual(1.0f, somme, 1e-3f, $"BoneWeight non normalisé sur {profil.Archetype}");
                }
            }
            Assert.GreaterOrEqual(cache.NombreEntrees, 7);
        }

        [Test]
        public void IkDeuxOsResoutSansNaNEtRespecteLongueurs()
        {
            Vector3 hanche = new Vector3(0f, 1.0f, 0f);
            Vector3[] cibles =
            {
                new Vector3(0f, 0f, 0.2f),     // normale
                new Vector3(0f, 0.99f, 0.01f), // très proche
                new Vector3(0f, -5f, 3f),      // hors portée
                hanche,                        // confondue
            };

            foreach (Vector3 cible in cibles)
            {
                Vector3 genou = SqueletteCreature3D.ResoudreIk2Os(hanche, cible, 0.65f, 0.65f, Vector3.forward);
                Assert.IsFalse(float.IsNaN(genou.x) || float.IsNaN(genou.y) || float.IsNaN(genou.z));
                Assert.AreEqual(0.65f, Vector3.Distance(hanche, genou), 0.02f);
            }
        }

        [Test]
        public void AnimateurFauneRespecteBudgetLod0EtInstancieLod1Lod2()
        {
            var go = new GameObject("TestAnimateurFaune");
            try
            {
                var anim = go.AddComponent<AnimateurFaune3D>();
                anim.AppliquerQualite(QualiteGraphique3D.Bas); // MaxRigsLod0 = 8
                anim.DebutFrame(false, 255f);

                for (int i = 0; i < 60; i++)
                {
                    var c = new GfCreature
                    {
                        Id = (ulong)(i + 1),
                        PairesPattes = (byte)(i % 5),
                        Vol = (i % 7 == 0) ? 0.7f : 0f,
                        Aquatique = (i % 11 == 0) ? 0.9f : 0f,
                        Rayon = 1.0f,
                        RayonAdulte = 1.0f,
                        Vitesse = 3.0f,
                    };
                    float dist = i < 15 ? 20f : (i < 40 ? 90f : 220f);
                    Vector3 pos = new Vector3(0f, 0f, dist);
                    anim.SoumettreCreature(0, in c, pos, pos, Vector3.right, Vector3.forward, Vector3.up,
                        Vector3.zero, 138f * 138f, 0.016f, 1.0f,
                        Color.green, Color.black, Color.white, 0f, c.Aquatique > 0.68f, i == 0);
                }
                anim.FinFrame(1.0f);

                Assert.LessOrEqual(anim.NbRigsLod0Actifs, anim.MaxRigsLod0);
                Assert.Greater(anim.NbInstancesLod1 + anim.NbInstancesLod2, 0);

                // Test Vitrine Studio 3D.
                var hero = new GfCreature { Id = 999, PairesPattes = 4, Elancement = 0.9f, Rayon = 1.1f, RayonAdulte = 1.1f };
                anim.DessinerVitrineSolo(in hero, 0.5f, 1.2f, Color.cyan, Color.blue, Color.white, false, false);
                Assert.AreEqual(1, anim.NbRigsLod0Actifs);
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(go);
            }
        }

        [Test]
        public void CyclePasEtCinematiqueMarcheNeGlissentPas()
        {
            // 1. Phase d'appui au sol [0 .. DutyStance[ : balayage arrière strict (+1 -> -1) et lift == 0.
            float prevSwing = 2f;
            for (int i = 0; i <= 10; i++)
            {
                float u = i / 10f * (SqueletteCreature3D.DutyStance - 0.001f);
                SqueletteCreature3D.CalculerCyclePas(u * Mathf.PI * 2f, out float swing, out float lift);
                Assert.AreEqual(0f, lift, 1e-4f, "Le pied doit rester posé au sol pendant l'appui");
                Assert.Less(swing, prevSwing, "Le pied doit reculer de manière monotone pendant l'appui (anti-glissement)");
                prevSwing = swing;
            }

            // 2. Phase aérienne [DutyStance .. 1[ : retour avant strict (-1 -> +1) et lift > 0.
            prevSwing = -2f;
            for (int i = 1; i <= 9; i++)
            {
                float u = SqueletteCreature3D.DutyStance + (1f - SqueletteCreature3D.DutyStance) * (i / 10f);
                SqueletteCreature3D.CalculerCyclePas(u * Mathf.PI * 2f, out float swing, out float lift);
                Assert.Greater(lift, 0f, "Le pied doit se lever pendant la phase aérienne");
                Assert.Greater(swing, prevSwing, "Le pied doit avancer de manière monotone en l'air");
                prevSwing = swing;
            }

            // 3. Longueurs de repos exactes et encodage GPU uv3 (TEXCOORD2) sur LOD1.
            GfCreature[] avecPattes =
            {
                new GfCreature { PairesPattes = 1, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 2, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 4, Segmentation = 0.1f, Elancement = 0.9f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 3, Segmentation = 0.8f, Carapace = 0.7f, Rayon = 1f, RayonAdulte = 1f },
            };
            GfCreature[] sansPattes =
            {
                new GfCreature { Aquatique = 0.9f, LongueurQueue = 0.9f, Rayon = 1f, RayonAdulte = 1f },
                new GfCreature { PairesPattes = 0, LongueurQueue = 0.8f, Rayon = 1f, RayonAdulte = 1f },
            };

            using var cache = new CacheMaillagesFaune3D();
            foreach (GfCreature c in avecPattes)
            {
                ProfilMorphologique3D p = MorphologieCreature3D.Construire(in c);
                JeuMaillagesCreature jeu = cache.Obtenir(in p);
                Assert.AreEqual(IndicesOsFaune.NombreOs, jeu.PosPiedsBind.Length);
                Assert.AreEqual(IndicesOsFaune.NombreOs, jeu.LongCuisseBind.Length);
                Assert.AreEqual(IndicesOsFaune.NombreOs, jeu.LongTibiaBind.Length);

                // Vérifie l'appariement exact hanche-genou / genou-pied sur ArG.
                float dCuisse = Vector3.Distance(jeu.PosOsBind[IndicesOsFaune.ArHancheG], jeu.PosOsBind[IndicesOsFaune.ArGenouG]);
                float dTibia = Vector3.Distance(jeu.PosOsBind[IndicesOsFaune.ArGenouG], jeu.PosPiedsBind[IndicesOsFaune.ArGenouG]);
                Assert.AreEqual(jeu.LongCuisseBind[IndicesOsFaune.ArHancheG], dCuisse, 1e-3f);
                Assert.AreEqual(jeu.LongTibiaBind[IndicesOsFaune.ArGenouG], dTibia, 1e-3f);

                // Vérifie que LOD1 porte bien des poids de patte non nuls dans uv3 (TEXCOORD2).
                var uv3 = new System.Collections.Generic.List<Vector2>();
                jeu.MeshLod1Instancie.GetUVs(2, uv3);
                Assert.AreEqual(jeu.MeshLod1Instancie.vertexCount, uv3.Count);
                bool aPoidsPatte = false;
                for (int i = 0; i < uv3.Count; i++)
                {
                    if (uv3[i].y > 0.5f) { aPoidsPatte = true; break; }
                }
                Assert.IsTrue(aPoidsPatte, $"LOD1 de {p.Archetype} doit encoder des poids de patte dans uv3");
            }

            foreach (GfCreature c in sansPattes)
            {
                ProfilMorphologique3D p = MorphologieCreature3D.Construire(in c);
                JeuMaillagesCreature jeu = cache.Obtenir(in p);
                var uv3 = new System.Collections.Generic.List<Vector2>();
                jeu.MeshLod1Instancie.GetUVs(2, uv3);
                Assert.AreEqual(jeu.MeshLod1Instancie.vertexCount, uv3.Count);
                for (int i = 0; i < uv3.Count; i++)
                    Assert.AreEqual(0f, uv3[i].y, 1e-5f, $"LOD1 de {p.Archetype} ne doit pas marquer de pattes");
            }

            // 4. L'animateur supporte un déplacement réel au sol sans NaN ni erreur.
            var go = new GameObject("TestAnimateurDeplacement");
            try
            {
                var anim = go.AddComponent<AnimateurFaune3D>();
                var c = new GfCreature { Id = 42, PairesPattes = 2, Rayon = 1f, RayonAdulte = 1f, Vitesse = 3.2f };
                for (int f = 0; f < 5; f++)
                {
                    Vector3 pos = new Vector3(0f, 0f, f * 0.12f);
                    anim.DebutFrame(false, 255f);
                    anim.SoumettreCreature(0, in c, pos, pos, Vector3.right, Vector3.forward, Vector3.up,
                        Vector3.zero, 180f * 180f, 0.033f, f * 0.033f,
                        Color.green, Color.black, Color.white, 0f, false, true);
                    anim.FinFrame(f * 0.033f);
                }
                Assert.AreEqual(1, anim.NbRigsLod0Actifs);
            }
            finally
            {
                UnityEngine.Object.DestroyImmediate(go);
            }
        }
    }
}
