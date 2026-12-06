<#
.SYNOPSIS
    Example hook bridge for Claude Code / Codex / OpenCode -> Rune Island.
.EXAMPLE
    # Send a status update:
    .\hooks\claude-hook.ps1 -Mode event -Agent "Claude Code" -Status editing -Tool "Edit" -Detail "src/main.rs"

    # Request interactive Allow/Deny approval from the Dynamic Island:
    .\hooks\claude-hook.ps1 -Mode permission -Agent "Claude Code" -Tool "Bash" -Command "git push origin main"
#>
param(
    [ValidateSet("event", "permission", "notify")]
    [string]$Mode = "event",
    [string]$Agent = "Claude Code",
    [string]$Status = "running",
    [string]$Tool = "Bash",
    [string]$Detail = "",
    [string]$Command = "",
    [string]$Reason = "Requested by coding agent",
    [string]$BaseUrl = "http://127.0.0.1:47291"
)

$ErrorActionPreference = "Stop"

switch ($Mode) {
    "event" {
        $body = @{
            agent  = $Agent
            status = $Status
            tool   = $Tool
            detail = $Detail
        } | ConvertTo-Json -Compress
        Invoke-RestMethod -Uri "$BaseUrl/event" -Method Post -ContentType "application/json" -Body $body | Out-Null
    }
    "permission" {
        $body = @{
            agent   = $Agent
            tool    = $Tool
            command = $Command
            reason  = $Reason
        } | ConvertTo-Json -Compress
        $resp = Invoke-RestMethod -Uri "$BaseUrl/permission" -Method Post -ContentType "application/json" -Body $body
        Write-Output ($resp | ConvertTo-Json -Compress)
        if ($resp.decision -ne "allow") {
            exit 2
        }
    }
    "notify" {
        $body = @{
            title = $Agent
            body  = $Detail
        } | ConvertTo-Json -Compress
        Invoke-RestMethod -Uri "$BaseUrl/notify" -Method Post -ContentType "application/json" -Body $body | Out-Null
    }
}
