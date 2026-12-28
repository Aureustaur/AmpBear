#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
GIT_DIR="$(cd "$REPO_ROOT" && git rev-parse --absolute-git-dir)"
HOOKS_DIR="$GIT_DIR/hooks"
mkdir -p "$HOOKS_DIR"
git -C "$REPO_ROOT" config --local core.hooksPath .git/hooks

for hook in post-commit post-merge; do
  dest="$HOOKS_DIR/$hook"
  cat > "$dest" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail

if [ "${AMPBEAR_SKIP_LOCAL_SYNC:-0}" = "1" ]; then
  exit 0
fi

REPO_ROOT="$(git rev-parse --show-toplevel)"
if [ -x "$REPO_ROOT/scripts/install-local.sh" ]; then
  echo "[ampbear hook] Syncing local install..."
  "$REPO_ROOT/scripts/install-local.sh"
fi
EOF
  chmod 0755 "$dest"
  echo "Installed git hook: $dest"
done
