#!/usr/bin/env bash
# Makes git run the hooks in .githooks, in this clone and all its worktrees.
# usage: scripts/install-hooks.sh [--uninstall]
set -euo pipefail
cd "$(dirname "$0")/.."

current="$(git config --local --get core.hooksPath || true)"

case "${1:-}" in
  --uninstall)
    if [[ "$current" == .githooks ]]; then
      git config --local --unset core.hooksPath
      echo "Removed the git hooks."
    else
      echo "The git hooks are not installed."
    fi
    exit 0
    ;;
  '') ;;
  *)
    echo "usage: $0 [--uninstall]" >&2
    exit 2
    ;;
esac

current="$(git config --get core.hooksPath || true)"
if [[ -n "$current" && "$current" != .githooks ]]; then
  echo "core.hooksPath is already set to '$current'. Unset it first." >&2
  exit 1
fi
# Git ignores .git/hooks once core.hooksPath is set.
if [[ -z "$current" ]]; then
  existing="$(find "$(git rev-parse --git-common-dir)/hooks" -type f ! -name '*.sample' 2>/dev/null || true)"
  if [[ -n "$existing" ]]; then
    printf 'These hooks would stop running. Move them to .githooks first:\n%s\n' "$existing" >&2
    exit 1
  fi
fi

git config --local core.hooksPath .githooks
echo "Installed the git hooks from .githooks."
