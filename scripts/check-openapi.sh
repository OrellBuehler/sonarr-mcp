#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."
REPO="${SONARR_REPO:-Sonarr/Sonarr}"
VERSION="$(tr -d '[:space:]' < sonarr-openapi.version)"
URL="https://raw.githubusercontent.com/$REPO/$VERSION/src/Sonarr.Api.V3/openapi.json"
UPSTREAM="$(mktemp)"
trap 'rm -f "$UPSTREAM"' EXIT

if ! curl -fsSL --retry 3 -o "$UPSTREAM" "$URL"; then
	echo "::error::Could not download the spec of Sonarr $VERSION from $URL. Is sonarr-openapi.version a release tag?"
	exit 1
fi

if ! cmp -s "$UPSTREAM" sonarr-openapi.json; then
	echo "::error::sonarr-openapi.json is not the spec of Sonarr $VERSION. Run scripts/update-openapi.sh $VERSION instead of editing it."
	exit 1
fi
echo "sonarr-openapi.json is the spec of Sonarr $VERSION."
