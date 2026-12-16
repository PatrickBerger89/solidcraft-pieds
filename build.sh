#!/usr/bin/env bash
# Construit le paquet du plugin Pieds / Feet : pieds-<version>.zip, prêt pour
# SolidCraft › Préférences › Plugins › Installer.
# Il faut : rustup target add wasm32-unknown-unknown ; cargo install wasm-tools ; Python 3.
# Les compilations et le paquet vont dans le dossier cible de cargo (target, ou celui de
# CARGO_TARGET_DIR ou de .cargo/config.toml).
set -euo pipefail
cd "$(dirname "$0")"

TARGET=$(cargo metadata --format-version 1 --no-deps | python -I -c "import sys, json; print(json.load(sys.stdin)['target_directory'].replace(chr(92), '/'))")
VERSION=$(grep -m1 '^version' plugins/pieds/Cargo.toml | sed 's/.*"\(.*\)"/\1/')
STAGE="$TARGET/paquet/pieds"
ZIP="$TARGET/paquet/pieds-$VERSION.zip"

cargo test --quiet -p pieds
rm -rf "$STAGE" && mkdir -p "$STAGE/icons" "$STAGE/pictures"
cargo run --quiet -p pieds --example pieds-manifest > "$STAGE/plugin.json"
# Les chemins des sources de cargo (dans le dossier de l'utilisateur) sont remplacés par « cargo »
# dans le fichier du plugin, pour qu'il ne montre pas le nom de la session.
CARGO_DIR=${CARGO_HOME:-$(python -I -c "import os; print(os.path.join(os.path.expanduser('~'), '.cargo'))")}
RUSTFLAGS="--remap-path-prefix=$CARGO_DIR=cargo" cargo build --release --target wasm32-unknown-unknown -p pieds
wasm-tools component new "$TARGET/wasm32-unknown-unknown/release/pieds.wasm" -o "$STAGE/pieds.wasm"
wasm-tools validate "$STAGE/pieds.wasm"
cp plugins/pieds/icons/*.svg "$STAGE/icons/"
cp plugins/pieds/pictures/*.png "$STAGE/pictures/"
cp README.md "$STAGE/"
cp LICENSE-omicore "$STAGE/"
mkdir -p "$STAGE/tests" && cp plugins/pieds/tests/*.json "$STAGE/tests/"

rm -f "$ZIP"
python -I - "$STAGE" "$ZIP" <<'EOF'
import sys, zipfile
from pathlib import Path
stage, zip_path = Path(sys.argv[1]), sys.argv[2]
with zipfile.ZipFile(zip_path, "w", zipfile.ZIP_DEFLATED) as z:
    for f in sorted(stage.rglob("*")):
        if f.is_file():
            z.write(f, f.relative_to(stage).as_posix())
EOF
echo "Paquet : $STAGE"
echo "Zip : $ZIP"
