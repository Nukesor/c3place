#!/usr/bin/env bash
set -euo pipefail

for command in "$@"; do
    if ! command -v "$command" >/dev/null; then
        echo "error: required command not found: $command" >&2
        exit 1
    fi
done
