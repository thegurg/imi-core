#!/usr/bin/env sh
# Doctor check for libc-identify: entrypoint exists and the bundled
# reference database is valid JSON with an entries list.
set -e
test -x ./bin/libc-identify || { echo "entrypoint missing" >&2; exit 1; }
python3 - <<'PY'
import json, sys
try:
    with open("known-libcs.json") as fh:
        db = json.load(fh)
    entries = db["entries"]
    if not isinstance(entries, list) or not entries:
        raise ValueError("entries must be a non-empty list")
    for entry in entries:
        if not isinstance(entry.get("offsets"), dict):
            raise ValueError(f"entry {entry.get('version')} has no offsets object")
        for name, value in entry["offsets"].items():
            if not isinstance(value, int):
                raise ValueError(f"offset {name} in {entry['version']} is not an integer")
except Exception as exc:
    print(f"known-libcs.json invalid: {exc}", file=sys.stderr)
    sys.exit(1)
print(f"reference database ok ({len(entries)} entries)")
PY
