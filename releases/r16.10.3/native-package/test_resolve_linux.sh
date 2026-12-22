#!/bin/bash
set -Eeuo pipefail
base="$(mktemp -d)"
trap 'rm -rf "$base"' EXIT
file(){ mkdir -p "$(dirname "$1")"; printf fixture > "$1"; }
for id in dune honeycomb starfield subnautica2 tlc scrap myst4 myst5 7dtd peripeteia elite aion2 nomad mainseq beamng; do
 g="$base/$id fixture"; mkdir -p "$g"; pick="$g"
 case "$id" in
 dune) file "$g/DuneSandbox/Content/Paks/pakchunk0-Windows.pak";;
 honeycomb) mkdir -p "$g/Honeycomb/Content/Paks";;
 starfield) file "$g/Starfield.exe"; mkdir -p "$g/Data";;
 subnautica2) mkdir -p "$g/Subnautica2/Content/Paks";;
 tlc) mkdir -p "$g/Voyage/Content/Paks";;
 scrap) mkdir -p "$g/Data/Gui/Language/English";;
 myst4) file "$g/data/english/data.m4b";;
 myst5) mkdir -p "$g/dat"; file "$g/MystV.exe";;
 7dtd) file "$g/7DaysToDie.exe";;
 peripeteia) file "$g/Peripeteia.exe";;
 elite) mkdir -p "$g/Products"; file "$g/EDLaunch.exe";;
 aion2) mkdir -p "$g/Aion2/Content";;
 nomad) file "$g/Nomad Drive.exe"; mkdir -p "$g/Nomad Drive_Data";;
 mainseq) pick="$g/Windows/MainSequence/Content/Paks"; file "$pick/pakchunk0-Windows.pak"; file "$pick/pakchunk0-Windows.utoc";;
 beamng) mkdir -p "$g/content"; file "$g/locales/translations/en-US/main.translation.json";;
 esac
 actual="$("$GT_HUB_ROOT/dispatch_linux.sh" --resolve "$id" "$pick")"
 test "$actual" = "$(realpath "$g")"
 echo "PASS Linux exact package resolver $id"
done
! "$GT_HUB_ROOT/dispatch_linux.sh" install aion2 "$base/aion2 fixture"

g="$base/beamng fixture";u="$base/beamng-user";mkdir -p "$u"
printf '{"ui.career.tutorial.popup.button.previous":"Previous","fixture.unknown":"Unknown"}' > "$g/locales/translations/en-US/careerTutorial.translations.json"
printf '{"fixture.main":"Original"}' > "$g/locales/translations/en-US/main.translation.json"
orig="$(sha256sum "$g/locales/translations/en-US/careerTutorial.translations.json" | cut -d' ' -f1)"
export GAMESTECH_BEAMNG_USERFOLDER="$u"
"$GT_HUB_ROOT/dispatch_linux.sh" install beamng "$g"
grep -q 'Előző' "$u/locales/translations/en-US/careerTutorial.translations.json"
grep -q 'Unknown' "$u/locales/translations/en-US/careerTutorial.translations.json"
test "$(sha256sum "$g/locales/translations/en-US/careerTutorial.translations.json" | cut -d' ' -f1)" = "$orig"
"$GT_HUB_ROOT/dispatch_linux.sh" restore beamng "$g"
test ! -e "$u/locales/translations/en-US/careerTutorial.translations.json"
echo 'PASS unchanged native BeamNG actual user-folder overlay and exact original restore'
