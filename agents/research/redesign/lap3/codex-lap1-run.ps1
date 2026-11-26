# Runs lap 1 of epic #929 ticket by ticket, each on the model and effort its ticket names (owner 2026-11-26:
# "ask Codex to use the proper, smart enough models for each"). Started by the owner, never by an agent.
# Not run yet (2026-11-26): check the sandbox line below against your Codex setup before the first start.
#   .\codex-lap1-run.ps1            the whole lap
#   .\codex-lap1-run.ps1 -From 12   from the 13th ticket on (after a stop)
param(
    [string]$Root = 'C:\Development\scutoons-codex-929',
    [int]$From = 0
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
$logs = Join-Path $Root 'logs'
New-Item -ItemType Directory -Force $logs | Out-Null

for ($i = $From; $i -lt $tickets.Count; $i++) {
    $n = $tickets[$i][0]; $model = $tickets[$i][1]; $effort = $tickets[$i][2]
    $prompt = "$base`n`nThis run: build ticket #$n only (model $model, effort $effort), then stop. The tickets before it in the order are done or commented; read their comments if this one builds on them."
    Write-Host "[$i] #$n on $model / $effort"
    # workspace-write: Codex may change files inside $Root; it needs the network for gh, npm and cargo.
    codex exec -C $Root -m $model -c "model_reasoning_effort=`"$effort`"" -s workspace-write -c 'sandbox_workspace_write.network_access=true' -o (Join-Path $logs "codex-$n.txt") $prompt
    if ($LASTEXITCODE -ne 0) { Write-Host "Stopped at #$n (index $i). Read $logs\codex-$n.txt, then go on with -From $i or -From $($i + 1)."; break }
}
