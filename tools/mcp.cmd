@echo off
rem Starts the MCP server from a copy. Windows does not replace a program that runs, so with Claude open no new one could be
rem built otherwise. While another server uses the copy it stays as it is. Nothing may be printed here: Claude reads the output.
cd /d "%~dp0.."
if not exist target\serve mkdir target\serve
copy /y target\release\mcp.exe target\serve\mcp.exe >nul 2>nul
target\serve\mcp.exe serve "%CD%"
