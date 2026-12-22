#!/usr/bin/env bash
# Native HUB route; never consult/bundle a Python interpreter.
set -Eeuo pipefail
ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)"
NATIVE="$ROOT/gamestech-hu-native"
DETECT="$ROOT/gamestech_detect_linux.sh"
fail(){ printf '[HIBA] %s\n' "$*" >&2; exit 2; }
[[ -x "$NATIVE" ]] || fail 'Hiányzik az ellenőrzött natív Rust motor.'
case "${1:-}" in
  --detect) [[ $# == 2 ]] || fail 'Hiányzó játékazonosító';exec timeout --kill-after=2s 30s bash "$DETECT" "$2";;
  --resolve) [[ $# == 3 ]] || fail 'Hiányzó játékazonosító/mappa';exec timeout --kill-after=2s 30s bash "$DETECT" "$2" --resolve "$3";;
  --validate) [[ $# == 3 ]] || fail 'Hiányzó játékazonosító/mappa';timeout --kill-after=2s 30s bash "$DETECT" "$2" --resolve "$3" >/dev/null;;
  --audit|--self-test) exec "$NATIVE" hub-audit --root "$ROOT";;
  --audit-cache) fail 'A natív kiadás nem tart fenn régi mutálható fordító-cache mappát.';;
esac
[[ $# == 3 ]] || fail 'Használat: dispatch_linux.sh install|diagnostics|restore ID GAME'
ACTION="$1";ID="$2";SELECTED="$3"
[[ "$ACTION" =~ ^(install|diagnostics|restore)$ ]] || fail 'Ismeretlen művelet'
[[ "$ID" != aion2 ]] || fail 'AION 2 biztonsági zárolás; nincs telepítés.'
GAME="$(timeout --kill-after=2s 30s bash "$DETECT" "$ID" --resolve "$SELECTED")" || fail 'Nem található egyértelmű játékmappa'
exec "$NATIVE" hub-action --root "$ROOT" --id "$ID" --game "$GAME" --action "$ACTION"
