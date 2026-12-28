@echo off
rem Builds what is missing, starts the website and opens it in the browser. Close this window to stop it.
cd /d "%~dp0"
if not exist "..\..\target\release\mcp.exe" (
  echo Building the simulation. This takes a few minutes the first time.
  cargo build -p mcp --release --manifest-path "..\..\Cargo.toml" || goto failed
)
rem Quick when nothing has changed since the last time
call npm install || goto failed
call npm run dev -- --open
goto :eof

:failed
echo The website could not be started. The lines above say why.
pause
