#!/usr/bin/env bash
# Fails unless the installed boltffi CLI is the version pinned for the `boltffi` crate: the
# generated bindings and the runtime crate must come from the same release (plan §9).
set -euo pipefail
cd "$(dirname "$0")/.."

pinned=$(sed -n 's/^boltffi = "=\([0-9.]*\)".*/\1/p' Cargo.toml)
if [ -z "$pinned" ]; then
    echo "❌ No exact boltffi version (boltffi = \"=x.y.z\") in mobile/Cargo.toml" >&2
    exit 1
fi
if ! command -v boltffi > /dev/null; then
    echo "❌ boltffi CLI missing: cargo install boltffi_cli --version $pinned --locked" >&2
    exit 1
fi
installed=$(boltffi --version | awk '{print $2}')
if [ "$installed" != "$pinned" ]; then
    echo "❌ boltffi CLI $installed, crate pinned at $pinned:" \
        "cargo install boltffi_cli --version $pinned --locked --force" >&2
    exit 1
fi
echo "✅ boltffi CLI $installed"
