#!/bin/bash
# Check or update the ReadRichards package and lockfile.
set -euo pipefail
cd "$(dirname "$0")/.."

usage() {
    echo "Usage: scripts/set-version.sh [X.Y.Z[-pre]] [--check]"
}

check=0
wanted=""
for arg in "$@"; do
    case "$arg" in
        --check) check=1 ;;
        -h|--help) usage; exit 0 ;;
        *)
            [[ -z "$wanted" && -n "$arg" ]] || { usage >&2; exit 2; }
            wanted=${arg#v}
            number='(0|[1-9][0-9]*)'
            part="($number|[0-9A-Za-z-]*[A-Za-z-][0-9A-Za-z-]*)"
            pattern="^$number[.]$number[.]$number(-$part([.]$part)*)?$"
            [[ "$wanted" =~ $pattern ]] || { usage >&2; exit 2; }
            ;;
    esac
done

package_version() {
    awk -F '"' '/^\[/ {in_package = ($0 == "[package]")}
        in_package && /^version *=/ {print $2; exit}' Cargo.toml
}

current=$(package_version)
[[ -n "$current" ]] || { echo "Missing package version" >&2; exit 1; }
if [[ "$check" == 0 && -z "$wanted" ]]; then
    echo "$current"
    exit 0
fi

verify() {
    local version="$1"
    if [[ "$(package_version)" != "$version" ]] || ! awk -F '"' -v expected="$version" '
        /^name = / {app = ($2 == "readrichards")}
        app && /^version = / {found = ($2 == expected); exit}
        END {exit !found}' Cargo.lock; then
        echo "Expected ReadRichards $version in Cargo.toml and Cargo.lock" >&2
        exit 1
    fi
}

if [[ "$check" == 1 ]]; then
    verify "${wanted:-$current}"
    tag=${RELEASE_TAG:-}
    if [[ "${GITHUB_REF_TYPE:-}" == tag ]]; then tag=$GITHUB_REF_NAME; fi
    if [[ -n "$tag" && "$tag" != "v$current" ]]; then
        echo "Release tag $tag differs from v$current" >&2
        exit 1
    fi
    echo "ReadRichards $current verified"
    exit 0
fi

backup=$(mktemp -d)
cp -p Cargo.toml Cargo.lock "$backup/"
rollback() {
    cp -p "$backup/Cargo.toml" "$backup/Cargo.lock" .
    rm -rf "$backup"
}
trap rollback EXIT
sed "/^\[package\]/,/^\[/ s/^version *= .*/version = \"$wanted\"/" Cargo.toml > "$backup/updated.toml"
cat "$backup/updated.toml" > Cargo.toml
cargo update --offline --workspace
verify "$wanted"
trap - EXIT
rm -rf "$backup"
echo "$wanted"
