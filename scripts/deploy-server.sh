#!/usr/bin/env bash
# Build a static (musl) `rts-server` and deploy it to the ochre-alert game server container.
#
# The server runs as the `gameserver` user from /home/gameserver/rts-server under the
# systemd unit `rts-server.service`. The binary is built for x86_64-unknown-linux-musl so it
# does not depend on the container's glibc (Debian 13 ships an older glibc than the dev box).
#
# Public traffic arrives through Tailscale Funnel, which terminates TLS on port 8443 and proxies
# to the server on 127.0.0.1:8080, so the server runs with --no-tls. The script also installs
# the systemd unit, keeping its ExecStart in step with the rts-server CLI.
#
# The previously deployed binary is kept as `rts-server.prev`. If the new binary fails to
# come up after the restart, the script restores the previous one automatically.
#
# Usage:
#   ./scripts/deploy-server.sh              # build, upload, restart, verify
#   ./scripts/deploy-server.sh --no-build   # deploy the existing musl build as-is
#   ./scripts/deploy-server.sh --rollback   # swap back to rts-server.prev and restart
#
# Environment overrides:
#   DEPLOY_HOST   container address          (default: 192.168.3.32)
#   DEPLOY_USER   account that owns binary   (default: gameserver)
#   DEPLOY_ADMIN  account allowed to restart (default: root)
set -euo pipefail

export PATH="${HOME}/.cargo/bin:${PATH}"

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET="x86_64-unknown-linux-musl"
BINARY="${ROOT_DIR}/target/${TARGET}/release/rts-server"

HOST="${DEPLOY_HOST:-192.168.3.32}"
USER_NAME="${DEPLOY_USER:-gameserver}"
ADMIN="${DEPLOY_ADMIN:-root}"
SERVICE="rts-server"
PORT=8080

# Flags for `rts-server serve` (the port is added separately). TLS is terminated by Tailscale
# Funnel (public https://ochre-alert.<tailnet>.ts.net:8443 -> http://127.0.0.1:8080), so the
# server itself runs plain ws:// via --no-tls. Pre-clap binaries ignore unknown arguments, so
# these also work if --rollback restores an older binary.
SERVE_FLAGS="--no-tls"
SERVE_ARGS="${SERVE_FLAGS} --port ${PORT}"

# The systemd unit is installed on every deploy so its ExecStart always matches the CLI of the
# binary being deployed.
UNIT_FILE="$(cat <<EOF
[Unit]
Description=Ochre Alert RTS game server
After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=${USER_NAME}
Group=${USER_NAME}
WorkingDirectory=/home/${USER_NAME}
ExecStart=/home/${USER_NAME}/rts-server serve ${SERVE_ARGS}
# the server shuts down gracefully on SIGINT (ctrl_c), not SIGTERM
KillSignal=SIGINT
TimeoutStopSec=15
Restart=on-failure
RestartSec=3

NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=full

[Install]
WantedBy=multi-user.target
EOF
)"

SSH_OPTS=(-o BatchMode=yes -o ConnectTimeout=10)
as_user()  { ssh "${SSH_OPTS[@]}" "${USER_NAME}@${HOST}" "$@"; }
as_admin() { ssh "${SSH_OPTS[@]}" "${ADMIN}@${HOST}" "$@"; }
log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

BUILD=1
ROLLBACK=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-build) BUILD=0 ;;
    --rollback) ROLLBACK=1 ;;
    -h|--help) sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown argument: $1 (see --help)" ;;
  esac
  shift
done

# Restart the service and confirm it is active and listening on the game port.
restart_and_check() {
  as_admin "systemctl restart ${SERVICE}"
  for _ in $(seq 1 10); do
    if as_admin "systemctl is-active --quiet ${SERVICE} && ss -ltn 'sport = :${PORT}' | grep -q LISTEN"; then
      return 0
    fi
    sleep 1
  done
  return 1
}

show_status() {
  as_admin "journalctl -u ${SERVICE} --no-pager -n 5 -o cat" || true
}

# Install the unit file only if it differs from what is on the host.
install_unit() {
  local path="/etc/systemd/system/${SERVICE}.service"
  if printf '%s\n' "${UNIT_FILE}" | as_admin "cmp -s - ${path}"; then
    return 0
  fi
  log "Updating ${path}"
  printf '%s\n' "${UNIT_FILE}" | as_admin "cat > ${path} && systemctl daemon-reload && systemctl enable --quiet ${SERVICE}"
}

if [[ ${ROLLBACK} -eq 1 ]]; then
  as_user 'test -x rts-server.prev' || die "no rts-server.prev on ${HOST} to roll back to"
  log "Rolling back to rts-server.prev on ${HOST}"
  as_user 'mv rts-server rts-server.bad && mv rts-server.prev rts-server && mv rts-server.bad rts-server.prev'
  install_unit
  restart_and_check || { show_status; die "service did not come up after rollback"; }
  show_status
  log "Rollback complete (the replaced binary is now rts-server.prev)"
  exit 0
fi

if [[ ${BUILD} -eq 1 ]]; then
  rustup target list --installed | grep -qx "${TARGET}" || {
    log "Adding Rust target ${TARGET}"
    rustup target add "${TARGET}"
  }
  log "Building rts-server (${TARGET}, release)"
  (cd "${ROOT_DIR}" && cargo build --release -p rts-server --target "${TARGET}")
fi

[[ -x "${BINARY}" ]] || die "binary not found: ${BINARY} (run without --no-build)"
file "${BINARY}" | grep -q 'static' || die "${BINARY} is not statically linked"

REV="$(git -C "${ROOT_DIR}" rev-parse --short HEAD 2>/dev/null || echo unknown)"
if [[ -n "$(git -C "${ROOT_DIR}" status --porcelain --untracked-files=no 2>/dev/null)" ]]; then
  REV="${REV}-dirty"
fi

log "Uploading ${REV} to ${USER_NAME}@${HOST}"
scp -q "${SSH_OPTS[@]}" "${BINARY}" "${USER_NAME}@${HOST}:rts-server.new"
as_user 'chmod 755 rts-server.new && ./rts-server.new --version && ./rts-server.new benchmark --ticks 5 --units 50 >/dev/null' \
  || { as_user 'rm -f rts-server.new' || true; die "uploaded binary failed its smoke test; the running server was not touched"; }

# Start the new binary with the exact unit arguments on a spare port. If it is still running
# after a few seconds, the arguments were accepted (timeout exits 124).
log "Checking that the new binary accepts: serve ${SERVE_ARGS}"
PREFLIGHT_PORT=18080
rc=0
PREFLIGHT_CMD="timeout 3 ./rts-server.new serve ${SERVE_FLAGS} --bind 127.0.0.1 --port ${PREFLIGHT_PORT}"
as_user "${PREFLIGHT_CMD}" >/dev/null 2>&1 || rc=$?
if [[ ${rc} -ne 124 ]]; then
  as_user "${PREFLIGHT_CMD}" 2>&1 | head -5 >&2 || true
  as_user 'rm -f rts-server.new' || true
  die "new binary exited (status ${rc}) with the service arguments; update SERVE_FLAGS. The running server was not touched"
fi

install_unit

log "Swapping binaries (previous kept as rts-server.prev)"
as_user "if [ -e rts-server ]; then cp -p rts-server rts-server.prev; fi
         mv rts-server.new rts-server
         echo '${REV} $(date -u +%Y-%m-%dT%H:%M:%SZ)' > rts-server.version"

log "Restarting ${SERVICE}"
if restart_and_check; then
  show_status
  log "Deployed ${REV} to ${HOST}"
else
  show_status
  if as_user 'test -x rts-server.prev'; then
    log "New binary did not come up; restoring rts-server.prev"
    as_user 'mv rts-server rts-server.failed && cp -p rts-server.prev rts-server'
    restart_and_check || die "rollback also failed; check 'journalctl -u ${SERVICE}' on ${HOST}"
    die "deploy failed and was rolled back (bad binary kept as rts-server.failed)"
  fi
  die "deploy failed and there is no previous binary to restore"
fi
