# Runs lap 1 of epic #929 ticket by ticket, each on the model and effort its ticket names (owner 2026-11-26:
# "ask Codex to use the proper, smart enough models for each").
#
# PROBED 2026-11-26 – with Codex's own sandbox (-s workspace-write) this does NOT work on this PC:
#   git  → "fatal: detected dubious ownership in repository" (the sandbox runs as another user; no commit possible)
#   gh   → "HTTP 401: Requires authentication" (that user has no GitHub sign-in; no ticket can be read or commented)
#   cargo and npm are found.
# So the sandbox mode is yours to choose, here or in the Codex app (where #923 and OSCT's lap ran):
#   -Sandbox workspace-write        the default: safe, and it stops at the first ticket for the reasons above
#   -Sandbox danger-full-access     Codex runs as you, unsandboxed – your decision, never an agent's
# An agent does not start this script with a weaker sandbox and does not change git's or gh's settings for it.
#
#   .\codex-lap1-run.ps1                                  the whole lap
#   .\codex-lap1-run.ps1 -From 12                         from the 13th ticket on (after a stop)
#   .\codex-lap1-run.ps1 -Sandbox danger-full-access      as you, without the sandbox
param(
    [string]$Root = 'C:\Development\scutoons-codex-929',
    [int]$From = 0,
    [ValidateSet('workspace-write', 'danger-full-access')][string]$Sandbox = 'workspace-write',
    [string]$Logs = 'C:\Development\scutoons-codex-929-logs'
)

$astra = 'gpt-6.2-astra'; $sol = 'gpt-6.2-sol'
# issue, model, effort – the build order of codex-lap1-prompt.txt; #956 (stretch) last
$tickets = @(
    @(930, $astra, 'high'), @(931, $astra, 'high'), @(959, $sol, 'high'), @(932, $sol, 'high'),
    @(933, $sol, 'high'), @(934, $sol, 'high'), @(935, $sol, 'medium'), @(936, $astra, 'high'), @(937, $astra, 'high'), @(938, $sol, 'medium'),
    @(939, $astra, 'high'), @(940, $sol, 'high'), @(941, $sol, 'medium'),
    @(942, $sol, 'medium'), @(943, $astra, 'high'), @(944, $sol, 'high'), @(945, $sol, 'high'),
    @(946, $sol, 'high'), @(947, $sol, 'medium'), @(948, $sol, 'high'),
    @(949, $astra, 'high'), @(950, $sol, 'high'), @(951, $sol, 'high'),
    @(952, $sol, 'high'), @(953, $astra, 'high'), @(954, $sol, 'medium'), @(955, $sol, 'high'),
    @(957, $astra, 'high'), @(958, $sol, 'medium'), @(956, $sol, 'high')
)

$base = Get-Content -Raw (Join-Path $PSScriptRoot 'codex-lap1-prompt.txt')
New-Item -ItemType Directory -Force $Logs | Out-Null   # outside the checkout: the repo ignores only parts of logs/

for ($i = $From; $i -lt $tickets.Count; $i++) {
    $n = $tickets[$i][0]; $model = $tickets[$i][1]; $effort = $tickets[$i][2]

    # the workspace's memory guard (C:\Development\agents\ORCHESTRATION.md §2): start nothing new below 8 GB free
    while ((Get-CimInstance Win32_OperatingSystem).FreePhysicalMemory / 1MB -lt 8) { Write-Host 'less than 8 GB free – waiting a minute'; Start-Sleep -Seconds 60 }

    $prompt = "$base`n`nThis run: build ticket #$n only (model $model, effort $effort), then stop. The tickets before it in the order are done or commented; read their comments if this one builds on them."
    Write-Host "[$i] #$n on $model / $effort ($Sandbox)"
    $more = @()
    if ($Sandbox -eq 'workspace-write') { $more = @('-c', 'sandbox_workspace_write.network_access=true', '--add-dir', 'C:\Development\scutoons\.git') }
    codex exec -C $Root -m $model -c "model_reasoning_effort=`"$effort`"" -s $Sandbox @more -o (Join-Path $Logs "codex-$n.txt") $prompt
    if ($LASTEXITCODE -ne 0) { Write-Host "Stopped at #$n (index $i). Read $Logs\codex-$n.txt, then go on with -From $i or -From $($i + 1)."; break }
}
