@echo off
rem Builds what is missing, starts the build editor and opens it in the browser. Close this window to stop it.
cd /d "%~dp0"
if not exist "..\..\target\release\mcp.exe" (
  echo Building the simulation. This takes a few minutes the first time.
  cargo build -p mcp --release --manifest-path "..\..\Cargo.toml" || goto failed
)
if not exist node_modules (
  call npm install || goto failed
)
call npm run dev -- --open
goto :eof

:failed
echo The build editor could not be started. The lines above say why.
pause
