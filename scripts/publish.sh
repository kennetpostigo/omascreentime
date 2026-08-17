#!/usr/bin/env bash
# Create the public GitHub repo and print the marketplace issue URL.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! gh auth status >/dev/null 2>&1; then
  echo "Not logged in. Run: gh auth login"
  echo "Then re-run: ./scripts/publish.sh"
  exit 1
fi

if ! git remote get-url origin >/dev/null 2>&1; then
  gh repo create kennetpostigo/omascreentime \
    --public \
    --source=. \
    --remote=origin \
    --description "Per-app screen time for the Omarchy bar" \
    --push
else
  git push -u origin HEAD
fi

echo
echo "Repo: $(gh repo view --json url -q .url)"
echo
echo "Submit to the Omarchy marketplace:"
echo "https://github.com/HANCORE-linux/omarchy-plugin-marketplace/issues/new?template=submit-plugin.yml"
echo
echo "Suggested form values:"
echo "  Repository URL: https://github.com/kennetpostigo/omascreentime"
echo "  Category:       Productivity"
echo "  Tags:           Bar, Quickshell, Hyprland"
echo "  Suggested tag:  Screen time"
echo "  Notes:          Requires mise/rust to cargo build --release after clone;"
echo "                  omarchy plugin add does not compile. Tracker writes only"
echo "                  under ~/.local/state/omascreentime/. Focus-only; no keylog."
