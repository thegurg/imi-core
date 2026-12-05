#!/usr/bin/env sh
# Doctor check for the findarat bridge.
set -e
test -x ./bin/findarat-module || { echo "entrypoint missing" >&2; exit 1; }
if command -v findarat >/dev/null 2>&1; then
  echo "findarat tool available"
else
  echo "warning: findarat not found; module will report 'skipped'" >&2
fi
exit 0
