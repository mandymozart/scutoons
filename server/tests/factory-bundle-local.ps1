# Run from the repository root in a separate PowerShell process under scripts/heavy-lock.mjs.
[CmdletBinding()]
param()

$ErrorActionPreference = 'Stop'
function Invoke-Checked {
    param([string] $Program, [string[]] $Arguments)
    & $Program @Arguments
    if ($LASTEXITCODE -ne 0) { throw "$Program exited with $LASTEXITCODE" }
}

function Get-LocalPort([string] $Container, [string] $Port) {
    $address = Invoke-Checked 'docker' @('port', $Container, $Port)
    if ($address -notmatch '^127\.0\.0\.1:(\d+)$') { throw "Expected one loopback port for $Container" }
    return $Matches[1]
}

$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
Push-Location $root
$buildId = $null
$dbId = $null
$runId = [guid]::NewGuid().ToString('N')
$tempRoot = [IO.Path]::GetFullPath([IO.Path]::GetTempPath())
$media = Join-Path $tempRoot "scutoons-m1-$runId"
try {
    $image = Invoke-Checked 'docker' @('build', '--quiet', '--build-context', 'kit=kit', '--build-context', 'tables=server/schema/tables', '-f', 'deck/build/Dockerfile', 'deck')
    $image = @($image)[-1]
    if ($image -notmatch '^sha256:[0-9a-f]{64}$') { throw 'Expected a local build image ID' }
    $env:QR_MODULE_BUILD_TOKEN = $runId
    $buildId = Invoke-Checked 'docker' @('run', '--detach', '--rm', '-p', '127.0.0.1::7710', '-e', "MODULE_BUILD_TOKEN=$runId", '-e', 'RELAY_STATUS_URL=off', $image)
    $port = Get-LocalPort $buildId '7710/tcp'
    $env:QR_MODULE_BUILD_URL = "http://127.0.0.1:$port"
    $env:QR_DB_NAME = "m1_$($runId)_test"
    $env:QR_DB_USER = 'factory_test'
    $env:QR_DB_PASS = $runId
    $dbId = Invoke-Checked 'docker' @('run', '--detach', '--rm', '--tmpfs', '/var/lib/mysql', '-p', '127.0.0.1::3306',
        '-e', 'MARIADB_RANDOM_ROOT_PASSWORD=yes', '-e', "MARIADB_DATABASE=$env:QR_DB_NAME", '-e', "MARIADB_USER=$env:QR_DB_USER",
        '-e', "MARIADB_PASSWORD=$runId", 'mariadb:10.11.14', '--character-set-server=latin1', '--collation-server=latin1_swedish_ci', '--sql-mode=NO_ENGINE_SUBSTITUTION')
    $env:QR_DB_HOST = '127.0.0.1'
    $env:QR_DB_PORT = Get-LocalPort $dbId '3306/tcp'
    $env:QR_ASSET_STORAGE = 'local'
    $env:QR_ASSET_LOCAL_ROOT = $media
    $env:QR_CDN_URL = 'http://127.0.0.1/'
    $env:TEST_DB_NAME = $env:QR_DB_NAME
    $env:TEST_DB_HOST = $env:QR_DB_HOST
    $env:TEST_DB_PORT = $env:QR_DB_PORT
    $env:TEST_DB_USER = $env:QR_DB_USER
    $env:TEST_DB_PASS = $env:QR_DB_PASS
    $env:UPDATE_FIXTURES = $null
    [void](New-Item -ItemType Directory -Path $media)
    $deadline = (Get-Date).AddMinutes(3)
    do {
        & docker exec $dbId healthcheck.sh --connect --innodb_initialized
        if ($LASTEXITCODE -eq 0) { break }
        if ((Get-Date) -ge $deadline) { throw 'Disposable MariaDB did not become ready' }
        Start-Sleep -Seconds 2
    } while ($true)

    $php = @()
    $extensions = Invoke-Checked 'php' @('-m')
    if ($extensions -notcontains 'pdo_mysql') { $php += @('-d', 'extension=pdo_mysql') }
    if ($extensions -notcontains 'curl') { $php += @('-d', 'extension=curl') }
    $console = $php + @('server/bin/console')
    Invoke-Checked 'php' ($console + 'migrate')
    Invoke-Checked 'php' ($console + @('factory:bundle', '--seal'))
    $plan = Invoke-Checked 'php' ($console + 'factory:bundle')
    $plan | Write-Output
    $preview = ($plan -join [Environment]::NewLine) | ConvertFrom-Json
    if ($preview.installed -or $preview.counts.adopt -ne 34 -or $preview.counts.create -ne 1) { throw 'Unexpected fresh migration counts' }
    Invoke-Checked 'php' ($console + @('factory:bundle', '--apply'))
    Invoke-Checked 'docker' @('stop', $buildId) | Out-Null
    $buildId = $null
    $again = Invoke-Checked 'php' ($console + @('factory:bundle', '--apply'))
    $again | Write-Output
    $replay = ($again -join [Environment]::NewLine) | ConvertFrom-Json
    if (!$replay.installed -or $replay.counts.keep -ne 35) { throw 'Expected 35 unchanged items on replay' }
    # PHPUnit recreates only this run's dedicated *_test database.
    foreach ($setting in @('QR_DB_HOST', 'QR_DB_NAME', 'QR_DB_PORT', 'QR_DB_USER', 'QR_DB_PASS', 'QR_CDN_URL',
        'QR_ASSET_STORAGE', 'QR_ASSET_LOCAL_ROOT', 'QR_MODULE_BUILD_URL', 'QR_MODULE_BUILD_TOKEN')) {
        [Environment]::SetEnvironmentVariable($setting, $null, 'Process')
    }
    Push-Location server
    try {
        Invoke-Checked 'php' ($php + @('vendor/bin/phpunit', '--filter', 'FactoryInstallerTest'))
        Invoke-Checked 'php' ($php + @('vendor/bin/phpunit'))
        Invoke-Checked 'php' ($php + @('vendor/bin/phpstan', 'analyse', '--memory-limit=1G'))
    } finally { Pop-Location }
} finally {
    try {
        if ($dbId) { Invoke-Checked 'docker' @('stop', $dbId) | Out-Null }
    } finally {
        try {
            if ($buildId) { Invoke-Checked 'docker' @('stop', $buildId) | Out-Null }
        } finally {
            if (Test-Path -LiteralPath $media) {
                $folder = Get-Item -LiteralPath $media
                if ($folder.Name -eq "scutoons-m1-$runId" -and $folder.Parent.FullName -eq $tempRoot.TrimEnd('\','/') -and !($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                    Remove-Item -LiteralPath $folder.FullName -Recurse -Force
                }
            }
            Pop-Location
        }
    }
}
