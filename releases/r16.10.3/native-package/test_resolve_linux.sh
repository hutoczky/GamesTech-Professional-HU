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
