#!/usr/bin/env bash
# Verify the actual Cargo archive locally without uploading it.
set -euo pipefail

cd "$(dirname "$0")/.."
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

cargo package --locked --allow-dirty --no-verify --target-dir "$tmp"
tar -xzf "$tmp"/package/typdoc-*.crate -C "$tmp"
crate=("$tmp"/typdoc-*)
expected="typdoc ${crate[0]##*/typdoc-}"
actual=$(cargo run --locked --manifest-path "${crate[0]}/Cargo.toml" --target-dir "$PWD/target/package-check" -- --version)
if [[ $actual != "$expected" ]]; then
    echo "Expected '$expected' from the packaged CLI, got '$actual'" >&2
    exit 1
fi
echo "Packaged CLI reports $actual"
