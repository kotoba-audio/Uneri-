#!/usr/bin/env bash
# Régénère app/ui/studio/*.webp. Prérequis : rustc, ffmpeg, cwebp.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
rustc --edition 2021 -O -C target-cpu=native -o "$tmp/render" scripts/studio-render.rs
for s in ${SCENES:-knob-pedal foot pedal face}; do
  size=$("$tmp/render" "$s" "$tmp/$s.raw" ${SPP:-})
  # Débruitage léger pour la façade ; les objets ont assez d'échantillons.
  vf=null; [[ "$s" = face || "$s" = dmg ]] && vf="nlmeans=s=1.2:p=3:r=7"
  ffmpeg -v error -y -f rawvideo -pix_fmt rgba -s "$size" -i "$tmp/$s.raw" -vf "$vf" "$tmp/$s.png"
  cwebp -quiet -q 86 -alpha_q 100 "$tmp/$s.png" -o "app/ui/studio/$s.webp"
  echo "$s $size"
done
