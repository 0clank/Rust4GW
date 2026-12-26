#!/usr/bin/env bash
# Puts the repository as it is now, with all changes that are not committed, into a folder beside it, but with the bot of version
# 0.1.0. See docs/versions.md.
#
#   tools/earlier-bot.sh [FOLDER]
set -euo pipefail

cd "$(dirname "$0")/.."
version=0.1.0
next=0.2.0
# The commits of both, see docs/versions.md
from=55613079be0a
to=579660fdc25b
# Later commits that only made the bot of the next version faster, the newest first. They are taken out before
faster=(96894428df65)
folder=${1:-../Rust4GW-$version}
# What the simulated bot consists of. The simulated game is not in here, so it stays as it is now
bot=(crates/gw-engine crates/gw-json apps/mcp/src/simulate.rs)

fail() {
    echo "$*" >&2
    exit 1
}

# A file in there says that the folder is from here, so that nothing else is overwritten
note() {
    git -C "$folder" rev-parse --path-format=absolute --git-path earlier-bot
}
if [ -e "$folder" ] && { [ ! -e "$folder/.git" ] || [ ! -e "$(note)" ]; }; then
    fail "$folder is something else, and is left as it is."
fi

for commit in "$from" "$to" "${faster[@]}"; do
    git cat-file -e "$commit^{commit}" 2>/dev/null || fail "This clone has no commit $commit. Get it with: git fetch --unshallow origin main"
done

# Everything is put together in an index of its own. So nothing changes here, and in the folder only files that are different
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cp "$(git rev-parse --git-path index)" "$scratch/index"
export GIT_INDEX_FILE=$scratch/index
git add --all
take_out() {
    git diff --binary "$1" "$2" -- "${bot[@]}" >"$scratch/change"
    if ! git apply --cached --reverse --3way "$scratch/change" 2>"$scratch/said"; then
        grep -v "cleanly" "$scratch/said" >&2
        fail "The bot has changed since version $next, and these changes do not fit to $version."
    fi
}
for commit in "${faster[@]}"; do
    take_out "$commit^" "$commit"
done
take_out "$from" "$to"
manifest=$(git show :Cargo.toml | sed "s/^version = \".*\"$/version = \"$version\"/" | git hash-object -w --stdin)
git update-index --cacheinfo "100644,$manifest,Cargo.toml"
tree=$(git write-tree)
unset GIT_INDEX_FILE

if [ ! -e "$folder" ]; then
    git worktree add --quiet --detach --no-checkout "$folder" HEAD
    touch "$(note)"
fi
git -C "$folder" read-tree --reset -u "$tree"
echo "The bot of version $version is in $folder"
