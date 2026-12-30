#!/bin/sh
# Fail with a readable message when the mounted binary is missing, instead of
# Docker's bare "no such file or directory".
set -eu

BIN=/opt/ecoright/ecoright-api
if [ ! -x "$BIN" ]; then
    echo "ecoright-api binary is missing at $BIN" >&2
    echo "Run deploy/pi/deploy.sh (or deploy/pi/build-binary.sh) on the host first." >&2
    exit 1
fi

exec "$BIN"
