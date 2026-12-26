#!/usr/bin/env bash
# Build Laika in WSL2 and launch it on Windows. To only build it, use `npm run linux:build`.
#   dev    debug build with UI hot reload (restart after changing Rust code)
#   run    release build with the UI bundled in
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
  run)
    (cd app && npm run linux:build)
    launch "target/$target/release/laika.exe" laika.exe
    ;;
  *) echo "Usage: $0 dev|run" >&2; exit 2 ;;
esac
