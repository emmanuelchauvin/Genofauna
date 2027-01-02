#!/usr/bin/env bash
# Script de démarrage des VMs GCP pour le Mode Grille Genofauna (Étape 14b/14c/14e).
# Supporte 3 rôles via métadonnées d'instance GCP :
#   - ROLE=relais      : e2-micro Always Free (genofauna-lab grille-relais)
#   - ROLE=worker-dual : 8 vCPUs Spot -> 2 processus grille-noeud (4 threads chacun = 8/8 vCPUs)
#   - ROLE=worker-poet : 8 vCPUs Spot -> 1 processus poet --niches 8 (8/8 vCPUs)

set -euo pipefail

META="http://metadata.google.internal/computeMetadata/v1/instance/attributes"
meta() {
  curl -fsS -H "Metadata-Flavor: Google" "${META}/$1" 2>/dev/null || echo "${2:-}"
}

ROLE="$(meta gf_role worker-dual)"
BUCKET="$(meta gf_bucket)"
RELAIS_IP="$(meta gf_relais_ip 127.0.0.1)"
DUREE_SEC="$(meta gf_duree_sec 86400)"
CONFIG_A="$(meta gf_config_a config/etape14a-modulaire.toml)"
CONFIG_B="$(meta gf_config_b config/etape14e-stereo.toml)"
GRAINE_A="$(meta gf_graine_a 0)"
GRAINE_B="$(meta gf_graine_b 500)"
NOEUD_BASE="$(meta gf_noeud_base gcp-worker)"
POET_ITERS="$(meta gf_poet_iters 80)"
POET_HORIZON="$(meta gf_poet_horizon 600)"
RUN_TAG="$(meta gf_run_tag default)"
POP_MODE="$(meta gf_pop_mode full)"
BUILDER="$(meta gf_builder false)"

WORKDIR="/opt/genofauna"
mkdir -p "${WORKDIR}/runs"
cd "${WORKDIR}"

exec > >(tee -a /var/log/genofauna-bootstrap.log) 2>&1
echo "=== [Genofauna GCP] Démarrage rôle=${ROLE} builder=${BUILDER} tag=${RUN_TAG} bucket=gs://${BUCKET} relais=${RELAIS_IP} ==="

# 1. Récupération des sources & du binaire Linux précompilé (compilation unique sur le builder 8 vCPUs).
gcloud storage cp "gs://${BUCKET}/src/genofauna-src-${RUN_TAG}.tar.gz" "${WORKDIR}/src.tar.gz"
tar -xzf "${WORKDIR}/src.tar.gz" -C "${WORKDIR}"

BIN="${WORKDIR}/genofauna-lab"
BIN_GCS="gs://${BUCKET}/bin/genofauna-lab-${RUN_TAG}"
if gcloud storage cp "${BIN_GCS}" "${BIN}" 2>/dev/null; then
  chmod +x "${BIN}"
  echo "[OK] Binaire précompilé téléchargé depuis ${BIN_GCS}"
elif [ "${BUILDER}" = "true" ]; then
  echo "[BUILD] Compilation unique en --release sur ce worker (8 vCPUs / 16 Go RAM)..."
  export DEBIAN_FRONTEND=noninteractive
  apt-get update -qq
  apt-get install -y -qq build-essential pkg-config curl ca-certificates
  export HOME=/root
  export RUSTUP_HOME=/root/.rustup
  export CARGO_HOME=/root/.cargo
  if [ ! -x /root/.cargo/bin/cargo ]; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain 1.100.1
  fi
  export PATH="/root/.cargo/bin:${PATH}"
  cargo build --release -p genofauna-lab
  cp "${WORKDIR}/target/release/genofauna-lab" "${BIN}"
  chmod +x "${BIN}"
  gcloud storage cp "${BIN}" "${BIN_GCS}"
  echo "[OK] Binaire compilé et publié dans ${BIN_GCS}"
else
  echo "[WAIT] En attente du binaire précompilé dans ${BIN_GCS}..."
  until gcloud storage cp "${BIN_GCS}" "${BIN}" 2>/dev/null; do
    sleep 10
  done
  chmod +x "${BIN}"
  echo "[OK] Binaire reçu depuis GCS."
fi

if [ "${POP_MODE}" = "p2" ]; then
  POP_ARGS=(
    --population-depart "genomes/champion-palier1-14e.json:80"
    --population-depart "genomes/predateur-5c.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier1-14e.json:70"
    --population-depart "genomes/predateur-5c.json:10"
  )
elif [ "${POP_MODE}" = "unif" ]; then
  POP_ARGS=(
    --population-depart "genomes/champion-palier1-14e.json:50"
    --population-depart "genomes/champion-social-palier2-19c.json:50"
    --population-depart "genomes/champion-outils-palier3-18ab.json:50"
    --population-depart "genomes/champion-coop-palier4-18v2.json:50"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:12"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier1-14e.json:40"
    --population-depart "genomes/champion-social-palier2-19c.json:40"
    --population-depart "genomes/champion-outils-palier3-18ab.json:40"
    --population-depart "genomes/champion-coop-palier4-18v2.json:40"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19e" ]; then
  POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:35"
    --population-depart "genomes/champion-social-palier2-19c-b.json:25"
    --population-depart "genomes/champion-social-palier2-19c-c.json:25"
    --population-depart "genomes/champion-outils-palier3-18ab.json:50"
    --population-depart "genomes/champion-coop-palier4-18v2.json:50"
    --population-depart "genomes/predateur-5c.json:12"
    --population-depart "genomes/carnivore-meute-10.json:13"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:30"
    --population-depart "genomes/champion-social-palier2-19c-b.json:20"
    --population-depart "genomes/champion-social-palier2-19c-c.json:20"
    --population-depart "genomes/champion-outils-palier3-18ab.json:45"
    --population-depart "genomes/champion-coop-palier4-18v2.json:45"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19f" ]; then
  POP_ARGS=(
    --population-depart "genomes/champion-palier3-cumul-19e.json:60"
    --population-depart "genomes/champion-palier3-cumul-19e-b.json:45"
    --population-depart "genomes/champion-coop-palier4-18v2.json:80"
    --population-depart "genomes/predateur-5c.json:12"
    --population-depart "genomes/carnivore-meute-10.json:13"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier3-cumul-19e.json:50"
    --population-depart "genomes/champion-palier3-cumul-19e-b.json:35"
    --population-depart "genomes/champion-coop-palier4-18v2.json:75"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19h" ]; then
  # Amorçage Substrat V2 Pur (19f+19g : zéro câble V1 [outils] / [memoire_sociale]).
  POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:70"
    --population-depart "genomes/champion-social-palier2-19c-c.json:55"
    --population-depart "genomes/champion-palier1-14e.json:55"
    --population-depart "genomes/predateur-5c.json:12"
    --population-depart "genomes/carnivore-meute-10.json:13"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:60"
    --population-depart "genomes/champion-social-palier2-19c-c.json:45"
    --population-depart "genomes/champion-palier1-14e.json:50"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "p3v23" ]; then
  # Camp d'entraînement Palier 3 V2.3 pur : cerveaux compacts (12–50 câbles) + prédateurs légers.
  POP_ARGS=(
    --population-depart "genomes/proies-5a.json:45"
    --population-depart "genomes/herbivore-champion-8b3c.json:35"
    --population-depart "genomes/etalon-palier1.json:25"
    --population-depart "genomes/predateur-5c.json:5"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/proies-5a.json:45"
    --population-depart "genomes/herbivore-champion-8b3c.json:35"
    --population-depart "genomes/etalon-palier1.json:25"
    --population-depart "genomes/predateur-5c.json:5"
  )
elif [ "${POP_MODE}" = "p3v23bis" ]; then
  # Phase 2 Palier 3 V2.3 : amorçage direct sur les 3 pré-champions compacts évolués (39–57 câbles).
  POP_ARGS=(
    --population-depart "genomes/prechampion-outils-v23-a.json:45"
    --population-depart "genomes/prechampion-outils-v23-b.json:30"
    --population-depart "genomes/prechampion-outils-v23-c.json:25"
    --population-depart "genomes/etalon-palier1.json:5"
    --population-depart "genomes/predateur-5c.json:5"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/prechampion-outils-v23-a.json:45"
    --population-depart "genomes/prechampion-outils-v23-b.json:30"
    --population-depart "genomes/prechampion-outils-v23-c.json:25"
    --population-depart "genomes/etalon-palier1.json:5"
    --population-depart "genomes/predateur-5c.json:5"
  )
elif [ "${POP_MODE}" = "unif19k" ]; then
  # Unification finale Substrat V2 Pur (P1+P2 x P3+P4a V2.3) : distance(19c, 106) = 1.709 <= 2.4.
  POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:55"
    --population-depart "genomes/champion-social-palier2-19c-c.json:35"
    --population-depart "genomes/champion-palier1-14e.json:15"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:55"
    --population-depart "genomes/champion-outils-v23-19j.json:15"
    --population-depart "genomes/champion-coop-v23-19j.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:45"
    --population-depart "genomes/champion-social-palier2-19c-c.json:30"
    --population-depart "genomes/champion-palier1-14e.json:10"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:45"
    --population-depart "genomes/champion-outils-v23-19j.json:15"
    --population-depart "genomes/champion-coop-v23-19j.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19l" ]; then
  # Vague 1 de nuit G2 : fusion P1a/P1b + P2 (100/97/82) + P3+P4a (19j/19k) sous rareté alimentaire.
  POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:35"
    --population-depart "genomes/champion-p1b-19k.json:35"
    --population-depart "genomes/champion-social-p2-100-19k.json:25"
    --population-depart "genomes/champion-social-p2-97-19k.json:20"
    --population-depart "genomes/champion-hybride-123-19k.json:25"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:30"
    --population-depart "genomes/champion-outils-coop-v23-19k.json:20"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-social-palier2-19c.json:30"
    --population-depart "genomes/champion-p1b-19k.json:30"
    --population-depart "genomes/champion-social-p2-100-19k.json:20"
    --population-depart "genomes/champion-social-p2-97-19k.json:15"
    --population-depart "genomes/champion-hybride-123-19k.json:25"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:25"
    --population-depart "genomes/champion-outils-coop-v23-19k.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19lbis" ]; then
  # Vague 2 de nuit G3 : 50/50 champions P1+P2+ObjLourd (023/001/071) x bP>0.55 (062/106/105/046).
  POP_ARGS=(
    --population-depart "genomes/champion-palier2-19l.json:40"
    --population-depart "genomes/champion-p1b-p2-19l.json:40"
    --population-depart "genomes/champion-p2-100-final-19l.json:15"
    --population-depart "genomes/champion-hybride-p2-s60-19l.json:25"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:35"
    --population-depart "genomes/champion-outils-coop-v23-19k.json:20"
    --population-depart "genomes/champion-coop-p4a-19l.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier2-19l.json:35"
    --population-depart "genomes/champion-p1b-p2-19l.json:35"
    --population-depart "genomes/champion-p2-100-final-19l.json:10"
    --population-depart "genomes/champion-hybride-p2-s60-19l.json:20"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:30"
    --population-depart "genomes/champion-outils-coop-v23-19k.json:15"
    --population-depart "genomes/champion-coop-p4a-19l.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19m" ]; then
  # Vague 3 express de nuit G4 : fusion des champions G3+G4 (P1+P2 + P1b + P1a/s100 + P2/s60 + P3/fw4 + P4a/fw2).
  POP_ARGS=(
    --population-depart "genomes/champion-palier2-19l.json:35"
    --population-depart "genomes/champion-p1b-p2-19l.json:30"
    --population-depart "genomes/champion-p1b-19lbis.json:15"
    --population-depart "genomes/champion-p1a-s100-19lbis.json:25"
    --population-depart "genomes/champion-p2-s60-19lbis.json:25"
    --population-depart "genomes/champion-p3-fw4-19lbis.json:20"
    --population-depart "genomes/champion-p4a-fw2-19lbis.json:15"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:25"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier2-19l.json:30"
    --population-depart "genomes/champion-p1b-p2-19l.json:25"
    --population-depart "genomes/champion-p1b-19lbis.json:15"
    --population-depart "genomes/champion-p1a-s100-19lbis.json:20"
    --population-depart "genomes/champion-p2-s60-19lbis.json:20"
    --population-depart "genomes/champion-p3-fw4-19lbis.json:20"
    --population-depart "genomes/champion-p4a-fw2-19lbis.json:10"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:20"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19n" ]; then
  # Campagne 48h Palier 4 (quadruple-badge) : fusion G5 triple-badge (3 319 IG) x champions P4a Pur V2.
  POP_ARGS=(
    --population-depart "genomes/champion-palier3-19m.json:50"
    --population-depart "genomes/champion-palier2-p3-19m.json:25"
    --population-depart "genomes/champion-palier2-19m.json:15"
    --population-depart "genomes/champion-p1b-19m.json:10"
    --population-depart "genomes/champion-coop-p4a-19l.json:30"
    --population-depart "genomes/champion-p4a-fw2-19lbis.json:25"
    --population-depart "genomes/champion-outils-coop-v23-19k.json:20"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier3-19m.json:45"
    --population-depart "genomes/champion-palier2-p3-19m.json:20"
    --population-depart "genomes/champion-palier2-19m.json:10"
    --population-depart "genomes/champion-p1b-19m.json:10"
    --population-depart "genomes/champion-coop-p4a-19l.json:25"
    --population-depart "genomes/champion-p4a-fw2-19lbis.json:20"
    --population-depart "genomes/champion-outils-coop-v23-19k.json:15"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19o" ]; then
  # Tir express 18h (bloat 280, spéciation 3.0) : fusion 3 319 IG x P3 100/100+P4a x P4a 70%.
  POP_ARGS=(
    --population-depart "genomes/champion-palier3-19m.json:50"
    --population-depart "genomes/champion-palier2-final-19n.json:25"
    --population-depart "genomes/champion-palier2-p3-19m.json:15"
    --population-depart "genomes/champion-p1b-19m.json:10"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:35"
    --population-depart "genomes/champion-p4a-70-fw-19n.json:30"
    --population-depart "genomes/champion-coop-p4a-19l.json:15"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:10"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier3-19m.json:45"
    --population-depart "genomes/champion-palier2-final-19n.json:20"
    --population-depart "genomes/champion-palier2-p3-19m.json:10"
    --population-depart "genomes/champion-p1b-19m.json:10"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:30"
    --population-depart "genomes/champion-p4a-70-fw-19n.json:25"
    --population-depart "genomes/champion-coop-p4a-19l.json:10"
    --population-depart "genomes/champion-outils-coop-v23-19j.json:10"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19p" ]; then
  # Marathon du Nouvel An — Vague 1 (72h, bloat 280, spéciation 3.0) : 4 briques compactes (103–146 cab).
  POP_ARGS=(
    --population-depart "genomes/champion-palier3-19m.json:45"
    --population-depart "genomes/champion-p1p2-p4pre-19o.json:45"
    --population-depart "genomes/champion-p4a-60-19o.json:30"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:30"
    --population-depart "genomes/champion-p4a-70-fw-19n.json:20"
    --population-depart "genomes/champion-palier2-final-19n.json:10"
    --population-depart "genomes/champion-p1p2-p4-s362-19o.json:10"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier3-19m.json:40"
    --population-depart "genomes/champion-p1p2-p4pre-19o.json:40"
    --population-depart "genomes/champion-p4a-60-19o.json:25"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:25"
    --population-depart "genomes/champion-p4a-70-fw-19n.json:15"
    --population-depart "genomes/champion-palier2-final-19n.json:10"
    --population-depart "genomes/champion-p1p2-p4-s362-19o.json:5"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19q" ]; then
  # Marathon Nouvel An — Vague 2 (96h, spéciation 2.6, bloat 240) : stabilisation 4/4 en pop finale & poussée 4 450+ IG.
  POP_ARGS=(
    --population-depart "genomes/champion-palier4-19p.json:55"
    --population-depart "genomes/champion-palier4-p2-100-19p.json:55"
    --population-depart "genomes/champion-p1p2p4-final-19p.json:25"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:25"
    --population-depart "genomes/champion-palier3-19m.json:20"
    --population-depart "genomes/champion-p4a-60-19o.json:10"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier4-19p.json:45"
    --population-depart "genomes/champion-palier4-p2-100-19p.json:45"
    --population-depart "genomes/champion-p1p2p4-final-19p.json:20"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:25"
    --population-depart "genomes/champion-palier3-19m.json:15"
    --population-depart "genomes/champion-p4a-60-19o.json:10"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19r" ]; then
  # Marathon Nouvel An — Vague 3 finale (48h, spéciation 2.4, bloat 220) : poussée survie ×3.5-4.5, P3 95-100% & P4a 100%.
  POP_ARGS=(
    --population-depart "genomes/champion-palier4-19q.json:50"
    --population-depart "genomes/champion-palier4-final-19q.json:45"
    --population-depart "genomes/champion-palier4-p3-95-19q.json:35"
    --population-depart "genomes/champion-palier4-19p.json:25"
    --population-depart "genomes/champion-p1b-19m.json:20"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier4-19q.json:40"
    --population-depart "genomes/champion-palier4-final-19q.json:35"
    --population-depart "genomes/champion-palier4-p3-95-19q.json:30"
    --population-depart "genomes/champion-palier4-19p.json:20"
    --population-depart "genomes/champion-p1b-19m.json:20"
    --population-depart "genomes/champion-p3-100-p4a-19n.json:15"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "unif19s" ]; then
  # Poussée P4+ au-delà de 4 407 IG en intégrant les meilleurs champions 4/4 du 2027-01-01.
  POP_ARGS=(
    --population-depart "genomes/champion-palier4-19q.json:45"
    --population-depart "genomes/champion-palier4-allround-202701.json:45"
    --population-depart "genomes/champion-palier4-final-19r.json:35"
    --population-depart "genomes/champion-palier4-compact-202701.json:35"
    --population-depart "genomes/champion-palier4-p3-100-19r.json:30"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier4-19q.json:40"
    --population-depart "genomes/champion-palier4-allround-202701.json:40"
    --population-depart "genomes/champion-palier4-final-19r.json:30"
    --population-depart "genomes/champion-palier4-compact-202701.json:25"
    --population-depart "genomes/champion-palier4-p3-100-19r.json:25"
    --population-depart "genomes/predateur-5c.json:10"
    --population-depart "genomes/carnivore-meute-10.json:10"
  )
elif [ "${POP_MODE}" = "carnv2" ]; then
  # Co-évolution de carnivores terrestres CTRNN V2 (ZÉRO requin à 2 câbles).
  POP_ARGS=(
    --population-depart "genomes/omnivore-v2-202701.json:35"
    --population-depart "genomes/omnivore-v2-19q.json:35"
    --population-depart "genomes/omnivore-volant-v2-202701.json:25"
    --population-depart "genomes/carnivore-meute-10.json:25"
    --population-depart "genomes/predateur-5c.json:15"
    --population-depart "genomes/champion-palier4-allround-202701.json:30"
    --population-depart "genomes/champion-palier4-compact-202701.json:25"
    --population-depart "genomes/oiseau-v2-202701.json:10"
    --population-depart "genomes/nageur-v2-202701.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/omnivore-v2-202701.json:30"
    --population-depart "genomes/omnivore-v2-19q.json:30"
    --population-depart "genomes/omnivore-volant-v2-202701.json:20"
    --population-depart "genomes/carnivore-meute-10.json:20"
    --population-depart "genomes/predateur-5c.json:15"
    --population-depart "genomes/champion-palier4-allround-202701.json:25"
    --population-depart "genomes/champion-palier4-compact-202701.json:20"
    --population-depart "genomes/oiseau-v2-202701.json:10"
    --population-depart "genomes/nageur-v2-202701.json:10"
  )
elif [ "${POP_MODE}" = "unif19t" ]; then
  # Co-évolution après-midi (72h) : meilleurs champions 4/4 face aux nouveaux carnivores terrestres CTRNN V2.
  POP_ARGS=(
    --population-depart "genomes/champion-palier4-19q.json:40"
    --population-depart "genomes/champion-palier4-compact-20270102.json:40"
    --population-depart "genomes/champion-palier4-allround-202701.json:35"
    --population-depart "genomes/champion-palier4-final-19r.json:30"
    --population-depart "genomes/champion-palier4-p3-100-19r.json:25"
    --population-depart "genomes/omnivore-v2-202701.json:10"
    --population-depart "genomes/carnivore-terrestre-v2-20270102.json:15"
    --population-depart "genomes/carnivore-poet-v2-20270102.json:15"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier4-19q.json:35"
    --population-depart "genomes/champion-palier4-compact-20270102.json:35"
    --population-depart "genomes/champion-palier4-allround-202701.json:30"
    --population-depart "genomes/champion-palier4-final-19r.json:25"
    --population-depart "genomes/champion-palier4-p3-100-19r.json:20"
    --population-depart "genomes/omnivore-v2-202701.json:10"
    --population-depart "genomes/carnivore-terrestre-v2-20270102.json:13"
    --population-depart "genomes/carnivore-poet-v2-20270102.json:12"
  )
else
  POP_ARGS=(
    --population-depart "genomes/champion-palier1-14e.json:90"
    --population-depart "genomes/champion-outils-palier3-18ab.json:40"
    --population-depart "genomes/champion-coop-palier4-18v2.json:40"
    --population-depart "genomes/herbivore-terrestre-10.json:25"
    --population-depart "genomes/oiseau-10.json:20"
    --population-depart "genomes/poisson-10.json:20"
    --population-depart "genomes/camoufle-10.json:12"
    --population-depart "genomes/venimeux-10.json:12"
    --population-depart "genomes/omnivore-10.json:15"
    --population-depart "genomes/carnivore-meute-10.json:24"
    --population-depart "genomes/requin-10.json:10"
  )
  POET_POP_ARGS=(
    --population-depart "genomes/champion-palier1-14e.json:45"
    --population-depart "genomes/champion-outils-palier3-18ab.json:25"
    --population-depart "genomes/champion-coop-palier4-18v2.json:25"
    --population-depart "genomes/herbivore-terrestre-10.json:15"
    --population-depart "genomes/oiseau-10.json:15"
    --population-depart "genomes/poisson-10.json:15"
    --population-depart "genomes/camoufle-10.json:10"
    --population-depart "genomes/venimeux-10.json:10"
    --population-depart "genomes/omnivore-10.json:10"
    --population-depart "genomes/carnivore-meute-10.json:20"
    --population-depart "genomes/requin-10.json:10"
  )
fi

# 2. Rôle Relais HTTP+JSON (e2-micro Always Free).
if [ "${ROLE}" = "relais" ]; then
  echo "=== Lancement Relais HTTP+JSON sur 0.0.0.0:7878 ==="
  while true; do
    "${BIN}" grille-relais --ecoute 0.0.0.0:7878 --capacite-file 512 || true
    sleep 2
  done
  exit 0
fi

# 3. Synchronisation périodique GCS + capture du signal de préemption Spot GCP (30 s).
RUNS_GCS="gs://${BUCKET}/runs-${RUN_TAG}/$(hostname)"
sync_vers_gcs() {
  echo "[SYNC] Synchronisation ${WORKDIR}/runs -> ${RUNS_GCS}/"
  gcloud storage rsync -r "${WORKDIR}/runs" "${RUNS_GCS}" || true
}

trap 'echo "[PREEMPTION] Signal reçu, sauvegarde GCS immédiate..."; sync_vers_gcs; exit 0' SIGTERM SIGINT

# Récupère d'éventuels checkpoints antérieurs (reprise automatique après préemption Spot).
gcloud storage rsync -r "${RUNS_GCS}" "${WORKDIR}/runs" 2>/dev/null || true

# Boucle de synchronisation toutes les 15 minutes en arrière-plan.
(
  while true; do
    sleep 900
    sync_vers_gcs
  done
) &
SYNC_PID=$!

export GENOFAUNA_CHECKPOINT_S=7200

# 4. Exécution du worker selon le rôle.
if [ "${ROLE}" = "worker-dual" ]; then
  OUT_A="${WORKDIR}/runs/${NOEUD_BASE}-1"
  OUT_B="${WORKDIR}/runs/${NOEUD_BASE}-2"
  mkdir -p "${OUT_A}" "${OUT_B}"

  echo "=== Lancement 2 nœuds grille-noeud en parallèle (4 + 4 = 8 vCPUs) ==="
  RAYON_NUM_THREADS=4 "${BIN}" grille-noeud \
    --id "${NOEUD_BASE}-1" \
    --config "${CONFIG_A}" \
    --duree "${DUREE_SEC}" \
    --relais "http://${RELAIS_IP}:7878" \
    --periode-echange 600 \
    --migrants-par-echange 4 \
    --graine-decalage "${GRAINE_A}" \
    --reprendre "${OUT_A}" \
    --sortie "${OUT_A}" \
    "${POP_ARGS[@]}" > "${OUT_A}/noeud.log" 2>&1 &
  PID_A=$!

  RAYON_NUM_THREADS=4 "${BIN}" grille-noeud \
    --id "${NOEUD_BASE}-2" \
    --config "${CONFIG_B}" \
    --duree "${DUREE_SEC}" \
    --relais "http://${RELAIS_IP}:7878" \
    --periode-echange 600 \
    --migrants-par-echange 4 \
    --graine-decalage "${GRAINE_B}" \
    --reprendre "${OUT_B}" \
    --sortie "${OUT_B}" \
    "${POP_ARGS[@]}" > "${OUT_B}/noeud.log" 2>&1 &
  PID_B=$!

  wait "${PID_A}" || true
  wait "${PID_B}" || true

elif [ "${ROLE}" = "worker-poet" ]; then
  OUT_P="${WORKDIR}/runs/${NOEUD_BASE}"
  mkdir -p "${OUT_P}"

  echo "=== Lancement POET 8 niches (8/8 vCPUs) connecté au relais ${RELAIS_IP}:7878 ==="
  RAYON_NUM_THREADS=8 "${BIN}" poet \
    --config "${CONFIG_A}" \
    --niches 8 \
    --iterations "${POET_ITERS}" \
    --horizon "${POET_HORIZON}" \
    --amorcage 300 \
    --periode-transfert 2 \
    --periode-env 3 \
    --migrants-transfert 4 \
    --taille 180 \
    --graine "${GRAINE_A}" \
    --relais "http://${RELAIS_IP}:7878" \
    --noeud-id "${NOEUD_BASE}" \
    --sortie "${OUT_P}" \
    "${POET_POP_ARGS[@]}" \
    > "${OUT_P}/poet.log" 2>&1 || true
fi

kill "${SYNC_PID}" 2>/dev/null || true
sync_vers_gcs
echo "=== [Genofauna GCP] Run terminé et sauvegardé dans GCS -> extinction propre de la VM ==="
shutdown -h now
