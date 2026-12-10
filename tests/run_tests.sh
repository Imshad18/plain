#!/bin/sh
# Runs the Plain test programs and compares their output.
cd "$(dirname "$0")"
PLAIN=${PLAIN:-../target/release/plain}
status=0
for f in *.plain; do
  name="${f%.plain}"
  [ -f "$name.expected" ] || continue
  if "$PLAIN" run "$f" 2>&1 | diff -u "$name.expected" - >/dev/null; then
    echo "pass  $f"
  else
    echo "FAIL  $f"
    "$PLAIN" run "$f" 2>&1 | diff -u "$name.expected" -
    status=1
  fi
done
exit $status
