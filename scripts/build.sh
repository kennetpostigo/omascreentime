#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
if command -v mise >/dev/null 2>&1; then
  mise exec -- cargo build --release
else
  cargo build --release
fi
echo "built $(pwd)/target/release/omascreentime-track"
