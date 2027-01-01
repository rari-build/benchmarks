#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

version="$1"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]]; then
  echo "Not a rari version: $version" >&2
  exit 1
fi

sed -i.bak -E "s/^(    rari: ).*/\1^$version/" pnpm-workspace.yaml
rm pnpm-workspace.yaml.bak
pnpm install --no-frozen-lockfile --config.minimum-release-age=0

installed="$(node -p "JSON.parse(require('fs').readFileSync('apps/rari/node_modules/rari/package.json')).version")"
if [[ "$installed" != "$version" ]]; then
  echo "Asked for rari $version but got $installed" >&2
  exit 1
fi
