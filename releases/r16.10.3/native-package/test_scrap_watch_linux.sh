#!/bin/bash
set -Eeuo pipefail
export XDG_CONFIG_HOME="$(mktemp -d)" XDG_DATA_HOME="$(mktemp -d)"
unset GAMESTECH_SCRAP_NO_WATCH
base="$(mktemp -d)"
g="$base/Scrap Mechanic"; mkdir -p "$g/Data/Gui/Language/English" "$g/Data/Gui/Language/Polish"
printf 'KEY Sawbot\r\n' > "$g/Data/Gui/Language/English/InterfaceTags.txt"
printf 'foreign Polish' > "$g/Data/Gui/Language/Polish/InterfaceTags.txt"
id="$(printf %s "$(realpath "$g")" | sha256sum | cut -c1-16)"
unit="gamestech-scrap-hu-$id"
st="$XDG_STATE_HOME/gamestech-scrap-hu/$id"
trap '"$GT_HUB_ROOT/dispatch_linux.sh" restore scrap "$g" || true' EXIT
"$GT_HUB_ROOT/dispatch_linux.sh" install scrap "$g"
test -x "$st/runtime/gamestech-hu-native"
test -f "$XDG_CONFIG_HOME/systemd/user/$unit.timer"
grep -q 'gamestech-hu-native.*scrap.*auto' "$XDG_CONFIG_HOME/systemd/user/$unit.service"
! grep -Ei 'python|\.py' "$XDG_CONFIG_HOME/systemd/user/$unit.service"
"$st/runtime/gamestech-hu-native" scrap auto --game "$g" --component "$st/runtime"
grep -q 'Fűrészbot' "$g/Data/Gui/Language/English/InterfaceTags.txt"
test "$(cat "$g/Data/Gui/Language/Polish/InterfaceTags.txt")" = 'foreign Polish'
"$GT_HUB_ROOT/dispatch_linux.sh" restore scrap "$g"
grep -q 'Sawbot' "$g/Data/Gui/Language/English/InterfaceTags.txt"
test ! -e "$XDG_CONFIG_HOME/systemd/user/$unit.timer"
trap - EXIT
export GAMESTECH_SCRAP_NO_WATCH=1
echo 'PASS actual native Scrap runtime, generated user timer and auto worker, restore cleanup (systemd activation separately reported by backend)'
