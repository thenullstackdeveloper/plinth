#!/usr/bin/env bash
# Architectural fitness test: the core (plinth-domain) and the application layer
# (plinth-application) must NOT depend on any infrastructure crate or on
# game-specific logic.
#
# The strong guarantee comes from the workspace dependency graph (those crates
# aren't even available to domain/application, so a `use` won't compile). This
# script documents that and catches obvious leaks —imports or paths of infra
# crates— without relying on fragile substring matches.

set -euo pipefail

DIRS=(crates/plinth-domain/src crates/plinth-application/src)
# Infrastructure, serialization and OS crates that must not appear in the core,
# and the interpreter of the widgets.
FORBIDDEN='evdev|tauri|quick_xml|jsonschema|serde|serde_json|serde_yaml_ng|saphyr_parser|dirs|windows|raw_window_handle|wasmi'

status=0

# 1. Imports: `use <crate>...`
if grep -rnE "^[[:space:]]*use[[:space:]]+(${FORBIDDEN})\b" "${DIRS[@]}"; then
  echo "FAIL: the core imports an infrastructure crate (above)." >&2
  status=1
fi

# 2. Qualified paths: `<crate>::...`
if grep -rnE "(^|[^[:alnum:]_])(${FORBIDDEN})::" "${DIRS[@]}"; then
  echo "FAIL: the core uses a path from an infrastructure crate (above)." >&2
  status=1
fi

# 3. Which languages Plinth speaks, and its texts, are the application's: the
# other crates only know how a language is written and how one is chosen.
if grep -rnE '\bUiLanguage\b' crates/plinth-domain/src crates/plinth-application/src crates/plinth-infra/src; then
  echo "FAIL: a crate below plinth-tauri names the languages of Plinth (above)." >&2
  status=1
fi

if [ "$status" -eq 0 ]; then
  echo "PASS: the core is clean of infrastructure dependencies."
fi
exit "$status"
