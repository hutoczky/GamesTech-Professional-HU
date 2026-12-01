#!/usr/bin/env bash
# GamesTech HU / Dune: Awakening 1.6.0.0 – olvasási audit Bazzite és Linux számára.
# Nem telepít fordítást, nem ír át játékállományokat, nem igényel Pythont.
set -Eeuo pipefail

APPID=1172710
OUT="$HOME/Letöltések"
[[ -d "$HOME/Downloads" && ! -d "$OUT" ]] && OUT="$HOME/Downloads"
mkdir -p "$OUT"
TMP="$(mktemp -d)"
trap 'rm -rf -- "$TMP"' EXIT
printf 'Fajl\tBajt\n' > "$TMP/archivumok.tsv"
printf 'Fajl\tBajt\n' > "$TMP/nyelvi_fajlok.tsv"
: > "$TMP/jelentes.txt"
mkdir -p "$TMP/loose_locres"
declare -a manifestek=()
declare -A latott=()
library_roots=(
 "$HOME/.local/share/Steam/steamapps"
 "$HOME/.steam/steam/steamapps"
 "$HOME/.var/app/com.valvesoftware.Steam/.local/share/Steam/steamapps"
 "$HOME/.var/app/com.valvesoftware.Steam/data/Steam/steamapps"
)
for p in /var/mnt/*/SteamLibrary/steamapps /run/media/"$(id -un)"/*/SteamLibrary/steamapps; do
  [[ -d "$p" ]] && library_roots+=("$p")
done

# Steam libraryfolders.vdf könyvtárbejegyzéseinek beolvasása.
for steamapps in "${library_roots[@]}"; do
  vdf="$steamapps/libraryfolders.vdf"
  [[ -f "$vdf" ]] || continue
  while IFS= read -r line; do
    [[ -n "$line" ]] && library_roots+=("$line/steamapps")
  done < <(sed -nE 's/.*"path"[[:space:]]*"([^"]+)".*/\1/p' "$vdf")
done
[[ -n "${GAMESTECH_DUNE_MANIFEST:-}" ]] && manifestek+=("$GAMESTECH_DUNE_MANIFEST")
for steamapps in "${library_roots[@]}"; do
  [[ -f "$steamapps/appmanifest_${APPID}.acf" ]] && manifestek+=("$steamapps/appmanifest_${APPID}.acf")
done

found=0
for manifest in "${manifestek[@]}"; do
  [[ -f "$manifest" ]] || continue
  [[ -n "${latott[$manifest]:-}" ]] && continue
  latott[$manifest]=1
  found=$((found+1))
  installdir="$(sed -nE 's/^[[:space:]]*"installdir"[[:space:]]*"([^"]+)".*/\1/p' "$manifest" | head -n 1)"
  buildid="$(sed -nE 's/^[[:space:]]*"buildid"[[:space:]]*"([^"]+)".*/\1/p' "$manifest" | head -n 1)"
  echo "Steam manifest: $manifest" >> "$TMP/jelentes.txt"
  echo "Steam buildid: $buildid (nem azonos a játék verziószámával)" >> "$TMP/jelentes.txt"
  if [[ -z "$installdir" || "$installdir" == *'/'* ]]; then
    echo "HIBA: érvénytelen játékmappa" >> "$TMP/jelentes.txt"
    continue
  fi
  game="$(dirname "$manifest")/common/$installdir"
  echo "Játékmappa: $game" >> "$TMP/jelentes.txt"
  pakdir="$game/DuneSandbox/Content/Paks"
  if [[ ! -d "$pakdir" ]]; then
    echo "HIBA: DuneSandbox/Content/Paks nem található" >> "$TMP/jelentes.txt"
    continue
  fi
  while IFS= read -r -d '' p; do
    printf '%s\t%s\n' "${p#"$game"/}" "$(stat -c %s -- "$p")" >> "$TMP/archivumok.tsv"
  done < <(find "$pakdir" -maxdepth 2 -type f \( -iname '*.pak' -o -iname '*.utoc' -o -iname '*.ucas' \) -print0)
  n=0
  while IFS= read -r -d '' p; do
    n=$((n+1))
    printf '%s\t%s\n' "${p#"$game"/}" "$(stat -c %s -- "$p")" >> "$TMP/nyelvi_fajlok.tsv"
    if (( n <= 50 )); then cp -- "$p" "$TMP/loose_locres/$(printf '%03d' "$n")_$(basename "$p")"; fi
  done < <(find "$game" -maxdepth 9 -type f \( -iname '*.locres' -o -iname '*.locmeta' -o -iname '*.po' \) -size -9M -print0)
  echo "Különálló, kis méretű lokalizációs fájlok: $n" >> "$TMP/jelentes.txt"
  [[ $n == 0 ]] && echo "PAK/IoStore kicsomagolás nélkül az új szövegek nem ellenőrizhetők." >> "$TMP/jelentes.txt"
done
[[ $found == 0 ]] && echo "Nem található appmanifest_1172710.acf. Egyedi telepítéshez GAMESTECH_DUNE_MANIFEST változó használható." >> "$TMP/jelentes.txt"

printf 'A vizsgálat nem módosítja a játékot. A friss 1.6.0.0 nyelvi kulcsok összevetése a magyarítás frissítésének előfeltétele.\n' > "$TMP/OLVASS_EL.txt"
DEST="$OUT/GamesTech_Dune_Awakening_1.6_AUDIT_$(date +%Y%m%d-%H%M%S).zip"
(cd "$TMP" && zip -qr "$DEST" .)
unzip -tqq "$DEST"
printf 'AUDIT KÉSZ: %s\nSteam találatok: %s\n' "$DEST" "$found"
