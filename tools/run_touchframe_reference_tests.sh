#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RADIO="$ROOT/docs/research/archives/touchframe-74ae0a6/implementation/radio-fw"
CC=cc
TMP="$(mktemp -d /tmp/touchframe-reference.XXXXXX)"
trap 'rm -rf "$TMP"' EXIT

cd "$ROOT"

CORE="$RADIO/src/store.c $RADIO/src/host_core.c $RADIO/src/ctrl_core.c $RADIO/src/pulsar_cl.c $RADIO/src/pulsar_pair.c $RADIO/src/pulsar_ll.c $RADIO/src/pulsar_hop.c $RADIO/src/crypto.c"
CFLAGS="-std=gnu11 -Wall -Wextra -Wconversion -Wno-sign-conversion -O2 -I $RADIO/src"

# Run the pinned upstream two-node, 1-us-step simulator at its three
# independent-clock drift pairs.
$CC $CFLAGS "$RADIO/test/sim.c" $CORE -o "$TMP/touchframe-sim"
"$TMP/touchframe-sim" 15 -15
"$TMP/touchframe-sim" 0 0
"$TMP/touchframe-sim" 100 -100

# Generate real-format controller packets from the archived C core and parse
# their decrypted payloads with the independent Rust implementation.
$CC $CFLAGS "$ROOT/tools/touchframe_controller_fixture.c" $CORE \
  -o "$TMP/touchframe-controller-fixture"
"$TMP/touchframe-controller-fixture" |
  cargo run --quiet --locked -p quest-touchplus-re --example check_touchframe_fixture
