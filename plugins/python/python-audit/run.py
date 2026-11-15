#!/usr/bin/env python3
"""python-audit - Python plugin for imi-core"""

import sys
import json


def send_log(level, msg):
    """Send a log message in JSONL format."""
    level = level.lower()
    msg = msg.replace('"', '\\"')
    print(json.dumps({"type": "log", "level": level, "msg": msg}), flush=True)


def send_progress(percent, msg):
    """Send a progress update in JSONL format."""
    msg = msg.replace('"', '\\"')
    print(json.dumps({"type": "progress", "percent": percent, "msg": msg}), flush=True)


def send_finding(title, data, severity="medium"):
    """Send a finding in JSONL format."""
    title = title.replace('"', '\\"')
    data = data.replace('"', '\\"')
    sev = severity.lower()
    print(json.dumps({"type": "finding", "title": title, "data": data, "severity": sev}), flush=True)


def send_exit(code=0):
    """Send exit signal in JSONL format."""
    print(json.dumps({"type": "exit", "code": code}), flush=True)


def main():
    # Read JSONL messages from stdin
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue

        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue

        # Handle input payload
        if msg.get("type") == "input":
            target = msg.get("target", "unknown")
            flag_regex = msg.get("flag_regex")
            options = msg.get("options", {})

            # Log start
            send_log("info", f"Starting audit of: {target}")

            # Send progress
            send_progress(25, f"Analyzing: {target}")

            # Example finding
            send_finding(
                "Audit Started",
                f"Analyzing: {target}",
                "medium"
            )

        # Handle exit signal
        elif msg.get("type") == "exit":
            break


if __name__ == "__main__":
    main()
