#!/usr/bin/env bash
# Writes one version into every manifest that states it. The Python and
# Kotlin packages read theirs from the Rust workspace.
set -euo pipefail
version="${1:?usage: $0 <version>}"
cd "$(dirname "$0")/.."

perl -pi -e 's/^version = "[^"]+"$/version = "'"$version"'"/; s/^(oqr = \{ path = "crates\/oqr", version = )"[^"]+"/$1"'"$version"'"/' Cargo.toml
perl -pi -e 's/(package = "oqr-wxing", path = "\.\.\/oqr-wxing", version = )"[^"]+"/$1"'"$version"'"/' crates/oqr/Cargo.toml
perl -pi -e 's#(releases/download/v)[^/]+(/OqrFFI)#${1}'"$version"'${2}#' Package.swift
perl -pi -e 's/(sh\.calvin\.oqr:oqr:)[0-9][^"]*/${1}'"$version"'/' packages/kotlin/README.md README.md
(cd packages/js && npm version "$version" --no-git-tag-version --allow-same-version >/dev/null)
cargo update --workspace --offline >/dev/null 2>&1 || cargo update --workspace >/dev/null
