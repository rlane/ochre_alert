#!/usr/bin/env bash
# Check and install all build, test, and runtime dependencies for Ochre Alert on Ubuntu (22.04 / 24.04+).
#
# Usage:
#   ./scripts/setup-ubuntu.sh              # Check and install any missing dependencies (idempotent)
#   ./scripts/setup-ubuntu.sh --check      # Read-only dependency check (exit 0 if ready, 1 if missing)
#   ./scripts/setup-ubuntu.sh --skip-npm   # Install system/Rust/WASM/Node deps without running npm install in web/
#   ./scripts/setup-ubuntu.sh --help       # Show this help message

set -euo pipefail

export PATH="${HOME}/.cargo/bin:${PATH}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
WEB_DIR="${ROOT_DIR}/web"

MIN_NODE_MAJOR=20
WASM_TARGET="wasm32-unknown-unknown"
# The exact version that the repository uses.
RUST_VERSION="$(sed -n 's/^channel = "\(.*\)"/\1/p' "${ROOT_DIR}/rust-toolchain.toml")"
NIGHTLY="$(cat "${ROOT_DIR}/scripts/nightly-version")"

MODE="install"
RUN_NPM_INSTALL=1

usage() {
  cat <<'EOF'
Ochre Alert — Ubuntu Dependency Checker & Installer

Usage:
  ./scripts/setup-ubuntu.sh [OPTIONS]

Options:
  --check       Read-only check: prints [OK] / [MISSING] status for every dependency
                and exits 0 if all required tools are installed (non-zero otherwise).
  --with-npm    Run `npm ci` / `npm install` in web/ during install mode (default).
  --skip-npm    Skip installing web/npm packages during install mode.
  -y, --yes     Non-interactive install mode (default for apt/rustup).
  -h, --help    Show this help message and exit.

Dependencies managed:
  - System (APT): curl, git, ca-certificates, build-essential, libssl-dev,
                  pkg-config (or pkgconf), gnupg
  - Rust (rustup):
      * the Rust version in rust-toolchain.toml + rustfmt, clippy, wasm32-unknown-unknown
      * the nightly Rust in scripts/nightly-version + rust-src, wasm32-unknown-unknown (SharedArrayBuffer WASM atomics)
  - WASM packager: wasm-pack
  - Frontend: Node.js (>= 20 LTS), npm, and web/node_modules
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --check)
      MODE="check"
      shift
      ;;
    --with-npm)
      RUN_NPM_INSTALL=1
      shift
      ;;
    --skip-npm)
      RUN_NPM_INSTALL=0
      shift
      ;;
    -y|--yes)
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Error: unknown option '$1'" >&2
      echo "Run '$0 --help' for usage." >&2
      exit 2
      ;;
  esac
done

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

run_as_root() {
  if [[ "${EUID}" -eq 0 ]]; then
    "$@"
  elif command -v sudo >/dev/null 2>&1; then
    sudo "$@"
  else
    echo "Error: root privileges are required to run: $*" >&2
    echo "Please install sudo or re-run this script as root." >&2
    exit 1
  fi
}

apt_pkg_installed() {
  local pkg="$1"
  command -v dpkg-query >/dev/null 2>&1 || return 1
  local status
  status="$(dpkg-query -W -f='${Status}' "${pkg}" 2>/dev/null || true)"
  [[ "${status}" == "install ok installed" ]]
}

has_pkg_config() {
  command -v pkg-config >/dev/null 2>&1 \
    || command -v pkgconf >/dev/null 2>&1 \
    || apt_pkg_installed pkg-config \
    || apt_pkg_installed pkgconf
}

node_major_version() {
  if ! command -v node >/dev/null 2>&1; then
    echo "0"
    return
  fi
  local ver major
  ver="$(node --version 2>/dev/null || true)"
  ver="${ver#v}"
  major="${ver%%.*}"
  if [[ "${major}" =~ ^[0-9]+$ ]]; then
    echo "${major}"
  else
    echo "0"
  fi
}

rustup_has_toolchain() {
  local channel="$1"
  command -v rustup >/dev/null 2>&1 || return 1
  rustup toolchain list 2>/dev/null | grep -Eq "^${channel}(-|[[:space:]]|$)"
}

rustup_has_target() {
  local channel="$1"
  local target="$2"
  rustup_has_toolchain "${channel}" || return 1
  rustup target list --toolchain "${channel}" --installed 2>/dev/null | grep -Fxq "${target}"
}

rustup_has_component() {
  local channel="$1"
  local component="$2"
  rustup_has_toolchain "${channel}" || return 1
  rustup component list --toolchain "${channel}" --installed 2>/dev/null | grep -Eq "^${component}(-|$)"
}

MISSING_COUNT=0

report_ok() {
  local label="$1"
  local detail="$2"
  printf '  [OK]      %-34s %s\n' "${label}" "${detail}"
}

report_missing() {
  local label="$1"
  local detail="$2"
  printf '  [MISSING] %-34s %s\n' "${label}" "${detail}"
  MISSING_COUNT=$((MISSING_COUNT + 1))
}

report_info() {
  local label="$1"
  local detail="$2"
  printf '  [INFO]    %-34s %s\n' "${label}" "${detail}"
}

# ---------------------------------------------------------------------------
# Dependency Check Routine
# ---------------------------------------------------------------------------

check_all() {
  MISSING_COUNT=0

  local os_name="Unknown Linux"
  if [[ -r /etc/os-release ]]; then
    # shellcheck disable=SC1091
    os_name="$(. /etc/os-release && printf '%s' "${PRETTY_NAME:-${NAME:-Linux}}")"
  fi

  echo "Ochre Alert — Dependency Check (${os_name})"
  echo "------------------------------------------------------------------------"

  # 1. System packages
  echo "System packages:"
  local required_pkgs=(curl git ca-certificates build-essential libssl-dev)
  local pkg
  for pkg in "${required_pkgs[@]}"; do
    if apt_pkg_installed "${pkg}"; then
      local ver
      ver="$(dpkg-query -W -f='${Version}' "${pkg}" 2>/dev/null || echo "installed")"
      report_ok "apt:${pkg}" "${ver}"
    else
      report_missing "apt:${pkg}" "required system package"
    fi
  done

  if has_pkg_config; then
    local pc_ver
    pc_ver="$(pkg-config --version 2>/dev/null || pkgconf --version 2>/dev/null || echo "installed")"
    report_ok "pkg-config" "${pc_ver}"
  else
    report_info "pkg-config (optional)" "not installed (bundled zstd-sys uses cc; installed in setup mode)"
  fi

  # 2. Rust via rustup
  echo ""
  echo "Rust toolchain (rust-toolchain.toml + scripts/build-wasm.sh):"
  if command -v rustup >/dev/null 2>&1; then
    report_ok "rustup" "$(rustup --version 2>/dev/null | head -n1)"
  else
    report_missing "rustup" "install via https://rustup.rs"
  fi

  if rustup_has_toolchain "${RUST_VERSION}"; then
    report_ok "rustup toolchain: ${RUST_VERSION}" "$(rustup run "${RUST_VERSION}" rustc --version 2>/dev/null || echo "installed")"
  else
    report_missing "rustup toolchain: ${RUST_VERSION}" "required by rust-toolchain.toml"
  fi

  if rustup_has_component "${RUST_VERSION}" "rustfmt"; then
    report_ok "${RUST_VERSION} component: rustfmt" "$(rustup run "${RUST_VERSION}" rustfmt --version 2>/dev/null | head -n1 || echo "installed")"
  else
    report_missing "${RUST_VERSION} component: rustfmt" "required by rust-toolchain.toml"
  fi

  if rustup_has_component "${RUST_VERSION}" "clippy"; then
    report_ok "${RUST_VERSION} component: clippy" "$(rustup run "${RUST_VERSION}" cargo clippy --version 2>/dev/null | head -n1 || echo "installed")"
  else
    report_missing "${RUST_VERSION} component: clippy" "required by rust-toolchain.toml"
  fi

  if rustup_has_target "${RUST_VERSION}" "${WASM_TARGET}"; then
    report_ok "${RUST_VERSION} target: ${WASM_TARGET}" "installed"
  else
    report_missing "${RUST_VERSION} target: ${WASM_TARGET}" "required for single-thread WASM"
  fi

  if rustup_has_toolchain "${NIGHTLY}"; then
    report_ok "rustup toolchain: ${NIGHTLY}" "$(rustup run "${NIGHTLY}" rustc --version 2>/dev/null || echo "installed")"
  else
    report_missing "rustup toolchain: ${NIGHTLY}" "required for SharedArrayBuffer WASM atomics"
  fi

  if rustup_has_component "${NIGHTLY}" "rust-src"; then
    report_ok "${NIGHTLY} component: rust-src" "installed"
  else
    report_missing "${NIGHTLY} component: rust-src" "required for -Z build-std=panic_abort,std"
  fi

  if rustup_has_target "${NIGHTLY}" "${WASM_TARGET}"; then
    report_ok "${NIGHTLY} target: ${WASM_TARGET}" "installed"
  else
    report_missing "${NIGHTLY} target: ${WASM_TARGET}" "required for multi-threaded WASM build"
  fi

  # 3. wasm-pack
  echo ""
  echo "WASM packaging:"
  if command -v wasm-pack >/dev/null 2>&1; then
    report_ok "wasm-pack" "$(wasm-pack --version 2>/dev/null | head -n1)"
  else
    report_missing "wasm-pack" "required by scripts/build-wasm.sh"
  fi

  # 4. Node.js & npm
  echo ""
  echo "Frontend toolchain (web/):"
  local n_major
  n_major="$(node_major_version)"
  if [[ "${n_major}" -ge "${MIN_NODE_MAJOR}" ]]; then
    report_ok "node (>= ${MIN_NODE_MAJOR})" "$(node --version)"
  elif command -v node >/dev/null 2>&1; then
    report_missing "node (>= ${MIN_NODE_MAJOR})" "found $(node --version), need v${MIN_NODE_MAJOR}+ LTS"
  else
    report_missing "node (>= ${MIN_NODE_MAJOR})" "not installed"
  fi

  if command -v npm >/dev/null 2>&1; then
    report_ok "npm" "v$(npm --version)"
  else
    report_missing "npm" "not installed"
  fi

  if [[ "${RUN_NPM_INSTALL}" -eq 0 ]]; then
    report_info "web/node_modules" "skipped (--skip-npm)"
  elif [[ -d "${WEB_DIR}/node_modules/three" && -d "${WEB_DIR}/node_modules/vite" ]]; then
    report_ok "web/node_modules" "installed"
  else
    report_missing "web/node_modules" "run 'cd web && npm ci'"
  fi

  echo "------------------------------------------------------------------------"
  if [[ "${MISSING_COUNT}" -eq 0 ]]; then
    echo "Result: ALL REQUIRED DEPENDENCIES ARE INSTALLED."
    return 0
  else
    echo "Result: ${MISSING_COUNT} REQUIRED DEPENDENCY ITEM(S) MISSING."
    echo "Run './scripts/setup-ubuntu.sh' to install them automatically."
    return 1
  fi
}

# ---------------------------------------------------------------------------
# Idempotent Ubuntu Install Routine
# ---------------------------------------------------------------------------

install_apt_deps() {
  if ! command -v apt-get >/dev/null 2>&1; then
    echo "Error: apt-get not found. This installer targets Ubuntu / Debian systems." >&2
    exit 1
  fi

  local desired=(curl git ca-certificates build-essential libssl-dev gnupg)
  if ! has_pkg_config; then
    desired+=(pkg-config)
  fi

  local to_install=()
  local pkg
  for pkg in "${desired[@]}"; do
    if ! apt_pkg_installed "${pkg}"; then
      to_install+=("${pkg}")
    fi
  done

  if [[ "${#to_install[@]}" -gt 0 ]]; then
    echo "[setup-ubuntu] Installing APT packages: ${to_install[*]}"
    run_as_root apt-get update -qq
    run_as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${to_install[@]}"
  else
    echo "[setup-ubuntu] APT system packages already satisfied."
  fi
}

install_rust_toolchains() {
  if ! command -v rustup >/dev/null 2>&1; then
    echo "[setup-ubuntu] Installing rustup + Rust ${RUST_VERSION}..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
      | sh -s -- -y --default-toolchain "${RUST_VERSION}" --component rustfmt,clippy --target "${WASM_TARGET}"
    export PATH="${HOME}/.cargo/bin:${PATH}"
  fi

  if ! rustup_has_toolchain "${RUST_VERSION}"; then
    echo "[setup-ubuntu] Installing Rust ${RUST_VERSION}..."
    rustup toolchain install "${RUST_VERSION}" --component rustfmt,clippy --target "${WASM_TARGET}"
  else
    if ! rustup_has_component "${RUST_VERSION}" "rustfmt"; then
      rustup component add rustfmt --toolchain "${RUST_VERSION}"
    fi
    if ! rustup_has_component "${RUST_VERSION}" "clippy"; then
      rustup component add clippy --toolchain "${RUST_VERSION}"
    fi
    if ! rustup_has_target "${RUST_VERSION}" "${WASM_TARGET}"; then
      rustup target add "${WASM_TARGET}" --toolchain "${RUST_VERSION}"
    fi
  fi

  if ! rustup_has_toolchain "${NIGHTLY}"; then
    echo "[setup-ubuntu] Installing Rust ${NIGHTLY} (+ rust-src, ${WASM_TARGET})..."
    rustup toolchain install "${NIGHTLY}" --profile minimal --component rust-src --target "${WASM_TARGET}"
  else
    if ! rustup_has_component "${NIGHTLY}" "rust-src"; then
      rustup component add rust-src --toolchain "${NIGHTLY}"
    fi
    if ! rustup_has_target "${NIGHTLY}" "${WASM_TARGET}"; then
      rustup target add "${WASM_TARGET}" --toolchain "${NIGHTLY}"
    fi
  fi
}

install_wasm_pack() {
  if command -v wasm-pack >/dev/null 2>&1; then
    echo "[setup-ubuntu] wasm-pack already installed ($(wasm-pack --version))."
    return
  fi

  echo "[setup-ubuntu] Installing wasm-pack..."
  if ! (curl --proto '=https' --tlsv1.2 -sSf https://drager.github.io/wasm-pack/installer/init.sh | sh); then
    echo "[setup-ubuntu] Prebuilt wasm-pack installer failed; falling back to 'cargo install --locked wasm-pack'..."
    cargo install --locked wasm-pack
  fi
}

install_node() {
  local n_major
  n_major="$(node_major_version)"
  if [[ "${n_major}" -ge "${MIN_NODE_MAJOR}" ]] && command -v npm >/dev/null 2>&1; then
    echo "[setup-ubuntu] Node.js $(node --version) and npm v$(npm --version) already installed."
    return
  fi

  echo "[setup-ubuntu] Installing Node.js ${MIN_NODE_MAJOR}.x LTS from NodeSource..."
  run_as_root mkdir -p /etc/apt/keyrings
  curl -fsSL https://deb.nodesource.com/gpgkey/nodesource-repo.gpg.key \
    | run_as_root gpg --dearmor --yes -o /etc/apt/keyrings/nodesource.gpg
  echo "deb [signed-by=/etc/apt/keyrings/nodesource.gpg] https://deb.nodesource.com/node_${MIN_NODE_MAJOR}.x nodistro main" \
    | run_as_root tee /etc/apt/sources.list.d/nodesource.list >/dev/null
  run_as_root apt-get update -qq
  run_as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y nodejs
}

install_web_packages() {
  if [[ "${RUN_NPM_INSTALL}" -eq 0 ]]; then
    echo "[setup-ubuntu] Skipping web/ npm install (--skip-npm)."
    return
  fi
  if [[ ! -f "${WEB_DIR}/package.json" ]]; then
    return
  fi
  echo "[setup-ubuntu] Installing web/ npm packages..."
  if [[ -f "${WEB_DIR}/package-lock.json" ]]; then
    (cd "${WEB_DIR}" && npm ci)
  else
    (cd "${WEB_DIR}" && npm install)
  fi
}

# ---------------------------------------------------------------------------
# Entrypoint
# ---------------------------------------------------------------------------

if [[ "${MODE}" == "check" ]]; then
  if check_all; then
    exit 0
  else
    exit 1
  fi
fi

echo "=== Ochre Alert — Ubuntu Dependency Setup ==="
install_apt_deps
install_rust_toolchains
install_wasm_pack
install_node
install_web_packages

echo ""
check_all
echo ""
echo "Next steps:"
echo "  1. Ensure Cargo is on PATH:   export PATH=\"\${HOME}/.cargo/bin:\${PATH}\""
echo "  2. Run Rust workspace tests:  cargo test --workspace"
echo "  3. Build multi-core WASM:     ./scripts/build-wasm.sh"
echo "  4. Start web dev server:      cd web && npm run dev"
echo "  5. Start multiplayer server:  cargo run --release -p rts-server -- --bind 127.0.0.1:9001"
