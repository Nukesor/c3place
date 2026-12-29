#!/usr/bin/env bash
set -euo pipefail

# Compare staged repository config files against their deployed paths.
staged_dir="$1"
host="$2"
shift 2

status=0
for mapping in "$@"; do
    read -r local_rel remote_path <<< "$mapping"
    staged_path="$staged_dir/$local_rel"

    if [[ ! -r "$staged_path" ]]; then
        echo "error: staged file missing: $staged_path" >&2
        status=1
    elif [[ ! -r "$remote_path" ]]; then
        echo "error: cannot read $host:$remote_path" >&2
        status=1
    elif ! diff -u \
        --label "$host:$remote_path" \
        --label "repo/config/$local_rel" \
        "$remote_path" \
        "$staged_path"; then
        status=1
    fi
done

exit "$status"
