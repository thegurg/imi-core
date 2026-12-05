#!/usr/bin/env sh
# Doctor check for the gethisengine bridge.
set -e
test -x ./bin/gethis-module || { echo "entrypoint missing" >&2; exit 1; }
if command -v gethisengine >/dev/null 2>&1; then
  echo "gethisengine tool available"
else
  echo "warning: gethisengine not found; module will report 'skipped'" >&2
fi
exit 0
