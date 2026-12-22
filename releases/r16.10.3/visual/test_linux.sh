#!/usr/bin/env bash
set -Eeuo pipefail
export LANG=C.UTF-8 LC_ALL=C.UTF-8
work="$RUNNER_TEMP/hu-visual"; mkdir -p "$work"
curl --fail --location --retry 3 'https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.2-dune-16051/GamesTech_HU_Professional_HUB_R16.10.2_DUNE_1.6.05.1_WINDOWS_LINUX.zip' -o "$work/base.zip"
echo '4e36dcfd1c28a3c14cc303171722768bb6e1f05ec40c3a63fb5772e656d21875  '"$work/base.zip"|sha256sum --check
unzip -q "$work/base.zip" '*/assets/*.png' -d "$work"
hub="$work/GamesTech_HU_Professional_HUB_R16.10.2_WINDOWS_LINUX"
# The publisher-supplied media is fetched into the disposable runner only; no artwork is committed or uploaded.
while IFS=$'\t' read -r key url expected; do
 curl --fail --location --retry 3 --max-time 40 "$url" -o "$work/$key.jpg"
 echo "$expected  $work/$key.jpg"|sha256sum --check
 convert "$work/$key.jpg" -strip -resize 1280x720 "$hub/assets/visual_$key.png"
 convert "$work/$key.jpg" -strip -resize 384x216 "$hub/assets/thumb_$key.png"
done <<'MEDIA'
elite	https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/359320/ss_1d3391a2f4ed9881012e76755c6ea984242ee538.1920x1080.jpg?t=1759842966	0589c765e9d52fbcd1745653abc93975f659529231d3ef203153971301fb3bb4
nomad	https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/2223980/b7b4a5a85b2e58cf6a854f56161e546f0646f4bf/ss_b7b4a5a85b2e58cf6a854f56161e546f0646f4bf.1920x1080.jpg?t=1793667805	64463ee56feec9982e48822657871709503049fff78e2543e822eee4c6083f36
beamng	https://shared.akamai.steamstatic.com/store_item_assets/steam/apps/284160/ss_e55bbb37fa7208d720d15e69c23c8d932283b4fe.1920x1080.jpg?t=1797333371	8aa9c890f1d7a13cb475271bb0003efcbab61c6027d70f5b0bb330ee3d729034
MEDIA
gcc -O2 -Wall -Wextra -D_FORTIFY_SOURCE=2 releases/r16.10.3/visual/native_ui.c -o "$hub/visual-hub" -lX11 -lpng
# All original good artwork remains exact; only target thumbnails are replaced in private test.
for id in dune subnautica2 starfield honeycomb tlc scrap myst4 myst5 aion2 mainseq 7dtd peripeteia; do
 for file in "$id.png" "thumb_$id.png"; do
  test "$(unzip -p "$work/base.zip" "*/assets/$file"|sha256sum|cut -d' ' -f1)" = "$(sha256sum "$hub/assets/$file"|cut -d' ' -f1)"
 done
done
mkdir -p "$work/home/.local/state/gamestech-hub-r1420/" "$work/fixture"
printf 'beamng\t%s\n' "$work/fixture" > "$work/home/.local/state/gamestech-hub-r1420/paths.tsv"
cat > "$hub/dispatch_linux.sh" <<'STUB'
#!/usr/bin/bash
echo '[INFO] synthetic visual test only'
if [[ "${GT_FAKE_FAIL:-0}" == 1 ]]; then echo '[HIBA] forced synthetic error' >&2; exit 7; fi
echo '[INFO] verified target hash fixture'; exit 0
STUB
chmod +x "$hub/dispatch_linux.sh"
export HOME="$work/home"
pid=''
stop(){ if [[ -n "$pid" ]];then kill "$pid" 2>/dev/null||true;wait "$pid" 2>/dev/null||true;pid='';fi; }
trap stop EXIT
trap 'echo "LINUX TEST FAILED at line $LINENO: $BASH_COMMAND"; xprop -id "${wid:-0}" GAMESTECH_HERO_KIND GAMESTECH_SELECTED_PROFILE GAMESTECH_UI_STATUS || true; cat "$work/launch.log" || true' ERR
launch(){
 local id=$1; "$hub/visual-hub" --select "$id" >"$work/launch.log" 2>&1 & pid=$!
 for i in {1..80};do wid=$(xdotool search --name 'GamesTech HU Professional' 2>/dev/null|head -1||true);if [[ -n "$wid" ]]&&xprop -id "$wid" GAMESTECH_SELECTED_PROFILE 2>/dev/null|grep -Fq "\"$id\"";then sleep .4;return;fi;sleep .1;done
 cat "$work/launch.log";exit 1
}
capture(){ import -window "$wid" "$work/current.png"; }
declare -A signatures=()
for id in dune honeycomb starfield subnautica2 tlc scrap myst4 myst5 7dtd peripeteia elite aion2 nomad mainseq beamng; do
 launch "$id"; capture; echo "Inspect $id $(identify -format '%wx%h' "$work/current.png")"; xprop -id "$wid" GAMESTECH_HERO_KIND; test "$(identify -format '%wx%h' "$work/current.png")" = 1536x1024
 case "$id" in beamng|elite|nomad)
  xprop -id "$wid" GAMESTECH_HERO_KIND|grep -Fq '"game-specific"'
  signature=$(convert "$work/current.png" -crop 650x350+825+150 +repage rgb:-|sha256sum|cut -d' ' -f1)
  echo "hero signature $signature"; [[ ! "${signatures[$signature]+x}" ]];signatures[$signature]=1
  dev=$(convert "$work/current.png" -crop 650x350+825+150 +repage -format '%[fx:standard_deviation]' info:)
  echo "hero deviation $dev"; awk -v x="$dev" 'BEGIN{exit !(x>0.02)}'
  echo "PASS Linux real game-specific native frame: $id; nonuniform hero; distinct hash"
  ;;
 *) xprop -id "$wid" GAMESTECH_HERO_KIND|grep -Fq '"baseline"';echo "PASS Linux baseline native profile: $id";;
 esac
 stop
done
mv "$hub/assets/visual_beamng.png" "$work/beamng-fallback.png"
launch beamng;capture;xprop -id "$wid" GAMESTECH_HERO_KIND|grep -Fq '"baseline"';echo "PASS Linux missing optional artwork preserves baseline";stop
mv "$work/beamng-fallback.png" "$hub/assets/visual_beamng.png"
# Real native resize/click and synthetic install success/error: no actual game data touched.
launch beamng
xdotool windowsize "$wid" 1320 720; sleep .4;capture
test "$(identify -format '%wx%h' "$work/current.png")" = 1320x720
pixel=$(convert "$work/current.png" -format '%[pixel:p{20,300}]' info:)
[[ "$pixel" == *'2,10,18'* ]];echo 'PASS Linux aspect-preserved side bar at wide resize'
xdotool mousemove --window "$wid" 162 526 click 1;sleep .3;capture
test "$(identify -format '%wx%h' "$work/current.png")" = 1320x720
xdotool key --window "$wid" Escape;sleep .3
xdotool windowsize "$wid" 1536 1024;sleep .3
xdotool mousemove --window "$wid" 470 709 click 1
for i in {1..70};do if xprop -id "$wid" GAMESTECH_UI_STATUS |grep -Fq 'Fordítás telepítve';then break;fi;sleep .15;done
xprop -id "$wid" GAMESTECH_UI_STATUS|grep -Fq '"Fordítás telepítve"'
grep -Fq '[INFO] verified target hash fixture' "$HOME/.local/state/gamestech-hub-r1420/latest.log"
echo 'PASS Linux installed exact single status and separate INFO log';stop
export GT_FAKE_FAIL=1;launch beamng;xdotool mousemove --window "$wid" 470 709 click 1
for i in {1..70};do if xprop -id "$wid" GAMESTECH_UI_STATUS|grep -Fq 'Hiba a művelet során';then break;fi;sleep .15;done
xprop -id "$wid" GAMESTECH_UI_STATUS|grep -Fq 'Hiba a művelet során'
grep -Fq '[HIBA]' "$HOME/.local/state/gamestech-hub-r1420/latest.log"
echo 'PASS Linux actual error is not install success';stop
