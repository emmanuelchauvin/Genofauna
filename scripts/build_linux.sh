#!/usr/bin/env bash
# Empaquete le worker 1-clic Genofauna@Home (et le client Unity 3D si Unity est présent) sous Linux x86_64.
set -euo pipefail

RACINE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$RACINE"

echo "[1/3] Compilation release Rust (genofauna-ffi + genofauna-lab)..."
cargo build --release -p genofauna-ffi -p genofauna-lab

echo "[2/3] Empaquetage du worker 1-clic Linux..."
DIST_WORKER="target/dist/genofauna-worker-linux-x64"
rm -rf "$DIST_WORKER"
mkdir -p "$DIST_WORKER/config" "$DIST_WORKER/genomes"
cp target/release/genofauna-lab "$DIST_WORKER/"
cp config/*.toml "$DIST_WORKER/config/"
cp genomes/*.json "$DIST_WORKER/genomes/"

cat > "$DIST_WORKER/contribuer.sh" << 'EOF'
#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
read -rp "URL du relais [https://grille.genofauna.org] : " RELAIS
RELAIS="${RELAIS:-https://grille.genofauna.org}"
read -rp "Votre pseudo public [Explorateur] : " PSEUDO
PSEUDO="${PSEUDO:-Explorateur}"
read -rp "Budget CPU en % [50] : " CPU
CPU="${CPU:-50}"
read -rp "Plage horaire nocturne optionnelle (ex. 23:00-07:00, vide = continu) : " HORAIRES
EXTRA=()
if [[ -n "$HORAIRES" ]]; then EXTRA=(--horaires "$HORAIRES"); fi
exec ./genofauna-lab contribuer --relais "$RELAIS" --pseudo "$PSEUDO" --cpu "$CPU" --dossier ./worker-data "${EXTRA[@]}"
EOF
chmod +x "$DIST_WORKER/contribuer.sh" "$DIST_WORKER/genofauna-lab"
tar -czf "target/dist/genofauna-worker-linux-x64.tar.gz" -C target/dist genofauna-worker-linux-x64

echo "[3/3] Vérification d'Unity 6.7 pour le client 3D Linux..."
UNITY_BIN="${UNITY_EDITOR:-$HOME/Unity/Hub/Editor/6000.7.0f1/Editor/Unity}"
if [[ -x "$UNITY_BIN" ]]; then
  cp target/release/libgenofauna_ffi.so unity/GenofaunaViewer/Assets/Plugins/
  "$UNITY_BIN" -batchmode -nographics -projectPath "$RACINE/unity/GenofaunaViewer" \
    -executeMethod Genofauna.Editor.BuildGenofauna.BuildLinuxCLI -logFile "$RACINE/target/unity-build-linux.log"
  tar -czf "target/dist/Genofauna-Linux-x64.tar.gz" -C target/dist Genofauna-Linux
  echo "OK : client 3D Linux + worker prêts dans target/dist/."
else
  echo "OK : worker Linux prêt (target/dist/genofauna-worker-linux-x64.tar.gz). Définissez UNITY_EDITOR pour compiler aussi le client 3D."
fi
