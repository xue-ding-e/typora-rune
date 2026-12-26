#!/usr/bin/env bash
# Keep the original command usable on Linux and macOS.
set -eu
exec python3 "$(dirname "$0")/headless_e2e.py" "$@"
