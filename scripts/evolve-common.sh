# Shared by evolve-round.sh and bench-evolve.sh; source it from a script in this directory.
# Moves to the repository root and sets up a build in its target/ (or $CARGO_TARGET_DIR).

ACTIVE_BOTS="neon_high,carbon_med,helium_high,opus_med,sonnet_high"
COMPUTE_LOCK="/tmp/rts_arena_compute.lock"

cd "$(dirname "${BASH_SOURCE[0]}")/.."
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"

# Sets FEATURES for the active bots, the previous winners and the bots in $1 (comma-separated).
set_features() {
  local b
  FEATURES="hof_anchors,exploiters"
  for b in ${ACTIVE_BOTS//,/ } ${1//,/ }; do
    if [ ! -d "crates/rts-ai/src/competitors/$b" ]; then
      echo "Error: unknown bot '$b'" >&2
      exit 1
    fi
    FEATURES="$FEATURES,bot_$b"
  done
}

build_arena() {
  (
    flock -x 9
    cargo build -p rts-arena --profile arena --no-default-features --features "$FEATURES"
  ) 9>"$COMPUTE_LOCK"
}

# Prints everyone in the official tournament. The arena leaves a bot out of its own opponents.
# The order decides which maps an opponent gets, so changing it changes the results.
opponents() {
  local b list="hof:prev1,hof:prev2,hof:boss,exp:flanker,exp:ambush"
  for b in ${ACTIVE_BOTS//,/ }; do
    list="bot:$b,$list"
  done
  echo "$list"
}
