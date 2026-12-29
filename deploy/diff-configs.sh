#!/usr/bin/env bash
set -euo pipefail

deploy_dir="$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")")"
"$deploy_dir/require_commands.sh" rsync ssh

remote="arch@c3place"

# Repository config files paired with their deployed paths.
mappings=(
    "ssh_authorized_keys /home/arch/.ssh/authorized_keys"
    "nftables.conf /etc/nftables.conf"
    "postgresql.conf /var/lib/postgres/data/postgresql.conf"
    "pg_hba.conf /var/lib/postgres/data/pg_hba.conf"
    "signing_key.pub /etc/c3place/signing_key.pub"
    "config.yaml /etc/c3place/config.yaml"
    "Caddyfile /etc/caddy/Caddyfile"
    "c3place.service /etc/systemd/system/c3place.service"
)

# Create and clean up a temporary staging directory on the host.
remote_tmp="$(ssh "$remote" mktemp -d)"
cleanup() {
    ssh "$remote" rm -rf -- "$remote_tmp" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# Upload the repository config files and remote diff script.
rsync -az "$deploy_dir/config/" "$remote:$remote_tmp/config/"
rsync -az "$deploy_dir/remote/diff-configs.sh" "$remote:$remote_tmp/"

# Run the remote diff under a single sudo session.
printf -v remote_command '%q ' \
    sudo bash "$remote_tmp/diff-configs.sh" "$remote_tmp/config" "$remote" "${mappings[@]}"

ssh -t "$remote" "$remote_command"
