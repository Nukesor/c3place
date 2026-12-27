#!/usr/bin/env bash
set -euo pipefail

# Check required local commands
"$(dirname -- "${BASH_SOURCE[0]}")/require_commands.sh" cargo just rsync scp ssh

# Resolve local paths and temporary remote files
repo_root="$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")/..")"
binary="$repo_root/backend/target/release/c3place"
remote="arch@c3place"
remote_bin="/tmp/c3place.bin.$$"

# Remove temporary files on exit
cleanup() {
    ssh "$remote" rm -f -- "$remote_bin" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# Build the frontend and release server binary
(
    cd "$repo_root/backend"
    just build-release
)

# Verify the release binary exists
if [[ ! -x "$binary" ]]; then
    echo "error: release binary not found: $binary" >&2
    exit 1
fi

# Upload the deployment files and binary
"$repo_root/deploy/sync.sh"
echo "Uploading backend binary..."
rsync --progress -a "$binary" "$remote:$remote_bin"

# Run the deployment on the server
echo "Running deployment script on server..."
ssh -t "$remote" "bash /home/arch/deploy/remote/deploy.sh $(printf '%q' "$remote_bin")"
