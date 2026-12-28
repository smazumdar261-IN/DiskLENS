#!/usr/bin/env bash
# DiskLENS UI lint: bans the APIs that caused real rendering bugs.
# Usage: scripts/lint-ui.sh [dir]      (default: src/ui)
# Exit code 1 if any ERROR is found; WARNs are for review.
set -u
dir="${1:-src/ui}"
errors=0
# The kit files define/document the banned APIs on purpose.
skip='^[^:]*/(glass|layout_kit|viz)\.rs:'
comment='^[^:]*:[0-9]+:[[:space:]]*//'

scan() { # level pattern message [path-filter-regex]
  local level="$1" pat="$2" msg="$3" filter="${4:-.}" hits
  hits=$(grep -rnE --include='*.rs' "$pat" "$dir" 2>/dev/null \
        | grep -Ev "$skip" | grep -Ev "$comment" | grep -E "$filter" || true)
  if [ -n "$hits" ]; then
    echo "[$level] $msg"
    echo "$hits" | sed 's/^/    /'
    [ "$level" = "ERROR" ] && errors=$((errors + 1))
  fi
}

scan ERROR 'from_rgba_unmultiplied|to_srgba_unmultiplied' \
  'Translucent colour via the unmultiplied helper renders ~8x too bright. Use glass::with_alpha.'
scan ERROR 'circle_stroke' \
  'circle_stroke draws OUTSIDE its radius in egui 0.30. Use viz::ring_gauge / ring_stroke (centred arc).'
scan ERROR '\.strong\(\)' \
  'RichText::strong() does not embolden. Use layout_kit type styles (semibold font).'
scan WARN 'request_repaint\(\)' \
  'Unconditional request_repaint() burns CPU when idle. Only while an animation is running.'
scan WARN '[[:space:]]ui\.heading\(|RichText::new|painter\(\)\.text\(|ui\.label\(' \
  'Raw text on a restyled page is invisible to the layout audit. Use layout_kit helpers.' \
  '/(about|home|history|overview|volumes|modal)[^:]*\.rs:'

if [ "$errors" -gt 0 ]; then
  echo "FAILED: $errors error rule(s) violated."
  exit 1
fi
echo "lint-ui: no errors."
