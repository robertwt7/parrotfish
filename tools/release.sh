#!/usr/bin/env bash
# For the owner: sets the version, checks everything, and after a yes tags it and pushes. GitHub
# builds the rest.
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1#v}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Say which version: make release VERSION=0.1.0" >&2; exit 1; }
[ "$(git branch --show-current)" = main ] || { echo "Releases are made from main." >&2; exit 1; }
[ -z "$(git status --porcelain)" ] || { echo "Commit or put away your changes first." >&2; exit 1; }
if git rev-parse -q --verify "refs/tags/v$version" >/dev/null; then echo "v$version exists already." >&2; exit 1; fi

sed -i.old "s/^version = \".*\"/version = \"$version\"/" Cargo.toml
sed -i.old "s/^  \"version\": \".*\"/  \"version\": \"$version\"/" package.json
rm -f Cargo.toml.old package.json.old
make check

echo
git log --format='  %s' "$(git describe --tags --abbrev=0 2>/dev/null || git rev-list --max-parents=0 HEAD)..HEAD"
read -r -p "Release $version with these changes? It is public at once. [y/N] " yes
[[ $yes = [yY]* ]] || { git checkout Cargo.toml Cargo.lock package.json; exit 1; }
if ! git diff --quiet; then
  git add Cargo.toml Cargo.lock package.json
  git commit -m "Release $version"
fi
git tag -a "v$version" -m "Parrotfish $version"
git push origin main "v$version"
echo "GitHub is building it now: https://github.com/robertwt7/parrotfish/actions"
