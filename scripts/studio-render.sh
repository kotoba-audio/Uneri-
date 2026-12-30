#!/usr/bin/env bash
# Régénère app/ui/rack/*.webp. Prérequis : rustc, ffmpeg, cwebp.
# SCENES=dmg rend à la place le fond du DMG, dans target/dmg.webp.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
rustc --edition 2021 -O -C target-cpu=native -o "$tmp/render" scripts/studio-render.rs
# « floor » se pose sur « rack » : garder cet ordre.
for s in ${SCENES:-rack floor glow silk}; do
  size=$("$tmp/render" "$s" "$tmp/$s.raw" ${SPP:-})
  vf="nlmeans=s=2.2:p=3:r=7,format=rgb24"; q=84; out="app/ui/rack/$s.webp"
  [[ "$s" = dmg ]] && { vf="nlmeans=s=1.2:p=3:r=7"; q=86; mkdir -p target; out=target/dmg.webp; }
  ffmpeg -v error -y -f rawvideo -pix_fmt rgba -s "$size" -i "$tmp/$s.raw" -vf "$vf" "$tmp/$s.png"
  case "$s" in
    floor) # le fond sans boutons, dans le châssis complet
      ffmpeg -v error -y -i "$tmp/rack.png" -i "$tmp/floor.png" -filter_complex "[1]crop=2288:464:216:1252[c];[0][c]overlay=216:1252" "$tmp/out.png" ;;
    glow) # halo ajouté, puis lumière convertie en transparence : le CSS la teinte
      ffmpeg -v error -y -i "$tmp/glow.png" -filter_complex "[0]format=gbrp,split[a][b];[a]gblur=1.2,colorlevels=romax=0.85:gomax=0.85:bomax=0.85[a2];[b]gblur=16[b2];[a2][b2]blend=all_mode=screen" "$tmp/glow2.png"
      ffmpeg -v error -y -i "$tmp/glow2.png" -vf "format=gray,split[a][b];[a]lut=y=255[w];[w][b]alphamerge" -pix_fmt ya8 "$tmp/out.png" ;;
    *) cp "$tmp/$s.png" "$tmp/out.png" ;;
  esac
  cwebp -quiet -q $q -alpha_q 85 "$tmp/out.png" -o "$out"
  echo "$s $size"
done
