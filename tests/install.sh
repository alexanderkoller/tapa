#!/usr/bin/env bash
# Exercise the installer without writing to the user's installed packages.
set -euo pipefail

cd "$(dirname "$0")/.."
repo=$(pwd -P)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
export CARGO_HOME=${CARGO_HOME:-"$HOME/.cargo"}
export RUSTUP_HOME=${RUSTUP_HOME:-"$HOME/.rustup"}
export CARGO_INSTALL_ROOT="$tmp/cargo root"
export HOME="$tmp/isolated home"
export XDG_DATA_HOME="$HOME/data"
case $(uname -s) in
    Darwin) data="$HOME/Library/Application Support" ;;
    Linux) data="$XDG_DATA_HOME" ;;
    *) exit 1 ;;
esac
mkdir -p "$HOME"
cd "$HOME"
"$repo/install.sh"
test -x "$CARGO_INSTALL_ROOT/bin/typdoc"
parent="$data/typst/packages/local/typdoc"
links=("$parent"/*)
[[ ${#links[@]} == 1 ]]
link=${links[0]}
[[ $(readlink "$link") == "$repo/package" ]]

# A checkout that moved leaves a dangling link.
ln -sfn "$tmp/old checkout" "$link"
"$repo/install.sh"
[[ $(readlink "$link") == "$repo/package" ]]

# A package installed by copying must be left intact.
unlink "$link"
mkdir "$link"
echo keep > "$link/marker"
if "$repo/install.sh" >"$tmp/conflict.log" 2>&1; then
    echo "Expected installation to refuse an existing directory" >&2
    exit 1
fi
grep -q 'Refusing to overwrite' "$tmp/conflict.log"
grep -qx keep "$link/marker"
echo "Local installation checks passed"
