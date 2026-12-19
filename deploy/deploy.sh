#!/usr/bin/env bash
set -euo pipefail

# Validate arguments
if (( $# != 1 )); then
    echo "usage: $0 <host>" >&2
    exit 1
fi

host="$1"

# Check required local commands
for command in cargo just realpath scp ssh; do
    if ! command -v "$command" >/dev/null; then
        echo "error: required command not found: $command" >&2
        exit 1
    fi
done

# Resolve local paths and temporary remote files
repo_root="$(realpath "$(dirname -- "${BASH_SOURCE[0]}")/..")"
backend_dir="$repo_root/backend"
binary="$backend_dir/target/release/c3place"
remote="arch@$host"
remote_bin="/tmp/c3place.bin.$$"

# Remove temporary files on exit
cleanup() {
    ssh "$remote" rm -f -- "$remote_bin" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# Build the frontend and release server binary
(
    cd "$backend_dir"
    just build-release
)

# Verify the release binary exists
if [[ ! -x "$binary" ]]; then
    echo "error: release binary not found: $binary" >&2
    exit 1
fi

# Build the remote deployment script
remote_script="$(cat <<'REMOTE'
set -euo pipefail

tmp_bin="$1"
binary="/usr/local/bin/c3place"
config="/etc/c3place/config.yaml"

# Verify required remote inputs are readable
if [[ ! -r "$tmp_bin" ]]; then
    echo "error: uploaded binary is not readable: $tmp_bin" >&2
    exit 1
fi

if [[ ! -r "$config" ]]; then
    echo "error: config is not readable: $config" >&2
    exit 1
fi

# Check the local health endpoint
check_health() {
    local status

    { exec 3<>/dev/tcp/127.0.0.1/3000; } 2>/dev/null || return 1
    printf 'GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n' >&3 || {
        exec 3>&-
        return 1
    }
    IFS= read -r -t 2 status <&3 || {
        exec 3>&-
        return 1
    }
    exec 3>&-

    [[ "$status" == *" 200 "* ]]
}

# Stop the backend and install the new binary
sudo systemctl stop c3place
sudo install -m 0755 -o root -g root "$tmp_bin" "$binary"

# Run migrations and abort deployment on failure
if ! "$binary" --config "$config" migrate; then
    echo "error: database migration failed; c3place is stopped and the new binary is installed" >&2
    exit 1
fi

# Start the backend and wait for it to report healthy
if ! sudo systemctl start c3place; then
    echo "error: failed to start c3place" >&2
    exit 1
fi

for _ in {1..30}; do
    if check_health; then
        exit 0
    fi
    sleep 1
done

# Show diagnostics if the backend never becomes healthy
echo "error: c3place did not become healthy" >&2
sudo systemctl status c3place --no-pager >&2 || true
sudo journalctl -u c3place --no-pager -n 50 >&2 || true
exit 1
REMOTE
)"

# Upload the binary
scp -q "$binary" "$remote:$remote_bin"

# Run the deployment on the server
ssh -t "$remote" "bash -c $(printf '%q' "$remote_script") -- $(printf '%q' "$remote_bin")"
