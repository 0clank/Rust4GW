#!/usr/bin/env bash
# Keeps a session or agent from ending its turn with uncommitted changes.
input=$(cat)

# Asked once already in this turn: let it end, so that it cannot go on forever
case "$input" in
	*'"stop_hook_active":true'* | *'"stop_hook_active": true'*) exit 0 ;;
esac

# An agent works in its own worktree: look there, not where the session started
dir=$(printf '%s' "$input" | sed -n 's/.*"cwd" *: *"\([^"]*\)".*/\1/p' | sed 's/\\\\/\//g')
[ -n "$dir" ] && [ -d "$dir" ] && cd "$dir"

changes=$(git status --porcelain 2>/dev/null) || exit 0
[ -z "$changes" ] && exit 0

{
	echo "There are uncommitted changes in $(pwd):"
	echo "$changes" | head -20
	echo "Commit what you changed, by file name, as CLAUDE.md says. Leave changes that are not yours alone and tell the user."
} >&2
exit 2
