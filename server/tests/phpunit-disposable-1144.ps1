# Disposable MariaDB + targeted PHPUnit for #1144. Run under scripts/heavy-lock.mjs from the repo root:
#   node scripts/heavy-lock.mjs run phpunit-1144 -- powershell -File server/tests/phpunit-disposable-1144.ps1
# Touches nothing shared: its own *_test database on its own container, removed (--rm) at the end.
[CmdletBinding()]
param()
# PS5 turns native stderr into NativeCommandError under 'Stop'; Continue + explicit LASTEXITCODE checks decide instead
$ErrorActionPreference = 'Continue'
function Invoke-Checked {
    param([string] $Program, [string[]] $Arguments)
    & $Program @Arguments | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with $LASTEXITCODE" }
}
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$dbId = $null
$runId = [guid]::NewGuid().ToString('N')
try {
    $env:TEST_DB_NAME = "unit_$($runId)_test"
    $env:TEST_DB_USER = 'factory_test'
    $env:TEST_DB_PASS = $runId
    $dbId = & docker run --detach --rm --tmpfs /var/lib/mysql -p '127.0.0.1::3306' `
        -e MARIADB_RANDOM_ROOT_PASSWORD=yes -e "MARIADB_DATABASE=$env:TEST_DB_NAME" -e "MARIADB_USER=$env:TEST_DB_USER" `
        -e "MARIADB_PASSWORD=$env:TEST_DB_PASS" mariadb:10.11.14 --character-set-server=utf8mb4 --collation-server=utf8mb4_bin
    if ($LASTEXITCODE -ne 0) { throw "docker run exited with $LASTEXITCODE" }
    $address = & docker port $dbId '3306/tcp'
    if ($LASTEXITCODE -ne 0 -or $address -notmatch ':(\d+)$') { throw "Expected a loopback port for $dbId" }
    $env:TEST_DB_HOST = '127.0.0.1'
    $env:TEST_DB_PORT = $Matches[1]
    $deadline = (Get-Date).AddMinutes(3)
    do {
        try { & docker exec $dbId healthcheck.sh --connect --innodb_initialized 2>$null | Out-Null } catch {}
        if ($LASTEXITCODE -eq 0) { break }
        if ((Get-Date) -ge $deadline) { throw 'Disposable MariaDB did not become ready' }
        Start-Sleep -Seconds 2
    } while ($true)
    $php = @()
    $extensions = & php -m
    if ($extensions -notcontains 'pdo_mysql') { $php += @('-d', 'extension=pdo_mysql') }
    Push-Location (Join-Path $root 'server')
    try {
        & php ($php + @('vendor/bin/phpunit', '--filter', 'CatalogDocsTest|ExtendedLibraryApiTest|PresetLibraryApiTest'))
        if ($LASTEXITCODE -ne 0) { throw "phpunit exited with $LASTEXITCODE" }
    } finally { Pop-Location }
} finally {
    if ($dbId) { & docker stop $dbId | Out-Null }
}
Write-Output 'phpunit-disposable-1144: PASS'
