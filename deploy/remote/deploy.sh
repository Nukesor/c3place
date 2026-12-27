#!/usr/bin/env bash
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
    hurl --no-output --connect-timeout 1 --max-time 2 2>/dev/null <<'EOF'
GET http://127.0.0.1:3000/health
HTTP 200
EOF
}

# Stop the backend and install the new binary
echo "Stopping backend..."
sudo systemctl stop c3place
echo "Installing new binary..."
sudo install -m 0755 -o root -g root "$tmp_bin" "$binary"

# Run migrations and abort deployment on failure
echo "Migrating database..."
if ! "$binary" --config "$config" migrate; then
    echo "error: database migration failed; c3place is stopped and the new binary is installed" >&2
    exit 1
fi

# Start the backend and wait for it to report healthy

echo "Starting backend..."
if ! sudo systemctl start c3place; then
    echo "error: failed to start c3place" >&2
    exit 1
fi

echo "Checking health..."
for _ in {1..30}; do
    if check_health; then
        echo "Deployment successful!"
        exit 0
    fi
    sleep 1
done

# Show diagnostics if the backend never becomes healthy
echo "error: c3place did not become healthy" >&2
sudo systemctl status c3place --no-pager >&2 || true
sudo journalctl -u c3place --no-pager -n 50 >&2 || true
exit 1
