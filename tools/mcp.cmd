@echo off
rem Starts the MCP server from a copy of the newest build. Windows does not replace a program that runs, so with Claude open no
rem new one could be built otherwise. Each build has a copy of its own, named by its size and time: chats that are open keep
rem theirs, and new ones get the newest. Nothing may be printed here, because Claude reads the output.
setlocal
cd /d "%~dp0.."
if not exist target\serve mkdir target\serve 2>nul

for %%F in (target\release\mcp.exe) do set "build=%%~zF-%%~tF"
set "build=%build: =%"
set "build=%build::=%"
set "build=%build:/=%"
set "build=%build:.=%"
set "program=target\serve\mcp-%build%.exe"

if exist "%program%" goto clean

rem Into a folder of its own first, so that a second chat never starts half a copy. Only one chat can make a folder. A name with
rem %RANDOM% would not do: it is the same for all that start in the same second.
set "own="
for /l %%N in (1,1,50) do if not defined own (mkdir "target\serve\%%N.part" 2>nul && set "own=target\serve\%%N.part")
if not defined own goto older
copy /y target\release\mcp.exe "%own%\mcp.exe" >nul 2>nul
if exist "%own%\mcp.exe" if not exist "%program%" move /y "%own%\mcp.exe" "%program%" >nul 2>nul
rd /s /q "%own%" >nul 2>nul
if not exist "%program%" goto older

:clean
rem Copies of earlier builds. Those that still run cannot be deleted and stay until later.
for %%F in (target\serve\mcp*.exe) do if /i not "%%~nxF"=="mcp-%build%.exe" del /q "%%F" >nul 2>nul
goto start

:older
rem No build is there, for example while a new one is made: the last copy
for /f "delims=" %%F in ('dir /b /od target\serve\mcp*.exe 2^>nul') do set "program=target\serve\%%F"

:start
"%program%" serve "%CD%"
