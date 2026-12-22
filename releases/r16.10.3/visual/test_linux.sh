#!/usr/bin/env bash
set -Eeuo pipefail
export LANG=C.UTF-8 LC_ALL=C.UTF-8
work="$RUNNER_TEMP/hu-visual"; mkdir -p "$work"
curl --fail --location --retry 3 'https://github.com/hutoczky/GamesTech-Professional-HU/releases/download/gamestech-hu-r16.10.2-dune-16051/GamesTech_HU_Professional_HUB_R16.10.2_DUNE_1.6.05.1_WINDOWS_LINUX.zip' -o "$work/base.zip"
echo '4e36dcfd1c28a3c14cc303171722768bb6e1f05ec40c3a63fb5772e656d21875  '"$work/base.zip"|sha256sum --check
unzip -q "$work/base.zip" '*/assets/*.png' -d "$work"
hub="$work/GamesTech_HU_Professional_HUB_R16.10.2_WINDOWS_LINUX"
# Exact user-approved original illustration assets; no network media fetch.
while IFS=gcc -O2 -Wall -Wextra -D_FORTIFY_SOURCE=2 releases/r16.10.3/visual/native_ui.c -o "$hub/visual-hub" -lX11 -lpng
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
\t' read -r name expected; do
 src="releases/r16.10.3/visual/original-art/$name"
 echo "$expected  $src"|sha256sum --check
 cp "$src" "$hub/assets/$name"
done <<'MEDIA'
thumb_beamng.png	e5580be14517f9d861c7c8190e10286d9416784f75aa7756d3e84df93c025ed5
thumb_elite.png	9c041cb58c08e1794d5618e5c7896b609869b53fc3f7fdc6b4c899bb4e36ddc2
thumb_nomad.png	2e156cb6524fb6b924a268b2041b44fb2453f0a92f68558a3e415b3a009f2298
visual_beamng.png	f49b18b0884d54f1d38425a09e4029e5187c085c92094d7b53a93218466d9a88
visual_elite.png	d953b7b3e00b638a08fcbf93dc142f2318e47dfc7123aa48fedb6ba1b6402ed5
visual_nomad.png	efde371bcbabd3d7d94f88ea649ba357adc7f47216f8e1b7f08c78828e64823c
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
