# Unpacks a zip of package.ps1 and has gw-python play a script on the simulated game, with the Python from the zip.
# It never looks for the real game.
param([Parameter(Mandatory)][string]$Zip)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$place = Join-Path ([IO.Path]::GetTempPath()) "rust4gw-$([Guid]::NewGuid())"
$process = $null
try {
    Expand-Archive $Zip $place
    $package = Join-Path $place "Rust4GW"
    foreach ($name in "rust4gw.exe", "gw-python.exe", "python313.dll", "LICENSE", "NOTICE.md", "bots/farms/minotaurs.py", "skills/common.json") {
        if (-not (Test-Path (Join-Path $package $name))) { throw "$name is missing" }
    }

    # ctypes and ssl need files of their own next to the program
    $script = @(
        "import ctypes, os, ssl, sys"
        "def run(gw):"
        "    print('From the zip:', os.path.samefile(sys.prefix, 'Rust4GW'))"
        "    print(gw.map.name())"
    ) -join "`n"
    $bot = @{
        format = "BotsHub bot"; version = 1; name = "Test"; category = "Test"; duration = 1
        start = "ASPENWOOD_GATE_LUXON"; party = @{ team = "keep" }; fight = @{ loot = $false; chests = $false }
        script = "test.py"
    } | ConvertTo-Json
    # Not Set-Content: in Windows PowerShell it writes a mark at the beginning that JSON does not allow
    [IO.File]::WriteAllText((Join-Path $place "test.py"), $script)
    [IO.File]::WriteAllText((Join-Path $place "test.json"), $bot)

    $info = New-Object Diagnostics.ProcessStartInfo (Join-Path $package "gw-python.exe")
    $info.WorkingDirectory = $place
    $info.UseShellExecute = $false
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $process = [Diagnostics.Process]::Start($info)
    # The input stays open: once it is closed, the program stops the script
    $process.StandardInput.WriteLine((@{
        do = "start"; bot = (Join-Path $place "test.json"); game = "simulated"; client = 1
        districts = "any"; mode = "normal"; conf = (Join-Path $place "conf")
    } | ConvertTo-Json -Compress))
    $process.StandardInput.Flush()
    $reading = $process.StandardOutput.ReadToEndAsync()
    if (-not $process.WaitForExit(60000)) { throw "gw-python has not ended after 60 seconds" }
    $lines = $reading.Result
    Write-Host $lines
    $said = @($lines -split "\r?\n" | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json })
    $texts = @($said | Where-Object { $_.say -eq "message" } | ForEach-Object { $_.text })
    if ($texts -notcontains "From the zip: True") { throw "It did not use the Python from the zip" }
    if ($texts -notcontains "Aspenwood Gate Luxon") { throw "The script could not read the simulated game" }
    if ($said[-1].how -ne "finished") { throw "The run did not end well" }
    Write-Host "The zip works"
}
finally {
    if ($process -and -not $process.HasExited) { $process.Kill(); $process.WaitForExit() }
    Remove-Item $place -Recurse -Force -ErrorAction SilentlyContinue
}
