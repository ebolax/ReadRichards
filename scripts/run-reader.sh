#!/bin/bash
# Cargo also invokes the runner for tests. Keep their diagnostics intact.
if [[ ${1##*/} != readrichards ]]; then
    exec "$@"
fi

binary=$1
shift
logs=${READRICHARDS_RAW_LOGS:-0}
args=()
for arg in "$@"; do
    if [[ $arg == --logs ]]; then
        logs=1
    else
        args+=("$arg")
    fi
done

# Redirect both streams before AppKit and PDFKit initialize.
if [[ $logs != 1 ]]; then
    exec >/dev/null 2>&1
fi
exec "$binary" "${args[@]}"
