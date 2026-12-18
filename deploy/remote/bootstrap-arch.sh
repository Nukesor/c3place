#!/usr/bin/env bash
set -euo pipefail

# Bootstrap a fresh arch install to deploy the c3place backend.

if (( EUID != 0 )); then
    echo "error: run as root" >&2
    exit 1
fi

deploy_dir="$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")/..")"
app_user="arch"
app_database="c3place"
postgres_data="/var/lib/postgres/data"
setup_marker="/var/lib/c3place/setup-started"

if [[ -e "$setup_marker" ]]; then
    echo "error: setup has already been run on this host; use a fresh VM" >&2
    exit 1
fi

pacman -Syu --needed --noconfirm caddy hurl nftables postgresql rsync

if [[ ! -d "/usr/lib/modules/$(uname -r)" ]]; then
    echo "error: kernel was upgraded; reboot and rerun this script" >&2
    exit 1
fi

"$deploy_dir/require_commands.sh" caddy createdb createuser hurl initdb nft pg_isready postgres psql rsync runuser systemctl

install -d -m 0755 -o root -g root /var/lib/c3place
: >"$setup_marker"
chmod 0644 "$setup_marker"

# Initialize PostgreSQL before installing the repository-owned configuration.
install -d -m 0700 -o postgres -g postgres "$postgres_data"
runuser -u postgres -- initdb \
    --pgdata="$postgres_data" \
    --encoding=UTF8 \
    --locale=C.UTF-8 \
    --auth-local=peer \
    --auth-host=reject

# Install configuration files, then apply them by restarting services.
"$deploy_dir/remote/sync-config.sh"

systemctl enable nftables.service
systemctl restart nftables.service

systemctl enable postgresql.service
systemctl restart postgresql.service

for _ in {1..30}; do
    if runuser -u postgres -- pg_isready --host=/run/postgresql --quiet; then
        break
    fi
    sleep 1
done
# Check that database is really up and loop didn't just finish
runuser -u postgres -- pg_isready --host=/run/postgresql --quiet

# Ensure the application role and database exist.
runuser -u postgres -- createuser --login "$app_user"
runuser -u postgres -- createdb --owner="$app_user" "$app_database"

systemctl enable caddy.service
systemctl restart caddy.service

systemctl daemon-reload
systemctl enable c3place.service
