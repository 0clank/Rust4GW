#!/bin/bash
# sim.sh RUNS [more options]
cd /c/Users/PC/AppData/Local/Temp/claude/s/758643839225/scratchpad/rgw
T="C:/Users/PC/Projects/Rust4GW/logs/recordings/2026-12-31_11-01-27.720_Auto Vanquish and Explore_11516.jsonl"
./target/release/mcp.exe simulate "Raisu Palace" --team "$T" "$@"
