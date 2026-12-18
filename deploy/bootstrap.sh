#!/usr/bin/env bash
set -euo pipefail

deploy_dir="$(realpath -- "$(dirname -- "${BASH_SOURCE[0]}")")"
"$deploy_dir/require_commands.sh" ssh

"$deploy_dir/sync.sh"
ssh -t arch@c3place sudo /home/arch/deploy/remote/bootstrap-arch.sh
