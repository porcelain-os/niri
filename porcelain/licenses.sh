#!/bin/bash
# The licenses of the crates that are a part of our programs. They ask that their text comes along.
#   porcelain/licenses.sh vendor crate... > file
# For each different text: which crates it is for, and the text. In the end those that come without one,
# with what they say their license is.
set -euo pipefail
vendor=$1
shift
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
packages=()
for crate in "$@"; do packages+=(-p "$crate"); done
cargo tree --frozen --offline -e normal --prefix none --no-dedupe -f '{p}|{l}' "${packages[@]}" |
  sed -e 's/ (proc-macro)//' -e 's/ (https[^)]*)//' | grep -v -e ' (/' -e '^$' | sort -u > "$work/crates"
mkdir "$work/texts"
while IFS='|' read -r crate license; do
  name=${crate% v*} version=${crate##* v}
  found=
  while IFS= read -r -d '' file; do
    found=1
    sum=$(sha256sum < "$file" | cut -c1-64)
    cp "$file" "$work/texts/$sum"
    echo "$name $version" >> "$work/texts/$sum.for"
  done < <(find "$vendor/$name-$version" -maxdepth 2 -type f \
    \( -iname 'licen[sc]e*' -o -iname 'copying*' -o -iname 'notice*' -o -iname 'copyright*' \) ! -name '*.rs' -print0)
  [ -n "$found" ] || echo "$name $version: $license" >> "$work/without"
done < "$work/crates"
line=$(printf '=%.0s' {1..80})
for text in "$work"/texts/*.for; do
  printf '%s\n%s\n%s\n\n' "$line" "$(sort -u "$text" | paste -sd, | sed 's/,/, /g' | fold -sw 100)" "$line"
  cat "${text%.for}"
  printf '\n\n'
done
if [ -e "$work/without" ]; then
  printf '%s\nThese come without a text of their own. What they are under:\n%s\n\n' "$line" "$line"
  cat "$work/without"
fi
