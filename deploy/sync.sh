#!/usr/bin/env bash
set -euo pipefail

# Sync configuration and remote scripts to the server

deploy_dir="$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")")"
"$deploy_dir/require_commands.sh" rsync ssh

remote="arch@c3place"

echo "Uploading configuration to server..."

rsync -az --delete \
    --exclude=/bootstrap.sh \
    --exclude=/deploy.sh \
    --exclude=/diff-configs.sh \
    --exclude=/sync.sh \
    --exclude=/sync-config.sh \
    "$deploy_dir/" "$remote:deploy/"
