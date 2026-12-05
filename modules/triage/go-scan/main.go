// go-scan — triage module for imi-core.
// Reads one ModuleInput JSON from stdin, writes one ModuleOutput JSON to stdout.
// Built with: go build -o bin/scan main.go
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"os"
	"strings"
)

type input struct {
	ContractVersion string `json:"contract_version"`
	ModuleID        string `json:"module_id"`
	Mode            string `json:"mode"`
	Target          struct {
		OS        string  `json:"os"`
		Value     *string `json:"value"`
		FlagRegex *string `json:"flag_regex"`
	} `json:"target"`
	Config json.RawMessage `json:"config"`
}

type finding struct {
	ID          string      `json:"id"`
	Severity    string      `json:"severity"`
	Title       string      `json:"title"`
	Evidence    interface{} `json:"evidence,omitempty"`
	Recommendation string   `json:"recommendation,omitempty"`
}

type output struct {
	ContractVersion string    `json:"contract_version"`
	ModuleID        string    `json:"module_id"`
	ModuleVersion   string    `json:"module_version"`
	Status          string    `json:"status"`
	Findings        []finding `json:"findings"`
	Errors          []moduleError `json:"errors"`
}

type moduleError struct {
	Code        string `json:"code"`
	Message     string `json:"message"`
	Recoverable bool   `json:"recoverable"`
}

func main() {
	raw, _ := bufio.NewReader(os.Stdin).ReadString('\n')
	var in input
	if strings.TrimSpace(raw) != "" {
		_ = json.Unmarshal([]byte(raw), &in)
	}
	if in.ContractVersion == "" {
		in.ContractVersion = "1.0"
	}
	if in.ModuleID == "" {
		in.ModuleID = "go-scan"
	}

	findings := []finding{}
	value := ""
	if in.Target.Value != nil {
		value = *in.Target.Value
	}
	if value != "" {
		findings = append(findings, finding{
			ID:          "GO-001",
			Severity:    "info",
			Title:       "Target received",
			Evidence:    map[string]string{"observed": "target: " + value},
			Recommendation: "Proceed with binary analysis.",
		})
		if info, err := os.Stat(value); err == nil {
			findings = append(findings, finding{
				ID:          "GO-002",
				Severity:    "low",
				Title:       "Filesystem artifact identified",
				Evidence:    map[string]string{"observed": fmt.Sprintf("%s is %d bytes", value, info.Size())},
				Recommendation: "Run forensic modules on this artifact.",
			})
		}
	}
	if in.Target.FlagRegex != nil && *in.Target.FlagRegex != "" {
		findings = append(findings, finding{
			ID:          "GO-003",
			Severity:    "info",
			Title:       "Flag pattern supplied",
			Evidence:    map[string]string{"observed": *in.Target.FlagRegex},
			Recommendation: "Use CTF modules for pattern search.",
		})
	}

	out := output{
		ContractVersion: in.ContractVersion,
		ModuleID:        in.ModuleID,
		ModuleVersion:   "1.0.0",
		Status:          "ok",
		Findings:        findings,
		Errors:          []moduleError{},
	}
	_ = json.NewEncoder(os.Stdout).Encode(out)
}
