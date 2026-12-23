# Builds everything a user needs into target/package/Rust4GW-<Name>.zip: all programs in apps/, gw-python with its Python,
# the bots and the rules for skills. Only on Windows. The workflow "Release" runs it for each tag.
param([string]$Name = "test")

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

# The last Python 3.13 that python.org has built for Windows. The checksum is from
# https://www.python.org/downloads/release/python-31317/
$PythonVersion = "3.13.17"
$PythonSum = "9e35319bffedab8b36ad44d8f377cb4f1733bcec257a0b6d04d94f01486ddb38"

function Invoke-Cargo {
    & cargo @args
    if ($LASTEXITCODE -ne 0) { throw "cargo $($args[0]) has failed" }
}

$root = Split-Path $PSScriptRoot
Push-Location $root
try {
    # Each folder in apps/ is a program, so a new one needs no change here
    $packages = (Invoke-Cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json).packages
    $folder = Join-Path $root "apps"
    $apps = @($packages | Where-Object { (Split-Path (Split-Path $_.manifest_path)) -eq $folder })
    if ($apps.Count -eq 0) { throw "There are no programs in $folder" }
    $programs = @($apps.targets | Where-Object { $_.kind -contains "bin" } | ForEach-Object { $_.name })

    # In two steps, so that nothing of Python gets into the apps: see docs/python.md
    $env:PYO3_NO_PYTHON = "1"
    $chosen = @($apps | ForEach-Object { "-p"; $_.name })
    Invoke-Cargo build --release --locked --bins @chosen
    $built = Join-Path $root "target/release"
    $output = Join-Path $root "target/package"
    if (Test-Path $output) { Remove-Item $output -Recurse -Force }
    # Always the same name: a new version can be unpacked over the old one, and `conf` stays
    $package = Join-Path $output "Rust4GW"
    New-Item $package -ItemType Directory | Out-Null
    foreach ($program in $programs) { Copy-Item (Join-Path $built "$program.exe") $package }
    Invoke-Cargo build --release --locked -p gw-python --features interpreter
    Copy-Item (Join-Path $built "gw-python.exe") $package

    $python = Join-Path $output "python.zip"
    $url = "https://www.python.org/ftp/python/$PythonVersion/python-$PythonVersion-embed-amd64.zip"
    Invoke-WebRequest $url -OutFile $python -UseBasicParsing
    $sum = (Get-FileHash $python -Algorithm SHA256).Hash
    if ($sum -ne $PythonSum) { throw "Python has the checksum $sum instead of $PythonSum" }
    Expand-Archive $python $package
    Remove-Item $python

    Copy-Item bots, skills, world, LICENSE, NOTICE.md $package -Recurse

    $zip = Join-Path $output "Rust4GW-$Name.zip"
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [IO.Compression.ZipFile]::CreateFromDirectory($package, $zip, "Optimal", $true)
    Write-Host "Programs: $($programs -join ', '), gw-python"
    Write-Host "Made $zip"
}
finally {
    Pop-Location
}
