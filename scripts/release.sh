#!/bin/bash
# Shivir release for macOS arm64. Set the version in package.json and src-tauri/tauri.conf.json first.
#   scripts/release.sh build               signed app, zip and update feed in src-tauri/target/shivir-release
#   scripts/release.sh publish <notes.md>  GitHub release from what `build` made, at the pushed HEAD
# Installed apps accept only updates signed with SHIVIR_UPDATER_KEY: lose it and they can never update again.
set -euo pipefail
cd "$(dirname "$0")/.."

repo=khan-umirzakoff/shivir
version=$(jq -r .version src-tauri/tauri.conf.json)
tag=shivir-v$version
out=src-tauri/target/shivir-release
macos=src-tauri/target/release/bundle/macos

case "${1:-}" in
build)
  [ "$(jq -r .version package.json)" = "$version" ] || { echo "package.json and tauri.conf.json versions differ" >&2; exit 1; }
  key=${SHIVIR_UPDATER_KEY:-$HOME/.config/khan-agent-profiles/shivir-updater.secret}
  TAURI_SIGNING_PRIVATE_KEY=$(cat "$key")
  export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=
  rm -rf "$out" "$macos/Shivir.app.tar.gz" "$macos/Shivir.app.tar.gz.sig"
  bun run tauri build --bundles app
  mkdir -p "$out"
  ditto -c -k --keepParent "$macos/Shivir.app" "$out/Shivir-macOS-arm64.zip"
  cp "$macos/Shivir.app.tar.gz" "$out/"
  jq -n --arg v "$version" --arg sig "$(cat "$macos/Shivir.app.tar.gz.sig")" \
    --arg url "https://github.com/$repo/releases/download/$tag/Shivir.app.tar.gz" \
    '{version: $v, platforms: {"darwin-aarch64": {signature: $sig, url: $url}}}' >"$out/latest.json"
  (cd "$out" && shasum -a 256 Shivir-macOS-arm64.zip Shivir.app.tar.gz >SHA256SUMS.txt)
  ls -l "$out"
  ;;
publish)
  [ "$(jq -r .version "$out/latest.json")" = "$version" ] || { echo "run build for $version first" >&2; exit 1; }
  gh release create "$tag" -R "$repo" --target "$(git rev-parse HEAD)" --title "Shivir $version" --notes-file "$2" \
    "$out/Shivir-macOS-arm64.zip" "$out/Shivir.app.tar.gz" "$out/latest.json" "$out/SHA256SUMS.txt"
  ;;
*)
  sed -n '2,5p' "$0" >&2
  exit 1
  ;;
esac
