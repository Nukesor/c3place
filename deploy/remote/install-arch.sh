#!/usr/bin/env bash

# Install arch linux on a fresh hetzner cloud VM booted into rescue mode.

set -euo pipefail

# Configure the image URL and target disk
readonly image_url="https://fastly.mirror.pkgbuild.com/images/latest/Arch-Linux-x86_64-cloudimg.qcow2"
disk="${1:-/dev/sda}"

# Require root and an unmounted block device
if (( EUID != 0 )); then
    echo "error: run as root" >&2
    exit 1
fi

if [[ ! -b "$disk" ]]; then
    echo "error: $disk is not a block device" >&2
    exit 1
fi

mounted_uses="$(findmnt -rn -o SOURCE,TARGET | grep -E "^${disk}(p?[0-9]+)?[[:space:]]" || true)"
if [[ -n "$mounted_uses" ]]; then
    echo "error: $disk is in use by a mounted filesystem:" >&2
    printf '%s\n' "$mounted_uses" >&2
    echo "hint: boot the Hetzner rescue system before running this script" >&2
    exit 1
fi

# Verify required tools are available
for tool in awk blockdev dd findmnt qemu-img reboot sync; do
    if ! command -v "$tool" >/dev/null; then
        echo "error: required command not found: $tool" >&2
        exit 1
    fi
done

# Ensure qemu-img can read the HTTPS image URL
if ! image_info="$(qemu-img info --output=json -f qcow2 "$image_url" 2>/dev/null)"; then
    if command -v apt-get >/dev/null; then
        echo "installing qemu-block-extra so qemu-img can read https URLs" >&2
        apt-get update
        apt-get install -y qemu-block-extra
        image_info="$(qemu-img info --output=json -f qcow2 "$image_url")"
    else
        echo "error: could not read image information from $image_url" >&2
        exit 1
    fi
fi

# Check that the target disk is large enough
image_bytes="$(
    printf '%s\n' "$image_info" |
        sed -n 's/^[[:space:]]*"virtual-size": \([0-9][0-9]*\),\{0,1\}$/\1/p' |
        awk 'BEGIN { max = 0 } { if ($1 > max) max = $1 } END { if (max > 0) print max }'
)"
if [[ ! "$image_bytes" =~ ^[0-9]+$ ]]; then
    echo "error: could not determine image size" >&2
    exit 1
fi

disk_bytes="$(blockdev --getsize64 "$disk")"
if (( disk_bytes < image_bytes )); then
    echo "error: $disk is too small for the image" >&2
    exit 1
fi

# Clear old partition tables, stream the image to disk, and reboot
dd if=/dev/zero of="$disk" bs=1M count=16 status=none conv=fsync
dd if=/dev/zero of="$disk" bs=1M seek=$((disk_bytes / 1024 / 1024 - 16)) count=16 status=none conv=fsync

qemu-img convert -f qcow2 -O raw -T none "$image_url" "$disk"
sync
reboot -f
