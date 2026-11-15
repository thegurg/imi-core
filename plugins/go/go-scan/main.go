package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"strings"
)

// JSONL message types
const (
	TypeInput    = "input"
	TypeLog      = "log"
	TypeProgress = "progress"
	TypeFinding  = "finding"
	TypeExit     = "exit"
)

// Input message structure
type InputMsg struct {
	Type      string `json:"type"`
	Target    string `json:"target,omitempty"`
	FlagRegex string `json:"flag_regex,omitempty"`
	Options   struct {
		Threads *uint8 `json:"threads,omitempty"`
		Timeout *uint8 `json:"timeout,omitempty"`
	} `json:"options"`
}

// Output message builders

func buildLog(level, msg string) string {
	return fmt.Sprintf(`{"type": "log", "level": "%s", "msg": "%s"}`, level, msg)
}

func buildProgress(percent uint8, msg string) string {
	return fmt.Sprintf(`{"type": "progress", "percent": %d, "msg": "%s"}`, percent, msg)
}

func buildFinding(title, data, severity string) string {
	return fmt.Sprintf(`{"type": "finding", "title": "%s", "data": "%s", "severity": "%s"}`, title, data, severity)
}

func buildExit() string {
	return `{"type": "exit", "code": 0}`
}

func main() {
	scanner := bufio.NewScanner(os.Stdin)

	for scanner.Scan() {
		raw := strings.TrimSpace(scanner.Text())
		if raw == "" {
			continue
		}

		// Detect message type from the "type" field
		var msgType string
		if err := json.Unmarshal([]byte(raw), &msgType); err != nil {
			continue
		}

		switch msgType {
		case TypeInput:
			var msg InputMsg
			if err := json.Unmarshal([]byte(raw), &msg); err != nil {
				continue
			}
			handleInput(msg)

		case TypeExit:
			fmt.Println(buildExit())
			return

		default:
			// Unknown type - ignore
		}
	}
}

func handleInput(msg InputMsg) {
	target := msg.Target
	fmt.Println(buildLog("info", "Starting triage of: "+target))

	if target != "" {
		fmt.Println(buildProgress(25, "Checking file: "+target))
		fmt.Println(buildFinding("File Triage Started", "Analyzing file characteristics for: "+target, "medium"))
	}

	fmt.Println(buildExit())
}