#!/usr/bin/env bash
# Draw the application icon from a command, so it can be regenerated rather than being a binary
# nobody can reproduce. Run from the repository root:
#
#   crates/ui/icons/make-icon.sh
#
# A waveform on a dark square: the same thing the interface itself shows.
set -eu
here="$(dirname "$(realpath "$0")")"
size=512
points=""
for i in $(seq 0 4 $size); do
  # Two cycles of a sine, with a smaller ripple on top, so the glyph reads as a waveform rather
  # than as a plain sine. Scaled to the middle two thirds of the square.
  y=$(awk -v x="$i" -v s="$size" 'BEGIN {
        t = x / s;
        v = 0.62 * sin(2 * 3.14159265 * 2 * t) + 0.22 * sin(2 * 3.14159265 * 6 * t);
        printf "%.1f", s/2 - v * s * 0.30;
      }')
  points="$points $i,$y"
done
convert -size ${size}x${size} xc:'#141821' \
  -stroke '#4d8dff' -strokewidth 22 -fill none -draw "polyline$points" \
  "$here/icon.png"
echo "wrote $here/icon.png"
