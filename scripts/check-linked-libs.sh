#!/usr/bin/env bash
# Fail when a binary links a library a user's machine may not have.
#
# macOS: only system libraries (/usr/lib, /System) are allowed; anything else
# (e.g. Homebrew's /opt/homebrew/opt/openssl@3) is missing on a bare system.
# WebKit is a system framework.
# Linux: the web view comes from the system (WebKitGTK, GTK), so those are
# expected; OpenSSL must not be linked directly (its soname differs between
# distributions). Only the binary's own NEEDED entries are checked: ldd would
# also list what WebKitGTK itself pulls in.
#
# Usage: scripts/check-linked-libs.sh <binary>
set -euo pipefail

bin="$1"
case "$(uname -s)" in
  Darwin)
    otool -L "$bin"
    bad=$(otool -L "$bin" | tail -n +2 | grep -vE '^[[:space:]]*(/usr/lib/|/System/)' || true)
    ;;
  Linux)
    readelf -d "$bin" | grep NEEDED
    bad=$(readelf -d "$bin" | grep NEEDED | grep -E 'lib(ssl|crypto)\.' || true)
    ;;
  *)
    echo "nothing to check on $(uname -s)"
    exit 0
    ;;
esac

# Linux, with MAX_GLIBC set (release builds): the binary must not need a glibc
# newer than that, or it won't start on the distributions still using an older
# one ("version `GLIBC_2.xx' not found").
if [ "$(uname -s)" = Linux ] && [ -n "${MAX_GLIBC:-}" ]; then
  needed=$(objdump -T "$bin" | grep -o 'GLIBC_[0-9.]*' | sed 's/GLIBC_//' | sort -uV | tail -n 1)
  echo "glibc needed: ${needed:-none} (at most $MAX_GLIBC)"
  if [ -n "$needed" ] && [ "$(printf '%s\n%s\n' "$needed" "$MAX_GLIBC" | sort -V | tail -n 1)" != "$MAX_GLIBC" ]; then
    echo "::error::$bin needs glibc $needed, newer than $MAX_GLIBC: build it on an older system"
    exit 1
  fi
fi

if [ -n "$bad" ]; then
  echo "::error::$bin links libraries users may not have:"
  echo "$bad"
  exit 1
fi
echo "OK: no unexpected library linked"
