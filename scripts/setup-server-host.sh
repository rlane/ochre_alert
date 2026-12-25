#!/usr/bin/env bash
# Installs or updates the router and the agent on the game server host. The agent (see
# deploy/host/agent.py) then starts and stops the game servers themselves. A change of the router's
# configuration disconnects players for a moment; their clients reconnect.
#
# Everything runs as user services of `gameserver`. Once per host, root has to run:
#
#   systemctl mask nginx                             # we only need the program
#   apt install --no-install-recommends nginx
#   loginctl enable-linger gameserver                # start at boot, without a login
#   tailscale funnel --bg --https=8443 http://127.0.0.1:8090
#
# Usage: ./scripts/setup-server-host.sh
#   DEPLOY_HOST  login on the host  (default: gameserver@ochre-alert)
set -euo pipefail

SOURCE="$(cd "$(dirname "${BASH_SOURCE[0]}")/../deploy/host" && pwd)"
HOST="${DEPLOY_HOST:-gameserver@ochre-alert}"

tar -C "${SOURCE}" -cf - agent.py nginx.conf ochre-router.service rts-server@.service \
  ochre-agent.service ochre-agent.timer |
  ssh -o BatchMode=yes -o ConnectTimeout=10 "${HOST}" '
    set -eu
    export XDG_RUNTIME_DIR="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}"
    new=$(mktemp -d)
    trap "rm -rf $new" EXIT
    tar -C "$new" -xf -
    sed -i "s|@RUN@|$XDG_RUNTIME_DIR/ochre|g" "$new/nginx.conf"
    mkdir -p ~/ochre ~/.config/systemd/user "$XDG_RUNTIME_DIR/ochre"
    /usr/sbin/nginx -t -q -e stderr -c "$new/nginx.conf"

    router_changed=0
    cmp -s "$new/nginx.conf" ~/ochre/nginx.conf || router_changed=1
    cmp -s "$new/ochre-router.service" ~/.config/systemd/user/ochre-router.service || router_changed=1
    mv "$new"/agent.py "$new"/nginx.conf ~/ochre/
    mv "$new"/*.service "$new"/*.timer ~/.config/systemd/user/
    systemctl --user daemon-reload
    systemctl --user enable --quiet ochre-router.service ochre-agent.timer
    if [ "$router_changed" = 1 ]; then
      systemctl --user restart ochre-router.service
    else
      systemctl --user start ochre-router.service
    fi
    systemctl --user restart ochre-agent.timer
    sleep 2
    systemctl --user --no-pager --lines=5 status ochre-router.service ochre-agent.timer
  '
