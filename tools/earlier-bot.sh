#!/usr/bin/env bash
# Puts the repository as it is now, with all changes that are not committed, into a folder beside it, but with the bot of version
# 0.1.0 or 0.2.0. See docs/versions.md.
#
#   tools/earlier-bot.sh [VERSION] [FOLDER]
set -euo pipefail

cd "$(dirname "$0")/.."
version=0.1.0
if [[ ${1:-} =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    version=$1
    shift
fi
# The commit that made the bot of 0.2.0 into that of 0.3.0, see docs/versions.md
newest=1a264da9
# The commits of 0.1.0 and 0.2.0
from=95ba16b699f4
to=ffd4b3b068a3
# Later commits that only made the bot of 0.2.0 faster, the newest first. They are taken out before
faster=(9f2ff04a1417)
# Later commits for what no earlier bot does and that change the same lines, the newest first. They are taken out before everything else
later=(33ff325b17ee 8f5490f75336 8603c3f4fe15 d4c9755257d7 e3b0934c4257 32a9f4c72c44)
folder=${1:-../Rust4GW-$version}
# What the simulated bot consists of. The simulated game is not in here, so it stays as it is now
bot=(crates/gw-engine crates/gw-json apps/mcp/src/simulate.rs skills)
# Where the third of them is now. All of these commits are from before it was moved
moved_from=apps/mcp/src/simulate.rs
moved_to=crates/gw-simulate/src/lib.rs

fail() {
    echo "$*" >&2
    exit 1
}
[[ $version = 0.1.0 || $version = 0.2.0 ]] || fail "There is no way back to version $version, only to 0.1.0 and 0.2.0."

# A file in there says that the folder is from here, so that nothing else is overwritten
note() {
    git -C "$folder" rev-parse --path-format=absolute --git-path earlier-bot
}
if [ -e "$folder" ] && { [ ! -e "$folder/.git" ] || [ ! -e "$(note)" ]; }; then
    fail "$folder is something else, and is left as it is."
fi

for commit in "$newest" "$from" "$to" "${faster[@]}" "${later[@]}"; do
    git cat-file -e "$commit^{commit}" 2>/dev/null || fail "This clone has no commit $commit. Get it with: git fetch --unshallow origin main"
done

# Everything is put together in an index of its own. So nothing changes here, and in the folder only files that are different
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
cp "$(git rev-parse --git-path index)" "$scratch/index"
export GIT_INDEX_FILE=$scratch/index
git add --all
take_out() {
    git diff --binary "$1" "$2" -- "${bot[@]}" | sed -E "/^(diff --git|---|\+\+\+) /s#$moved_from#$moved_to#g" >"$scratch/change"
    if ! git apply --cached --reverse --3way "$scratch/change" 2>"$scratch/said"; then
        grep -v "cleanly" "$scratch/said" >&2
        fail "The bot has changed since then, and these changes do not fit to $version."
    fi
}
# Changes a file with a command of sed
change() {
    local blob
    blob=$(git show ":$1" | sed "$2" | git hash-object -w --stdin)
    git update-index --cacheinfo "100644,$blob,$1"
}
for commit in "${later[@]}"; do
    take_out "$commit^" "$commit"
done
take_out "$newest^" "$newest"
if [ "$version" = 0.1.0 ]; then
    for commit in "${faster[@]}"; do
        take_out "$commit^" "$commit"
    done
    # Of what this changed in the simulation, only the lines that tell the bot where foes are belong to the bot. The others are about where
    # a party comes in, so they are the simulated game
    bot=(crates/gw-engine crates/gw-json skills)
    take_out "$from" "$to"
    change "$moved_to" "/^ *let known_foes = /d; /^ *choices.known_foes = /d"
fi
change Cargo.toml "s/^version = \".*\"$/version = \"$version\"/"
tree=$(git write-tree)
unset GIT_INDEX_FILE

if [ ! -e "$folder" ]; then
    git worktree add --quiet --detach --no-checkout "$folder" HEAD
    touch "$(note)"
fi
git -C "$folder" read-tree --reset -u "$tree"
echo "The bot of version $version is in $folder"
