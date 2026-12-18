#!/usr/bin/env bash
set -euo pipefail

# Validate invocation and required host tools.
if (( EUID != 0 )); then
    echo "error: run as root" >&2
    exit 1
fi

deploy_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
app_user="arch"
app_database="c3place"
postgres_data="/var/lib/postgresql/data"
setup_marker="/var/lib/c3place/setup-started"

if [[ -e "$setup_marker" ]]; then
    echo "error: setup has already been run on this host; use a fresh VM" >&2
    exit 1
fi

pacman -Syu --needed --noconfirm caddy postgresql nftables

for command in caddy createdb createuser initdb ip nft pg_isready postgres psql runuser systemctl; do
    if ! command -v "$command" >/dev/null; then
        echo "error: required command not found: $command" >&2
        exit 1
    fi
done

if ! id "$app_user" >/dev/null 2>&1; then
    echo "error: user does not exist: $app_user" >&2
    exit 1
fi

install -d -m 0755 -o root -g root /var/lib/c3place
: >"$setup_marker"
chmod 0644 "$setup_marker"

# Validate and apply the firewall
install -m 0644 -o root -g root "$deploy_dir/nftables.conf" /etc/nftables.conf
nft -c -f /etc/nftables.conf
systemctl enable --now nftables.service

# Initialize PostgreSQL and install the repository-owned configuration.
install -d -m 0700 -o postgres -g postgres "$postgres_data"
runuser -u postgres -- initdb \
    --pgdata="$postgres_data" \
    --encoding=UTF8 \
    --locale=C.UTF-8 \
    --auth-local=peer \
    --auth-host=reject

install -m 0600 -o postgres -g postgres "$deploy_dir/postgresql.conf" "$postgres_data/postgresql.conf"
install -m 0600 -o postgres -g postgres "$deploy_dir/pg_hba.conf" "$postgres_data/pg_hba.conf"
# Check that postgres config is valid
runuser -u postgres -- postgres --pgdata="$postgres_data" -C config_file >/dev/null

systemctl enable --now postgresql.service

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

# Generate the application configuration using the detected public address.
base_url="${BASE_URL:-}"
if [[ -z "$base_url" ]]; then
    ipv4="$(ip -4 route get 1.1.1.1 2>/dev/null | awk '{ for (i = 1; i <= NF; i++) if ($i == "src") { print $(i + 1); exit } }')"
    if [[ -z "$ipv4" ]]; then
        echo "error: could not determine public IPv4 address; set BASE_URL" >&2
        exit 1
    fi
    base_url="http://$ipv4"
fi

install -d -m 0755 -o root -g root /etc/c3place
cat >/etc/c3place/config.yaml <<EOF
database_url: "postgres://${app_user}@/${app_database}?host=/run/postgresql&sslmode=disable"
server:
  base_url: "${base_url}"
  host: "127.0.0.1"
  port: 3000
verifying_key: /etc/c3place/signing_key.pub
EOF
chmod 0644 /etc/c3place/config.yaml

# Configure and start Caddy as the HTTP reverse proxy.
install -m 0644 -o root -g root "$deploy_dir/Caddyfile" /etc/caddy/Caddyfile
caddy validate --config /etc/caddy/Caddyfile --adapter caddyfile
systemctl enable --now caddy.service

# Install and enable the backend service once its deployment artifacts exist.
install -m 0644 -o root -g root "$deploy_dir/c3place.service" /etc/systemd/system/c3place.service
systemctl daemon-reload
systemctl enable c3place.service
