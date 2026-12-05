#!/usr/bin/env sh
# Doctor check for the nvox bridge: verify Python entrypoint and tool availability.
set -e
test -x ./bin/nvox-module || { echo "entrypoint missing" >&2; exit 1; }
if command -v nvox >/dev/null 2>&1; then
  echo "nvox tool available"
elif command -v uv >/dev/null 2>&1; then
  echo "uv available (nvox can be installed via uv)"
else
  echo "warning: neither nvox nor uv found; module will report 'skipped'" >&2
fi
exit 0
