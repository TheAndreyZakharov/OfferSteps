#!/bin/bash
# Keep the native-only entry point; use the same verifier as the full release.
set -euo pipefail
cd "$(git -C "$(dirname "$0")" rev-parse --show-toplevel)"
exec python3 -B scripts/desktop-release.py macos "$@"
