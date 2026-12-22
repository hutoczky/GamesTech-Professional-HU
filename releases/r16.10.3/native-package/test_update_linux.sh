#!/usr/bin/env bash
set -Eeuo pipefail
export GAMESTECH_UPDATE_HEALTH_PATH="$(mktemp -d)/health"
export GAMESTECH_UPDATE_HEALTH_TOKEN="$(printf 'a%.0s' {1..64})"
"$GT_HUB_ROOT/GamesTech_HU_Professional_Hub_V2.0.34_Linux" &
pid=$!
trap 'kill "$pid" 2>/dev/null || true; wait "$pid" 2>/dev/null || true' EXIT
for i in {1..100}; do test -f "$GAMESTECH_UPDATE_HEALTH_PATH" && break; sleep .1; done
test "$(cat "$GAMESTECH_UPDATE_HEALTH_PATH")" = "$(printf '%s\n%d' "$GAMESTECH_UPDATE_HEALTH_TOKEN" "$pid")"
wid="$(xdotool search --pid "$pid" --name 'GamesTech HU Professional' | head -1)"
test -n "$wid"
eval "$(xdotool getwindowgeometry --shell "$wid")"
cw="$WIDTH";ch="$HEIGHT"
if [ $((cw*1024)) -gt $((ch*1536)) ]; then cw=$((ch*1536/1024)); else ch=$((cw*1024/1536)); fi
ox=$(((WIDTH-cw)/2));oy=$(((HEIGHT-ch)/2))
xdotool mousemove --window "$wid" $((ox+1117*cw/1536)) $((oy+77*ch/1024)) click 1
log="$HOME/.local/state/gamestech-hub-r1420/latest.log"
if test "${GAMESTECH_RELEASE_MODE:-internal}" = production; then
  for i in {1..350}; do xprop -id "$wid" GAMESTECH_UI_STATUS | grep -Eq 'Friss.*hiba|Friss.*ellen' && break; sleep .1; done
  xprop -id "$wid" GAMESTECH_UI_STATUS | grep -Eq 'Friss.*hiba|Friss.*ellen'
  echo 'PASS actual production native update button remains responsive at pre-publication boundary'
else
  for i in {1..100}; do if test -f "$log" && grep -q 'frissítés tiltva' "$log"; then break; fi; sleep .1; done
  grep -q 'frissítés tiltva' "$log"
  echo 'PASS: actual Linux GUI paint health token, real Frissítés button, no config/key -> fail-closed, UI remains alive'
fi
kill -0 "$pid"

kill "$pid"; wait "$pid" || true
rm -f "$GAMESTECH_UPDATE_HEALTH_PATH"
"$GT_HUB_ROOT/KULON_TELEPITO/PlanetCrafter/START_LINUX.sh" &
pid=$!
for i in {1..100}; do test -f "$GAMESTECH_UPDATE_HEALTH_PATH" && break; sleep .1; done
test "$(cat "$GAMESTECH_UPDATE_HEALTH_PATH")" = "$(printf '%s\n%d' "$GAMESTECH_UPDATE_HEALTH_TOKEN" "$pid")"
wid="$(xdotool search --pid "$pid" --name 'The Planet Crafter' | head -1)"
test -n "$wid"; kill -0 "$pid"
echo 'PASS: standalone Planet Crafter native graphical package launcher and health token'
