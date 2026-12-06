// Lecture d'un fichier de rejeu (.gfrj), écrit par l'atelier Rust.
// Le format, octet par octet, est décrit dans docs/FORMAT-REJEU.md (version 1).
// Ce lecteur ne dépend pas du plugin natif : la visionneuse lit et affiche,
// elle n'exécute aucune règle du monde.

using System;
using System.Collections.Generic;
using System.IO;
using System.Text;
using UnityEngine;

namespace Genofauna.Visionneuse
{
    /// <summary>Fichier de rejeu illisible (signature, version, contenu).</summary>
    public class ExceptionRejeu : Exception
    {
        public ExceptionRejeu(string message) : base(message) { }
    }

    /// <summary>En-tête : de quoi afficher le monde sans lire le TOML.</summary>
    public sealed class EnteteRejeu
    {
        public string VersionCoeur;
        /// <summary>Configuration complète du monde, en TOML.</summary>
        public string ConfigToml;
        public ulong Graine;
        public float Largeur;
        public float Hauteur;
        /// <summary>Durée simulée d'un pas, en secondes.</summary>
        public float PasDeTemps;
        /// <summary>Une image tous les PasParImage pas.</summary>
        public uint PasParImage;
        // Énergies en millièmes d'unité.
        public long EnergieTotaleMax;
        public long EnergieParGranule;
        public long EnergieMaxCreature;
        public float RayonGranule;
        public float RayonBille;
        public float PorteeOeil;
        public float DemiAngleOeil;
    }

    /// <summary>État d'une créature dans une image. Les entrées et sorties du
    /// cerveau sont rangées dans ImageRejeu.ValeursCerveau (un seul tableau par
    /// image, pour éviter des milliers de petits tableaux).</summary>
    public struct EtatCreature
    {
        public ulong Id;
        public Vector2 Position;
        /// <summary>Radians ; 0 = vers +x.</summary>
        public float Orientation;
        /// <summary>Énergie de réserve, en millièmes.</summary>
        public long Energie;
        public int DebutEntrees;
        public int NombreEntrees;
        public int DebutSorties;
        public int NombreSorties;
    }

    public struct EtatBille
    {
        public ulong Id;
        public Vector2 Position;
    }

    public enum TypeEvenement : byte
    {
        ApparitionGranule = 1,
        RetraitGranule = 2,
        Naissance = 3,
        Repas = 4,
        Mort = 5,
    }

    public enum OrigineGranule : byte
    {
        Depart = 0,
        Repousse = 1,
        Carcasse = 2,
    }

    /// <summary>Un événement. Les champs utilisés dépendent du type :
    /// apparition (Id, Position, Energie, Origine), retrait (Id), naissance
    /// (Description), repas (Id = créature, Granule, Energie), mort (Id, Age,
    /// GranulesMangees).</summary>
    public struct Evenement
    {
        public TypeEvenement Type;
        public ulong Id;
        public ulong Granule;
        public Vector2 Position;
        public long Energie;
        public OrigineGranule Origine;
        public ulong Age;
        public ulong GranulesMangees;
        public DescriptionCreature Description;
    }

    public enum TypeOrgane : byte
    {
        Oeil = 0,
        Deplaceur = 1,
        Bouche = 2,
    }

    /// <summary>Organe placé dans le repère de la créature (avant = +x, gauche = +y).</summary>
    public struct OrganeRejeu
    {
        public TypeOrgane Type;
        public Vector2 Position;
        public float Orientation;
    }

    /// <summary>Câble : neurones numérotés entrées d'abord, puis sorties.</summary>
    public struct CableRejeu
    {
        public int Source;
        public int Cible;
        public float Poids;
    }

    /// <summary>Description complète d'une créature, donnée à sa naissance.</summary>
    public sealed class DescriptionCreature
    {
        public ulong Id;
        public float Rayon;
        public float Masse;
        public long EnergieCorps;
        public OrganeRejeu[] Organes;
        /// <summary>Commandes tirées au hasard : le réseau est alors vide.</summary>
        public bool Hasard;
        public int NombreEntrees;
        public int NombreSorties;
        public CableRejeu[] Cables;
        public float[] Biais;
    }

    public struct ResumeImage
    {
        public uint NombreGranules;
        public long EnergieGranules;
        /// <summary>Réserve + corps des créatures vivantes.</summary>
        public long EnergieCreatures;
        public long Reservoir;
    }

    /// <summary>État du monde après le pas Pas, et événements depuis l'image précédente.</summary>
    public sealed class ImageRejeu
    {
        public ulong Pas;
        /// <summary>Triées par identifiant croissant.</summary>
        public EtatCreature[] Creatures;
        public float[] ValeursCerveau;
        public EtatBille[] Billes;
        public Evenement[] Evenements;
        public ResumeImage Resume;

        /// <summary>Rang de la créature id dans Creatures, ou -1.</summary>
        public int RangCreature(ulong id)
        {
            int bas = 0, haut = Creatures.Length - 1;
            while (bas <= haut)
            {
                int milieu = (bas + haut) / 2;
                ulong m = Creatures[milieu].Id;
                if (m == id) return milieu;
                if (m < id) bas = milieu + 1; else haut = milieu - 1;
            }
            return -1;
        }
    }

    public struct ControleRejeu
    {
        public ulong Image;
        public ulong Pas;
        public ulong Empreinte;
    }

    public struct FinRejeu
    {
        public ulong NombreImages;
        public ulong PasFinal;
        public ulong EmpreinteFinale;
    }

    /// <summary>Contenu brut d'un fichier de rejeu.</summary>
    public sealed class FichierRejeu
    {
        public EnteteRejeu Entete;
        public List<ImageRejeu> Images = new List<ImageRejeu>();
        public List<ControleRejeu> Controles = new List<ControleRejeu>();
        /// <summary>Null si le fichier est incomplet.</summary>
        public FinRejeu? Fin;
        /// <summary>Message si le fichier est incomplet (lisible jusqu'à la dernière image complète).</summary>
        public string Avertissement;
    }

    /// <summary>Décodeur du format de rejeu, version 1.</summary>
    public static class LecteurRejeu
    {
        public const uint VersionFormat = 1;
        private const byte BlocImage = 0x01;
        private const byte BlocControle = 0x02;
        private const byte BlocFin = 0xFF;

        public static FichierRejeu LireFichier(string chemin)
        {
            return Lire(File.ReadAllBytes(chemin));
        }

        /// <summary>Décode un rejeu. Lève ExceptionRejeu si la signature manque,
        /// si la version est inconnue ou si un bloc complet est illisible. Un
        /// fichier tronqué est lu jusqu'à sa dernière image complète, avec un
        /// avertissement.</summary>
        public static FichierRejeu Lire(byte[] octets)
        {
            if (octets.Length < 6 || octets[0] != 'G' || octets[1] != 'F' || octets[2] != 'R' || octets[3] != 'J')
            {
                throw new ExceptionRejeu("ce n'est pas un fichier de rejeu Genofauna (signature GFRJ absente)");
            }
            int version = octets[4] | (octets[5] << 8);
            if (version != VersionFormat)
            {
                throw new ExceptionRejeu(
                    $"version {version} du format de rejeu non prise en charge (version lue : {VersionFormat}) ; " +
                    "mettez à jour la visionneuse ou refaites le rejeu");
            }

            var fichier = new FichierRejeu();
            int position = 6;
            if (!LireTaille(octets, ref position, out int longueurEntete) || octets.Length - position < longueurEntete)
            {
                throw new ExceptionRejeu("en-tête du rejeu incomplet");
            }
            fichier.Entete = Decoder(octets, position, longueurEntete, "en-tête", LireEntete);
            position += longueurEntete;

            while (true)
            {
                if (position == octets.Length)
                {
                    fichier.Avertissement =
                        $"fichier incomplet : bloc de fin absent ; lisible jusqu'à l'image {DerniereImage(fichier)}";
                    break;
                }
                // En-tête de bloc (type + longueur) puis contenu ; s'il dépasse la
                // fin du fichier, celui-ci a été coupé pendant son écriture.
                byte type = octets[position];
                int apresType = position + 1;
                if (!LireTaille(octets, ref apresType, out int longueur) || octets.Length - apresType < longueur)
                {
                    fichier.Avertissement =
                        $"fichier tronqué : dernier bloc incomplet ; lisible jusqu'à l'image {DerniereImage(fichier)}";
                    break;
                }
                position = apresType;
                switch (type)
                {
                    case BlocImage:
                        fichier.Images.Add(Decoder(octets, position, longueur, "image", LireImage));
                        break;
                    case BlocControle:
                        fichier.Controles.Add(Decoder(octets, position, longueur, "de contrôle", LireControle));
                        break;
                    case BlocFin:
                        var fin = Decoder(octets, position, longueur, "de fin", LireFin);
                        if (fin.NombreImages != (ulong)fichier.Images.Count)
                        {
                            throw new ExceptionRejeu(
                                $"bloc de fin incohérent : {fin.NombreImages} images annoncées, {fichier.Images.Count} lues");
                        }
                        fichier.Fin = fin;
                        return fichier;
                    default:
                        // Type inconnu : ignoré, sa longueur permet de le sauter.
                        break;
                }
                position += longueur;
            }
            return fichier;
        }

        private static int DerniereImage(FichierRejeu fichier)
        {
            return Math.Max(0, fichier.Images.Count - 1);
        }

        private static bool LireTaille(byte[] octets, ref int position, out int taille)
        {
            taille = 0;
            if (octets.Length - position < 4) return false;
            uint valeur = BitConverter.ToUInt32(octets, position);
            if (valeur > int.MaxValue) return false;
            taille = (int)valeur;
            position += 4;
            return true;
        }

        /// <summary>Décode un morceau complet ; une lecture qui dépasse son
        /// contenu signifie un fichier corrompu.</summary>
        private static T Decoder<T>(byte[] octets, int debut, int longueur, string quoi, Func<BinaryReader, T> lire)
        {
            try
            {
                using (var flux = new MemoryStream(octets, debut, longueur, false))
                using (var lecteur = new BinaryReader(flux, Encoding.UTF8))
                {
                    return lire(lecteur);
                }
            }
            catch (EndOfStreamException)
            {
                throw new ExceptionRejeu($"bloc {quoi} illisible (contenu trop court)");
            }
            catch (ArgumentException erreur)
            {
                throw new ExceptionRejeu($"bloc {quoi} illisible ({erreur.Message})");
            }
        }

        // BinaryReader lit toujours en petit-boutiste, comme le format.

        private static string LireTexte(BinaryReader l)
        {
            uint n = l.ReadUInt32();
            byte[] octets = l.ReadBytes(checked((int)n));
            if (octets.Length != n) throw new EndOfStreamException();
            return Encoding.UTF8.GetString(octets);
        }

        private static Vector2 LireVec2(BinaryReader l)
        {
            float x = l.ReadSingle();
            float y = l.ReadSingle();
            return new Vector2(x, y);
        }

        private static float[] LireListeF32(BinaryReader l)
        {
            int n = l.ReadUInt16();
            var valeurs = new float[n];
            for (int i = 0; i < n; i++) valeurs[i] = l.ReadSingle();
            return valeurs;
        }

        private static EnteteRejeu LireEntete(BinaryReader l)
        {
            return new EnteteRejeu
            {
                VersionCoeur = LireTexte(l),
                ConfigToml = LireTexte(l),
                Graine = l.ReadUInt64(),
                Largeur = l.ReadSingle(),
                Hauteur = l.ReadSingle(),
                PasDeTemps = l.ReadSingle(),
                PasParImage = l.ReadUInt32(),
                EnergieTotaleMax = l.ReadInt64(),
                EnergieParGranule = l.ReadInt64(),
                EnergieMaxCreature = l.ReadInt64(),
                RayonGranule = l.ReadSingle(),
                RayonBille = l.ReadSingle(),
                PorteeOeil = l.ReadSingle(),
                DemiAngleOeil = l.ReadSingle(),
            };
        }

        private static ImageRejeu LireImage(BinaryReader l)
        {
            var image = new ImageRejeu { Pas = l.ReadUInt64() };
            int nombreCreatures = checked((int)l.ReadUInt32());
            image.Creatures = new EtatCreature[nombreCreatures];
            var valeurs = new List<float>(nombreCreatures * 4);
            for (int i = 0; i < nombreCreatures; i++)
            {
                var c = new EtatCreature
                {
                    Id = l.ReadUInt64(),
                    Position = LireVec2(l),
                    Orientation = l.ReadSingle(),
                    Energie = l.ReadInt64(),
                };
                c.NombreEntrees = l.ReadUInt16();
                c.DebutEntrees = valeurs.Count;
                for (int k = 0; k < c.NombreEntrees; k++) valeurs.Add(l.ReadSingle());
                c.NombreSorties = l.ReadUInt16();
                c.DebutSorties = valeurs.Count;
                for (int k = 0; k < c.NombreSorties; k++) valeurs.Add(l.ReadSingle());
                image.Creatures[i] = c;
            }
            image.ValeursCerveau = valeurs.ToArray();

            int nombreBilles = checked((int)l.ReadUInt32());
            image.Billes = new EtatBille[nombreBilles];
            for (int i = 0; i < nombreBilles; i++)
            {
                image.Billes[i] = new EtatBille { Id = l.ReadUInt64(), Position = LireVec2(l) };
            }

            int nombreEvenements = checked((int)l.ReadUInt32());
            image.Evenements = new Evenement[nombreEvenements];
            for (int i = 0; i < nombreEvenements; i++)
            {
                image.Evenements[i] = LireEvenement(l);
            }

            image.Resume = new ResumeImage
            {
                NombreGranules = l.ReadUInt32(),
                EnergieGranules = l.ReadInt64(),
                EnergieCreatures = l.ReadInt64(),
                Reservoir = l.ReadInt64(),
            };
            return image;
        }

        private static Evenement LireEvenement(BinaryReader l)
        {
            byte type = l.ReadByte();
            var e = new Evenement { Type = (TypeEvenement)type };
            switch (e.Type)
            {
                case TypeEvenement.ApparitionGranule:
                    e.Id = l.ReadUInt64();
                    e.Position = LireVec2(l);
                    e.Energie = l.ReadInt64();
                    byte origine = l.ReadByte();
                    if (origine > 2) throw new ArgumentException($"origine de granule inconnue : {origine}");
                    e.Origine = (OrigineGranule)origine;
                    break;
                case TypeEvenement.RetraitGranule:
                    e.Id = l.ReadUInt64();
                    break;
                case TypeEvenement.Naissance:
                    e.Description = LireDescription(l);
                    e.Id = e.Description.Id;
                    break;
                case TypeEvenement.Repas:
                    e.Id = l.ReadUInt64();
                    e.Granule = l.ReadUInt64();
                    e.Energie = l.ReadInt64();
                    break;
                case TypeEvenement.Mort:
                    e.Id = l.ReadUInt64();
                    e.Age = l.ReadUInt64();
                    e.GranulesMangees = l.ReadUInt64();
                    break;
                default:
                    throw new ArgumentException($"type d'événement inconnu : {type}");
            }
            return e;
        }

        private static DescriptionCreature LireDescription(BinaryReader l)
        {
            var d = new DescriptionCreature
            {
                Id = l.ReadUInt64(),
                Rayon = l.ReadSingle(),
                Masse = l.ReadSingle(),
                EnergieCorps = l.ReadInt64(),
            };
            int nombreOrganes = l.ReadUInt16();
            d.Organes = new OrganeRejeu[nombreOrganes];
            for (int i = 0; i < nombreOrganes; i++)
            {
                byte type = l.ReadByte();
                if (type > 2) throw new ArgumentException($"type d'organe inconnu : {type}");
                d.Organes[i] = new OrganeRejeu
                {
                    Type = (TypeOrgane)type,
                    Position = LireVec2(l),
                    Orientation = l.ReadSingle(),
                };
            }
            d.Hasard = l.ReadByte() != 0;
            d.NombreEntrees = l.ReadUInt16();
            d.NombreSorties = l.ReadUInt16();
            int nombreCables = checked((int)l.ReadUInt32());
            d.Cables = new CableRejeu[nombreCables];
            for (int i = 0; i < nombreCables; i++)
            {
                d.Cables[i] = new CableRejeu
                {
                    Source = l.ReadUInt16(),
                    Cible = l.ReadUInt16(),
                    Poids = l.ReadSingle(),
                };
            }
            d.Biais = LireListeF32(l);
            return d;
        }

        private static ControleRejeu LireControle(BinaryReader l)
        {
            return new ControleRejeu { Image = l.ReadUInt64(), Pas = l.ReadUInt64(), Empreinte = l.ReadUInt64() };
        }

        private static FinRejeu LireFin(BinaryReader l)
        {
            return new FinRejeu { NombreImages = l.ReadUInt64(), PasFinal = l.ReadUInt64(), EmpreinteFinale = l.ReadUInt64() };
        }
    }
}
