param([switch]$Check)

# P04 fallback: never write registry keys until the signed installer contract
# exists. Callers must use the portable CLI/desktop fallback for now.
if (-not $Check) {
    Write-Output "OMNIFORM Windows integration is not installed; use the portable CLI/desktop fallback."
    exit 0
}

Write-Output "platform=windows"
Write-Output "native_adapter=unavailable"
Write-Output "registry_changes=none"
