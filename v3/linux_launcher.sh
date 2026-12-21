#!/usr/bin/env bash
# NetVision V3 — Linux launcher.
# Finds (or builds) the binary and starts it. The app asks for root itself (polkit prompt).
set -u
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

find_bin() {
    for c in \
        "$DIR/netvision" \
        "$DIR/netvision-linux-x86_64" \
        "$DIR/target/release/netvision" \
        "$DIR/../netvision"; do
        [ -f "$c" ] && { echo "$c"; return 0; }
    done
    return 1
}

BIN="$(find_bin || true)"

if [ -z "$BIN" ]; then
    echo "[NetVision] Binary not found - building from source..."
    if ! command -v cargo >/dev/null 2>&1; then
        [ -x "$HOME/.cargo/bin/cargo" ] && export PATH="$HOME/.cargo/bin:$PATH"
    fi
    if command -v cargo >/dev/null 2>&1; then
        (cd "$DIR" && cargo build --release) || { echo "[NetVision] Build failed."; exit 1; }
        BIN="$DIR/target/release/netvision"
    else
        echo "[NetVision] No binary and no Rust toolchain."
        echo "Download 'netvision-linux-x86_64' from GitHub Actions artifacts or Releases,"
        echo "put it next to this script and run it again."
        exit 1
    fi
fi

# Drives mounted noexec (NTFS/exFAT/USB) can't run binaries: copy to ~/.local/share/netvision
if [ ! -x "$BIN" ]; then
    chmod +x "$BIN" 2>/dev/null || true
fi

MOUNT_OPTS=""
if command -v findmnt >/dev/null 2>&1; then
    MOUNT_OPTS="$(findmnt -n -o OPTIONS --target "$BIN" 2>/dev/null || true)"
fi

if [ ! -x "$BIN" ] || echo ",$MOUNT_OPTS," | grep -q ",noexec,"; then
    LOCAL="$HOME/.local/share/netvision"
    mkdir -p "$LOCAL"
    cp -f "$BIN" "$LOCAL/netvision"
    chmod +x "$LOCAL/netvision"
    BIN="$LOCAL/netvision"
fi

# Recordings go next to the launcher (the app keeps them owned by you, not root).
cd "$DIR" || exit 1
exec "$BIN" "$@"
