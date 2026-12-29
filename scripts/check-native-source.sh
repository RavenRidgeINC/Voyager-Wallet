#!/usr/bin/env bash
# Inspect tracked paths, including workspace packages outside the main app.
set -euo pipefail
shopt -s lastpipe
bad=0
git ls-files -z | while IFS= read -r -d '' file; do
    case "/${file,,}" in
        *.js|*.jsx|*.mjs|*.cjs|*.ts|*.tsx|*.mts|*.cts|*.vue|*.svelte|*/node_modules/*|*/package.json|*/package-lock.json|*/npm-shrinkwrap.json|*/yarn.lock|*/pnpm-lock.yaml|*/bun.lock|*/bun.lockb|*/deno.json|*/deno.jsonc)
            printf 'Unexpected JavaScript source or package metadata %q\n' "$file" >&2
            bad=1 ;;
    esac
done
exit "$bad"
