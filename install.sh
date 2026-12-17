#!/usr/bin/env bash
# Install this checkout for local development.
set -euo pipefail

cd "$(dirname "$0")"
repo=$(pwd -P)
version=$(sed -nE 's/^version[[:space:]]*=[[:space:]]*"([0-9]+\.[0-9]+\.[0-9]+)"[[:space:]]*$/\1/p' package/typst.toml)
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "Cannot read the package version from package/typst.toml" >&2
    exit 1
fi

# Match the system data directory used by Typdoc's embedded Typst compiler.
case $(uname -s) in
    Darwin) data="$HOME/Library/Application Support" ;;
    Linux) data=${XDG_DATA_HOME:-"$HOME/.local/share"} ;;
    *) echo "This installer supports macOS and Linux." >&2; exit 1 ;;
esac
link="$data/typst/packages/local/typdoc/$version"
if [[ -e $link && ! -L $link ]]; then
    echo "Refusing to overwrite an existing file or directory at $link" >&2
    exit 1
fi

root=${CARGO_INSTALL_ROOT:-${CARGO_HOME:-"$HOME/.cargo"}}
cargo install --path . --locked --root "$root"
cli="$root/bin/typdoc"
mkdir -p "$(dirname "$link")"
if [[ ! -L $link || $(readlink "$link") != "$repo/package" ]]; then
    ln -sfn "$repo/package" "$link"
fi

# Use a fresh project outside the checkout so only the installed import works.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
(
    cd "$tmp"
    cat > manual.typ <<TYP
#import "@local/typdoc:$version": manual
#show: manual.with(title: "Typdoc installation check")
= Local package
TYP
    "$cli" build --no-playground
    grep -q '<title>Typdoc installation check</title>' web/index.html
    test -s web/manual.pdf
    cmp "$repo/package/style.css" web/_typdoc/style.css
)

echo "Installed and verified $cli"
echo "Linked $link -> $repo/package"
echo "Import with: #import \"@local/typdoc:$version\": manual"
if [[ $(command -v typdoc || true) != "$cli" ]]; then
    echo "To use this installation, put $root/bin first on PATH."
fi
