#!/usr/bin/env bash
# Cross-compile Laika for Windows from WSL2 and launch it on Windows.
#   dev    debug build with UI hot reload (restart after changing Rust code)
#   build  release .exe with the UI bundled in
#   run    build, then launch it
set -euo pipefail
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-msvc

# Run from a Windows folder, not the \\wsl.localhost network share.
launch() {
  local base dir
  base=$(cd /mnt/c && cmd.exe /c 'echo %LOCALAPPDATA%' 2>/dev/null | tr -d '\r')
  [ -n "$base" ] || { echo "Can't find the Windows LOCALAPPDATA folder" >&2; exit 1; }
  dir="$(wslpath "$base")/laika-dev"
  mkdir -p "$dir"
  cp "$1" "$dir/$2" || { echo "Copy failed. Is Laika still running?" >&2; exit 1; }
  (cd "$dir" && "./$2")
}

build() {
  (cd app && npx tauri build --no-bundle --runner cargo-xwin --target "$target")
}

case "${1:-}" in
  dev)
    cargo xwin build -p laika --target "$target"
    (cd app && exec node_modules/.bin/vite) &
    vite=$!
    trap 'kill "$vite" 2>/dev/null || true' EXIT
    until curl -so /dev/null http://127.0.0.1:1420; do
      kill -0 "$vite" 2>/dev/null || { echo "Vite failed to start" >&2; exit 1; }
      sleep 0.2
    done
    launch "target/$target/debug/laika.exe" laika-debug.exe
    ;;
  build) build ;;
  run)
    build
    launch "target/$target/release/laika.exe" laika.exe
    ;;
  *) echo "Usage: $0 dev|build|run" >&2; exit 2 ;;
esac
