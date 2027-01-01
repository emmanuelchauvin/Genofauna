// Dérivation morphologique continue et naturaliste à partir des gènes FFI
// `GfCreature` (Étape 19bis-c, zéro modification du cœur Rust).
//
// Transforme les lignées terrestres à 4 paires de pattes sans segmentation en
// xénofaune crédible (`ExotiquePrehensile` : 4 pattes porteuses sous le corps +
// 1 paire de bras préhensiles articulés) plutôt qu'en colonies d'araignées.

using System;
using Genofauna.Continent;
using UnityEngine;

namespace Genofauna.Planete3D.Faune
{
    public enum ArchetypeLocomotion
    {
        Rampant = 0,
        Bipede = 1,
        Quadrupede = 2,
        ExotiquePrehensile = 3,
        Hexapode = 4,
        Nageur = 5,
        Volant = 6,
    }

    public enum TypePeau3D
    {
        Peau = 0,
        Pelage = 1,
        Ecailles = 2,
        Chitine = 3,
        Plumes = 4,
    }

    public struct SignatureMorphologique3D : IEquatable<SignatureMorphologique3D>
    {
        public readonly ulong Cle;

        public SignatureMorphologique3D(
            ArchetypeLocomotion archetype,
            byte typeBouche,
            byte pairesYeux,
            byte qElanc,
            byte qCou,
            byte qQueue,
            byte qCarapace,
            byte qMachoire,
            byte qVol,
            byte qAngleOeil,
            byte qJuvenile,
            byte qCrete,
            byte qVenin)
        {
            ulong k = 0UL;
            k |= ((ulong)archetype & 0x7UL) << 0;
            k |= ((ulong)typeBouche & 0x3UL) << 3;
            k |= ((ulong)pairesYeux & 0x3UL) << 5;
            k |= ((ulong)qElanc & 0x7UL) << 7;
            k |= ((ulong)qCou & 0x7UL) << 10;
            k |= ((ulong)qQueue & 0x7UL) << 13;
            k |= ((ulong)qCarapace & 0x3UL) << 16;
            k |= ((ulong)qMachoire & 0x3UL) << 18;
            k |= ((ulong)qVol & 0x3UL) << 20;
            k |= ((ulong)qAngleOeil & 0x3UL) << 22;
            k |= ((ulong)qJuvenile & 0x1UL) << 24;
            k |= ((ulong)qCrete & 0x1UL) << 25;
            k |= ((ulong)qVenin & 0x1UL) << 26;
            Cle = k;
        }

        public bool Equals(SignatureMorphologique3D other) => Cle == other.Cle;
        public override bool Equals(object obj) => obj is SignatureMorphologique3D o && Cle == o.Cle;
        public override int GetHashCode() => Cle.GetHashCode();
    }

    public struct ProfilMorphologique3D
    {
        public ArchetypeLocomotion Archetype;
        public TypePeau3D TypePeau;
        public SignatureMorphologique3D Signature;

        public float Elancement;
        public float LongueurCou;
        public float LongueurQueue;
        public float Carapace;
        public float Machoire;
        public float Aquatique;
        public float Vol;
        public float Venin;
        public float Segmentation;
        public float VisionNocturne;
        public float AngleOeilPrincipal;
        public byte TypeBouche;
        public byte Motif;
        public byte NbPairesYeux;
        public bool EstJuvenile;
        public float RatioCroissance;
        public bool ACreteExotique;
        public bool EstCarnivore;
        public bool EstOmnivore;
        public bool EstRecurrent;

        // Proportions normalisées (rayon unitaire = 1.0f ; mis à l'échelle par `c.Rayon`).
        public float LongCorps;
        public float LargCorps;
        public float HautCorps;
        public float RayonTete;
        public float LongCou;
        public float LongQueue;
        public float LongCuisse;
        public float LongTibia;
        public float GardeAuSol;
        public float EnvergureAile;
        public float EchelleOeil;
    }

    public static class MorphologieCreature3D
    {
        public static ArchetypeLocomotion DeterminerArchetype(in GfCreature c)
        {
            float aq = Mathf.Clamp01(c.Aquatique);
            float vol = Mathf.Clamp01(c.Vol);
            if (aq > 0.68f) return ArchetypeLocomotion.Nageur;
            if (vol >= 0.30f) return ArchetypeLocomotion.Volant;

            switch (c.PairesPattes)
            {
                case 0:
                    return ArchetypeLocomotion.Rampant;
                case 1:
                    return ArchetypeLocomotion.Bipede;
                case 2:
                    return ArchetypeLocomotion.Quadrupede;
                default:
                    // Évite l'effet « colonie d'araignées » : seules les lignées réellement
                    // segmentées ou carapacées adoptent une posture hexapode d'arthropode.
                    if (c.Segmentation >= 0.45f || c.Carapace >= 0.45f)
                        return ArchetypeLocomotion.Hexapode;
                    return ArchetypeLocomotion.ExotiquePrehensile;
            }
        }

        public static TypePeau3D DeterminerTypePeau(in GfCreature c, ArchetypeLocomotion arch)
        {
            if (c.Carapace >= 0.38f || arch == ArchetypeLocomotion.Hexapode) return TypePeau3D.Chitine;
            if (arch == ArchetypeLocomotion.Volant || c.Vol >= 0.25f) return TypePeau3D.Plumes;
            if (arch == ArchetypeLocomotion.Nageur || arch == ArchetypeLocomotion.Rampant || c.Aquatique >= 0.42f) return TypePeau3D.Ecailles;
            if (c.Elancement >= 0.62f || c.Classe == 2) return TypePeau3D.Pelage;
            return TypePeau3D.Peau;
        }

        public static ProfilMorphologique3D Construire(in GfCreature c)
        {
            ArchetypeLocomotion arch = DeterminerArchetype(in c);
            TypePeau3D peau = DeterminerTypePeau(in c, arch);

            float elanc = Mathf.Clamp01(c.Elancement);
            float lCou = Mathf.Clamp01(c.LongueurCou);
            float lQueue = Mathf.Clamp01(c.LongueurQueue);
            float carapace = Mathf.Clamp01(c.Carapace);
            float machoire = Mathf.Clamp01(c.Machoire);
            float aq = Mathf.Clamp01(c.Aquatique);
            float vol = Mathf.Clamp01(c.Vol);
            float venin = Mathf.Clamp01(c.Venin);
            float segm = Mathf.Clamp01(c.Segmentation);
            float noct = Mathf.Clamp01(c.VisionNocturne);
            float angOeil = Mathf.Clamp(c.AngleOeilPrincipal, 0.08f, 1.45f);
            byte typeBouche = (byte)Mathf.Clamp(c.TypeBouche, 0, 3);
            byte nbPairesYeux = (byte)Mathf.Clamp((c.NbYeux + 1) / 2, 1, 3);
            bool juvenile = c.EnCroissance != 0 && c.RayonAdulte > 0.05f && c.Rayon < c.RayonAdulte * 0.96f;
            float ratioCrois = (c.RayonAdulte > 0.05f) ? Mathf.Clamp(c.Rayon / c.RayonAdulte, 0.45f, 1.0f) : 1.0f;
            bool estCarn = c.Classe == 2;
            bool estOmni = c.Classe == 1;
            bool creteExotique = (arch == ArchetypeLocomotion.ExotiquePrehensile && c.PairesPattes >= 4) || c.EstRecurrent != 0;

            // Proportions anatomiques continues (normalisées pour rayon = 1.0).
            float multLong = Mathf.Lerp(0.95f, 1.38f, elanc) * (arch == ArchetypeLocomotion.Nageur ? 1.28f : 1f);
            float multLarg = Mathf.Lerp(0.92f, 0.56f, elanc) * (arch == ArchetypeLocomotion.Nageur ? 0.80f : 1f);
            float multHaut = Mathf.Lerp(0.92f, 0.60f, elanc);

            float longCorps = (estCarn ? 1.25f : 1.15f) * multLong;
            float largCorps = (estCarn ? 0.66f : 0.72f) * multLarg;
            float hautCorps = (estCarn ? 0.56f : 0.64f) * multHaut;

            // Proportions néoténiques (juvénile : grosse tête, grands yeux, cou/queue plus courts).
            float multTete = juvenile ? 1.28f : 1.0f;
            float multCou = juvenile ? 0.72f : 1.0f;
            float multQueue = juvenile ? 0.74f : 1.0f;

            float rayonTete = (estCarn ? 0.44f : 0.39f) * Mathf.Lerp(1.08f, 0.88f, elanc) * multTete;
            float longCou = arch == ArchetypeLocomotion.Nageur
                ? 0.22f
                : (0.28f + 0.88f * lCou) * multCou;
            float longQueue = (arch == ArchetypeLocomotion.Nageur
                ? Mathf.Max(1.05f, 1.45f * lQueue)
                : (0.45f + 1.45f * lQueue)) * multQueue;

            float longCuisse, longTibia, gardeAuSol;
            switch (arch)
            {
                case ArchetypeLocomotion.Rampant:
                    longCuisse = 0f; longTibia = 0f; gardeAuSol = hautCorps * 0.46f;
                    break;
                case ArchetypeLocomotion.Nageur:
                    longCuisse = 0f; longTibia = 0f; gardeAuSol = 0.62f;
                    break;
                case ArchetypeLocomotion.Bipede:
                    longCuisse = Mathf.Lerp(0.62f, 0.82f, elanc);
                    longTibia = Mathf.Lerp(0.66f, 0.90f, elanc);
                    gardeAuSol = (longCuisse + longTibia) * 0.74f;
                    break;
                case ArchetypeLocomotion.Volant:
                    longCuisse = 0.38f;
                    longTibia = 0.40f;
                    gardeAuSol = 0.56f;
                    break;
                case ArchetypeLocomotion.Hexapode:
                    longCuisse = Mathf.Lerp(0.56f, 0.74f, elanc);
                    longTibia = Mathf.Lerp(0.58f, 0.78f, elanc);
                    gardeAuSol = 0.58f + 0.16f * elanc;
                    break;
                default: // Quadrupede & ExotiquePrehensile (posture vertébrée sous le corps)
                    longCuisse = Mathf.Lerp(0.52f, 0.76f, elanc);
                    longTibia = Mathf.Lerp(0.56f, 0.82f, elanc);
                    gardeAuSol = (longCuisse + longTibia) * 0.72f;
                    break;
            }

            float envergure = arch == ArchetypeLocomotion.Volant ? (1.55f + 1.55f * vol) : 0f;
            float echelleOeil = (0.14f + 0.08f * noct + (juvenile ? 0.04f : 0f));

            var sig = new SignatureMorphologique3D(
                arch,
                typeBouche,
                nbPairesYeux,
                Quantifier(elanc, 7),
                Quantifier(lCou, 7),
                Quantifier(lQueue, 7),
                Quantifier(carapace, 3),
                Quantifier(machoire, 3),
                Quantifier(vol, 3),
                Quantifier(angOeil / 1.45f, 3),
                (byte)(juvenile ? 1 : 0),
                (byte)(creteExotique ? 1 : 0),
                (byte)(venin > 0.25f ? 1 : 0));

            return new ProfilMorphologique3D
            {
                Archetype = arch,
                TypePeau = peau,
                Signature = sig,
                Elancement = elanc,
                LongueurCou = lCou,
                LongueurQueue = lQueue,
                Carapace = carapace,
                Machoire = machoire,
                Aquatique = aq,
                Vol = vol,
                Venin = venin,
                Segmentation = segm,
                VisionNocturne = noct,
                AngleOeilPrincipal = angOeil,
                TypeBouche = typeBouche,
                Motif = (byte)Mathf.Clamp(c.Motif, 0, 3),
                NbPairesYeux = nbPairesYeux,
                EstJuvenile = juvenile,
                RatioCroissance = ratioCrois,
                ACreteExotique = creteExotique,
                EstCarnivore = estCarn,
                EstOmnivore = estOmni,
                EstRecurrent = c.EstRecurrent != 0,
                LongCorps = longCorps,
                LargCorps = largCorps,
                HautCorps = hautCorps,
                RayonTete = rayonTete,
                LongCou = longCou,
                LongQueue = longQueue,
                LongCuisse = longCuisse,
                LongTibia = longTibia,
                GardeAuSol = gardeAuSol,
                EnvergureAile = envergure,
                EchelleOeil = echelleOeil,
            };
        }

        private static byte Quantifier(float v, int max)
        {
            return (byte)Mathf.Clamp(Mathf.RoundToInt(Mathf.Clamp01(v) * max), 0, max);
        }
    }
}
