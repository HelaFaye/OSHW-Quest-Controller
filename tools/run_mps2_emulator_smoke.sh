#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
emulator_dir="$repo_root/tools/mps2-emulator"

cd "$emulator_dir"
cargo run --release --target thumbv7em-none-eabi
