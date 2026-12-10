// Lecture d'un fichier de rejeu (.gfrj), écrit par l'atelier Rust.
// Le format, octet par octet, est décrit dans docs/FORMAT-REJEU.md (version 4 ; la version 3 se lit aussi).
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
        /// <summary>Pas de la première image : 0 pour un enregistrement depuis
        /// le démarrage, davantage pour une fenêtre de rejeu.</summary>
        public ulong PasDebut;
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
        /// <summary>Évolution active (reproduction, mutations, plancher).</summary>
        public bool Evolution;
        /// <summary>Prédation active (mâchoires, morsures ; étape 5b).</summary>
        public bool Predation;
        /// <summary>Canaux de chaque œil : 1 (nourriture), ou 3 avec la
        /// prédation (nourriture, petite créature, danger).</summary>
        public int NombreCanaux;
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
        /// <summary>Rayon actuel du corps (version 4 : un juvénile grandit).
        /// 0 dans un fichier de version 3 : prendre alors le rayon de la
        /// description (voir RayonActuel).</summary>
        public float Rayon;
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
        Morsure = 6,
    }

    public enum OrigineGranule : byte
    {
        Depart = 0,
        Repousse = 1,
        Carcasse = 2,
    }

    /// <summary>Un événement. Les champs utilisés dépendent du type :
    /// apparition (Id, Position, Energie, Origine), retrait (Id), naissance
    /// (Description), repas (Id = créature, Granule, Energie), morsure (Id =
    /// mordeur, Victime, Energie), mort (Id, Age, GranulesMangees, TueePar :
    /// 0 pour une mort de faim).</summary>
    public struct Evenement
    {
        public TypeEvenement Type;
        public ulong Id;
        public ulong Granule;
        public ulong Victime;
        public ulong TueePar;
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
        /// <summary>Œil : distance de vision (0 pour les autres organes).</summary>
        public float Portee;
        /// <summary>Œil : demi-ouverture du cône de vision, en radians (0 sinon).</summary>
        public float DemiAngle;
        /// <summary>Déplaceur : facteur de la force de base (0 sinon).</summary>
        public float Force;
    }

    /// <summary>Câble : neurones numérotés entrées d'abord, puis sorties, puis
    /// neurones cachés. Un câble inactif ne transmet rien.</summary>
    public struct CableRejeu
    {
        public int Source;
        public int Cible;
        public float Poids;
        public bool Actif;
    }

    public enum OrigineCreature : byte
    {
        Depart = 0,
        Reproduction = 1,
        Reensemencement = 2,
    }

    /// <summary>Description complète d'une créature, donnée à sa naissance.
    /// Dans une fenêtre de rejeu, les créatures déjà vivantes au début sont
    /// décrites par une naissance marquée DebutFenetre : Age, GranulesMangees
    /// et Descendants sont alors ceux du début de la fenêtre (0 sinon).</summary>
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
        public int NombreCaches;
        /// <summary>Tous les câbles, actifs ou non.</summary>
        public CableRejeu[] Cables;
        /// <summary>Un biais par sortie, puis par neurone caché.</summary>
        public float[] Biais;
        /// <summary>Parent (0 : né au démarrage ou par réensemencement).</summary>
        public ulong Parent;
        public uint Generation;
        /// <summary>Fondateur de la lignée.</summary>
        public ulong Fondateur;
        public OrigineCreature Origine;
        public bool DebutFenetre;
        /// <summary>Âge, en pas, au moment de l'événement.</summary>
        public ulong Age;
        public ulong GranulesMangees;
        /// <summary>Descendants directs au moment de l'événement.</summary>
        public uint Descendants;
        /// <summary>Taille de la mâchoire ; 0 sans mâchoire (étape 5b).</summary>
        public float Machoire;
        /// <summary>Régime : 0 herbivore pur, 1 carnivore pur.</summary>
        public float Regime;
        /// <summary>Créatures tuées au moment de l'événement.</summary>
        public uint ProiesTuees;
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

    /// <summary>Décodeur du format de rejeu, version 4 (et 3).</summary>
    public static class LecteurRejeu
    {
        public const uint VersionFormat = 4;
        /// <summary>Plus ancienne version lue : ses images n'ont pas le rayon.</summary>
        public const uint VersionMinimale = 3;

        /// <summary>Rayon à dessiner : celui de l'image (version 4), sinon celui
        /// de la description. Unity ne recalcule jamais la croissance.</summary>
        public static float RayonActuel(EtatCreature etat, DescriptionCreature description)
        {
            return etat.Rayon > 0f ? etat.Rayon : description.Rayon;
        }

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
            if (version < VersionMinimale || version > VersionFormat)
            {
                throw new ExceptionRejeu(
                    $"version {version} du format de rejeu non prise en charge (versions lues : {VersionMinimale} à {VersionFormat}) ; " +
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
                        fichier.Images.Add(Decoder(octets, position, longueur, "image", l => LireImage(l, version)));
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

        /// <summary>Booléen sur un octet : 0 ou 1.</summary>
        private static bool LireBooleen(BinaryReader l)
        {
            byte valeur = l.ReadByte();
            if (valeur > 1) throw new ArgumentException($"booléen invalide : {valeur}");
            return valeur == 1;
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
                PasDebut = l.ReadUInt64(),
                Largeur = l.ReadSingle(),
                Hauteur = l.ReadSingle(),
                PasDeTemps = l.ReadSingle(),
                PasParImage = l.ReadUInt32(),
                EnergieTotaleMax = l.ReadInt64(),
                EnergieParGranule = l.ReadInt64(),
                EnergieMaxCreature = l.ReadInt64(),
                RayonGranule = l.ReadSingle(),
                RayonBille = l.ReadSingle(),
                Evolution = LireBooleen(l),
                Predation = LireBooleen(l),
                NombreCanaux = l.ReadByte(),
            };
        }

        private static ImageRejeu LireImage(BinaryReader l, int version)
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
                };
                // Version 3 : pas de rayon dans l'image (0 : celui de la description).
                c.Rayon = version >= 4 ? l.ReadSingle() : 0f;
                c.Energie = l.ReadInt64();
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
                case TypeEvenement.Morsure:
                    e.Id = l.ReadUInt64();
                    e.Victime = l.ReadUInt64();
                    e.Energie = l.ReadInt64();
                    break;
                case TypeEvenement.Mort:
                    e.Id = l.ReadUInt64();
                    e.Age = l.ReadUInt64();
                    e.GranulesMangees = l.ReadUInt64();
                    e.TueePar = l.ReadUInt64();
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
                    Portee = l.ReadSingle(),
                    DemiAngle = l.ReadSingle(),
                    Force = l.ReadSingle(),
                };
            }
            d.Hasard = LireBooleen(l);
            d.NombreEntrees = l.ReadUInt16();
            d.NombreSorties = l.ReadUInt16();
            d.NombreCaches = l.ReadUInt16();
            int nombreCables = checked((int)l.ReadUInt32());
            int neurones = d.NombreEntrees + d.NombreSorties + d.NombreCaches;
            d.Cables = new CableRejeu[nombreCables];
            for (int i = 0; i < nombreCables; i++)
            {
                var cable = new CableRejeu
                {
                    Source = l.ReadUInt16(),
                    Cible = l.ReadUInt16(),
                    Poids = l.ReadSingle(),
                    Actif = LireBooleen(l),
                };
                if (cable.Source >= neurones || cable.Cible >= neurones)
                {
                    throw new ArgumentException($"câble {cable.Source} → {cable.Cible} : neurone inexistant");
                }
                d.Cables[i] = cable;
            }
            d.Biais = LireListeF32(l);
            if (d.Biais.Length != d.NombreSorties + d.NombreCaches)
            {
                throw new ArgumentException($"{d.Biais.Length} biais pour {d.NombreSorties} sorties et {d.NombreCaches} neurones cachés");
            }
            d.Parent = l.ReadUInt64();
            d.Generation = l.ReadUInt32();
            d.Fondateur = l.ReadUInt64();
            byte origine = l.ReadByte();
            if (origine > 2) throw new ArgumentException($"origine de créature inconnue : {origine}");
            d.Origine = (OrigineCreature)origine;
            d.DebutFenetre = LireBooleen(l);
            d.Age = l.ReadUInt64();
            d.GranulesMangees = l.ReadUInt64();
            d.Descendants = l.ReadUInt32();
            d.Machoire = l.ReadSingle();
            d.Regime = l.ReadSingle();
            d.ProiesTuees = l.ReadUInt32();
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
