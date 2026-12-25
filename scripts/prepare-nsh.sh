#!/usr/bin/env bash
set -eo pipefail
cd "$(dirname "$0")/.."
source "$HOME/tools/env.sh"
cargo fetch --locked --target x86_64-unknown-linux-gnu
