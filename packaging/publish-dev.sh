#!/bin/bash
set -euo pipefail
export LC_ALL=C
version=$1
folder=$2
commit=$(git rev-parse HEAD)
page=https://github.com/$GH_REPO/commit/$commit
notes=$(mktemp)
trap 'rm "$notes"' EXIT

mapfile -t packages < <(find "$folder" -type f ! -name 'releases.*.json' ! -name '*-unsigned.apk')
mapfile -t feeds < <(find "$folder" -type f -name 'releases.*.json')
if [ ${#packages[@]} -eq 0 ]; then
    echo "there are no packages in $folder" >&2
    exit 1
fi

if ! gh release view dev > /dev/null 2>&1; then
    gh release create dev --target "$commit" --prerelease --title "Kova dev" --notes "The first dev build is on its way."
fi
old=$(gh release view dev --json assets --jq '.assets[].name')
gh release upload dev "${packages[@]}" --clobber
if [ ${#feeds[@]} -gt 0 ]; then
    gh release upload dev "${feeds[@]}" --clobber
fi
# GitHub can refuse this after a newer push changed the workflows. The notes still name the right commit.
if ! gh api --method PATCH "repos/$GH_REPO/git/refs/tags/dev" -f sha="$commit" -F force=true > /dev/null; then
    echo "::warning::The dev tag could not be moved to $commit"
fi
{
    echo "Built from commit [\`${commit:0:7}\`]($page) on main, released $(date -u '+%Y-%m-%d %H:%M') UTC."
    echo
    git log -1 --format='> %s'
    echo
    echo "Every change on main replaces this build. Things can break."
} > "$notes"
gh release edit dev --prerelease --latest=false --title "Kova $version" --notes-file "$notes"

new=$(printf '%s\n' "${packages[@]}" "${feeds[@]}" | xargs -d '\n' -n 1 basename)
while read -r name; do
    if [ -n "$name" ] && ! grep -Fxq -- "$name" <<< "$new"; then
        gh release delete-asset dev "$name" --yes
    fi
done <<< "$old"
