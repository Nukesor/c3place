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

```bash
# Copy .env config and adjust as needed
cp .env.example .env

# Create, migrate and seed the database
just reset-db
# serve the API on port 3000
just run
```
