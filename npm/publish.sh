#!/usr/bin/env bash
# Publishes the directories build.mjs printed, platform packages first so the
# launcher never points at a version that does not exist yet. A version that is
# already on the registry is skipped, so a re-run after a partial failure is safe.
# Each directory reaches node as an argument, never inside the script text, and
# NPM_PUBLISH_FLAGS splits into words without glob expansion (LLM-4782).
set -euo pipefail
read -r -a publish_flags <<< "${NPM_PUBLISH_FLAGS:-}"
for dir in "$@"; do
  name="$(node -p 'require(require("path").resolve(process.argv[1], "package.json")).name' "${dir}")"
  version="$(node -p 'require(require("path").resolve(process.argv[1], "package.json")).version' "${dir}")"
  if npm view "${name}@${version}" version >/dev/null 2>&1; then
    echo "${name}@${version} is already published"
    continue
  fi
  (cd "${dir}" && npm publish --access public ${publish_flags[@]+"${publish_flags[@]}"})
done
