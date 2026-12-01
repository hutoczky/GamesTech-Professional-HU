#!/usr/bin/env bash
# GamesTech R16.1: verify and upload exact preview release asset.
set -Eeuo pipefail
REPO='hutoczky/GamesTech-Professional-HU'
TAG='gamestech-hu-r16.1-preview'
FILE='GamesTech_HU_PROFESSIONAL_UNIFIED_HUB_R16.1_DUNE_1.6_AUTODETECT_FIX_WINDOWS_LINUX.zip'
SIZE=193729555
SHA='b50e425a165089b27dccc31cc845a1e2ac324fafcaec3464ebc581e4bf0686ee'
ZIP="${1:-}"
if [[ -z "$ZIP" ]]; then
  for d in "$(xdg-user-dir DOWNLOAD 2>/dev/null || true)" "$HOME/Letöltések" "$HOME/Downloads"; do
    if [[ -n "$d" && -f "$d/$FILE" ]]; then ZIP="$d/$FILE"; break; fi
  done
fi
[[ -n "$ZIP" && -f "$ZIP" ]] || { echo 'HIBA: Az R16.1 ZIP nem található a Letöltések mappában.'; exit 2; }
[[ "$(basename -- "$ZIP")" == "$FILE" ]] || { echo "HIBA: Az eredeti fájlnév szükséges: $FILE"; exit 2; }
for cmd in gh stat sha256sum unzip; do command -v "$cmd" >/dev/null || { echo "HIBA: Hiányzó parancs: $cmd"; exit 3; }; done
[[ "$(stat -c %s -- "$ZIP")" == "$SIZE" ]] || { echo 'HIBA: Eltérő fájlméret.'; exit 4; }
printf '%s  %s\n' "$SHA" "$ZIP" | sha256sum -c -
unzip -tqq "$ZIP"
gh auth status --hostname github.com >/dev/null 2>&1 || gh auth login --hostname github.com --git-protocol https --web
release_id(){ gh api --paginate "repos/$REPO/releases?per_page=100" --jq '.[] | select(.tag_name == "gamestech-hu-r16.1-preview") | .id'; }
RID="$(release_id)"
if [[ -z "$RID" ]]; then
  gh release create "$TAG" --repo "$REPO" --target main --draft --prerelease --title 'GamesTech HU R16.1 – Dune 1.6 – automatikus felismerés – ELŐZETES' --notes '14 játékprofil; 104 Linux keresési teszt PASS. Dune 49 671/55 345 rekord; 5 674 még feldolgozandó. Natív Windows és játékbeli teszt még nincs.'
  RID="$(release_id)"
fi
[[ "$RID" =~ ^[0-9]+$ ]] || { echo 'HIBA: Egyértelmű release azonosító szükséges.'; exit 5; }
ASSET_SIZE="$(gh api "repos/$REPO/releases/$RID" --jq '.assets[]? | select(.name == "GamesTech_HU_PROFESSIONAL_UNIFIED_HUB_R16.1_DUNE_1.6_AUTODETECT_FIX_WINDOWS_LINUX.zip") | .size')"
if [[ -z "$ASSET_SIZE" ]]; then gh release upload "$TAG" "$ZIP" --repo "$REPO"; fi
REMOTE_SIZE="$(gh api "repos/$REPO/releases/$RID" --jq '.assets[]? | select(.name == "GamesTech_HU_PROFESSIONAL_UNIFIED_HUB_R16.1_DUNE_1.6_AUTODETECT_FIX_WINDOWS_LINUX.zip") | .size')"
REMOTE_DIGEST="$(gh api "repos/$REPO/releases/$RID" --jq '.assets[]? | select(.name == "GamesTech_HU_PROFESSIONAL_UNIFIED_HUB_R16.1_DUNE_1.6_AUTODETECT_FIX_WINDOWS_LINUX.zip") | (.digest // "")')"
[[ "$REMOTE_SIZE" == "$SIZE" ]] || { echo 'HIBA: A távoli méret eltér; nincs publikálás.'; exit 6; }
if [[ -n "$REMOTE_DIGEST" ]]; then
  [[ "$REMOTE_DIGEST" == "sha256:$SHA" ]] || { echo 'HIBA: A távoli SHA-256 eltér.'; exit 6; }
else
  TMP="$(mktemp -d)"; trap 'rm -rf -- "$TMP"' EXIT
  gh release download "$TAG" --repo "$REPO" --pattern "$FILE" --dir "$TMP"
  printf '%s  %s\n' "$SHA" "$TMP/$FILE" | sha256sum -c -
fi
gh release edit "$TAG" --repo "$REPO" --draft=false --prerelease --latest=false
echo 'A ZIP közzétéve előzetes kiadásként. A honlap és az önfrissítő aktiválásához indul a szerveroldali ellenőrzés.'
gh workflow run publish-r16-1-preview.yml --repo "$REPO" --ref main
echo "Release: https://github.com/$REPO/releases/tag/$TAG"
echo "Ellenőrzés: https://github.com/$REPO/actions/workflows/publish-r16-1-preview.yml"
