#!/usr/bin/env bash
# Writes one version into every manifest that states it. The Python and
# Kotlin packages read theirs from the Rust workspace.
set -euo pipefail
version="${1:?usage: $0 <version>}"
cd "$(dirname "$0")/.."

perl -pi -e 's/^version = "[^"]+"$/version = "'"$version"'"/; s/^(open-qr = \{ path = "crates\/open-qr", version = )"[^"]+"/$1"'"$version"'"/' Cargo.toml
perl -pi -e 's/^version = "[^"]+"$/version = "'"$version"'"/' README.md
perl -pi -e 's#(releases/download/v)[^/]+(/OpenQRFFI)#${1}'"$version"'${2}#' Package.swift
perl -pi -e 's/(sh\.calvin\.openqr:open-qr:)[0-9][^"]*/${1}'"$version"'/' packages/kotlin/README.md README.md
perl -pi -e 's/(open-qr", from: ")[0-9][^"]*/${1}'"$version"'/' README.md
(cd packages/js && npm version "$version" --no-git-tag-version --allow-same-version >/dev/null)
cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace >/dev/null
