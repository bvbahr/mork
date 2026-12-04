#!/bin/sh
# Runs the client in a window with the inventory and its HUD, in the script language the build is
# for (MORK_UI_HOST): `inventory.sh [client flags...]`
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
exec "$(client_of normal)" --script "ui/inventory.$script_ext" --hud "ui/hud.$script_ext" "$@"
