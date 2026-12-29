# c3place

Like `/r/place`, but on the c3 map.

## Prerequisites

```bash
# System packages for Arch Linux
sudo pacman -S \
    rustup \
    postgresql \
    podman \
    just \
    process-compose \
    taplo-cli \
    cargo-sort-derives \
    cargo-machete

# Rust toolchain. nightly toolchain is used for rustfmt
rustup toolchain default stable
rustup toolchain install nightly
```

## Quick Start

1. Copy .env config and adjust as needed:
   ```bash
   cp .env.example .env
   ```
1. Start a development database container using `just start-dev-database`, or setup a postgres server on your system. Make your user superuser so that it may create/drop databases.
1. Execute the server once to automatically create a default config at `$XDG_CONFIG_HOME/c3place/config.yaml`.
   ```bash
   just run
   ```
1. Create a ed25519 key pair in the config directory.
   ```bash
   cd $XDG_CONFIG_HOME/c3place
   openssl genpkey -algorithm ed25519 -out signing_key
   openssl pkey -in signing_key -pubout -out signing_key.pub
   ```
   If you plan to run the server in production, the private key doesn't need to be on the server host.
   You can copy it to a secure location and remove it from the config directory afterwards.
   The private key is later on used on the other host that creates the identity QR codes.
1. Adjust the config to your needs.
   If you want to develop and seed the database, you also need to set the `signing_key` location.
   ```yaml
   signing_key: /home/YOUR_HOME_HERE/.config/c3place/signing_key.pub
   ```

# Create, migrate and seed the database
just reset-db
# serve the API on port 3000
```

## Kiosk Mode

Open firefox in kiosk mode to disable tab switching etc, using a dedicated profile:

```sh
mkdir $profile_dir
firefox --profile $profile_dir --kiosk https://c3place.de
```
