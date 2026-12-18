#!/usr/bin/env bash
set -euo pipefail

# Install c3place configuration files from this repository.

if (( EUID != 0 )); then
    echo "error: run as root" >&2
    exit 1
fi

deploy_dir="$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")/..")"
app_user="arch"
postgres_data="/var/lib/postgres/data"

"$deploy_dir/require_commands.sh" caddy nft postgres runuser

# Install SSH public keys for the application user.
install -d -m 0700 -o "$app_user" -g "$app_user" "/home/$app_user/.ssh"
install -m 0600 -o "$app_user" -g "$app_user" "$deploy_dir/config/ssh_authorized_keys" "/home/$app_user/.ssh/authorized_keys"

# Install and validate the firewall configuration.
install -m 0644 -o root -g root "$deploy_dir/config/nftables.conf" /etc/nftables.conf
nft -c -f /etc/nftables.conf

# Install the repository-owned PostgreSQL configuration.
install -m 0600 -o postgres -g postgres "$deploy_dir/config/postgresql.conf" "$postgres_data/postgresql.conf"
install -m 0600 -o postgres -g postgres "$deploy_dir/config/pg_hba.conf" "$postgres_data/pg_hba.conf"
runuser -u postgres -- postgres -D "$postgres_data" -C config_file >/dev/null

# Install the application configuration.
install -d -m 0755 -o root -g root /etc/c3place
install -m 0644 -o root -g root "$deploy_dir/config/signing_key.pub" /etc/c3place/signing_key.pub
install -m 0644 -o root -g root "$deploy_dir/config/config.yaml" /etc/c3place/config.yaml

# Install and validate Caddy's reverse proxy configuration.
install -m 0644 -o root -g root "$deploy_dir/config/Caddyfile" /etc/caddy/Caddyfile
caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile

# Install the backend systemd unit.
install -m 0644 -o root -g root "$deploy_dir/config/c3place.service" /etc/systemd/system/c3place.service
