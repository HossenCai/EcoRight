#!/usr/bin/env bash
# Archive uploads/, dataset/ and the model-pool selection.
#
# Copy the archive off the Pi afterwards — the SD card is the only copy until
# you do.
set -euo pipefail
cd "$(dirname "$0")"

[ -d data ] || { echo "data/ 不存在，尚未部署过" >&2; exit 1; }

mkdir -p backups
STAMP="$(date +%Y%m%d-%H%M%S)"
ARCHIVE="backups/ecoright-data-${STAMP}.tar.gz"

tar -czf "$ARCHIVE" data
echo "已备份：$(pwd)/$ARCHIVE"
echo "请把该文件复制到 Pi 之外保存，例如："
echo "    scp $(whoami)@<pi>:$ARCHIVE ~/backups/"
