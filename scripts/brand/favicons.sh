#!/usr/bin/env bash
# SPDX-FileCopyrightText: OpenHospi
# SPDX-License-Identifier: MIT
# Writes the favicons under public/ from the brand icon assets/brand/favicon.svg:
# favicon.svg (a copy), favicon.ico (16, 32 and 48 px) and apple-touch-icon.png
# (180 px), and icon-192.png and icon-512.png for site.webmanifest. rsvg-convert renders the sizes; the .ico holds them as PNG images,
# which every browser reads since Windows Vista, packed by the few lines of
# Python below (ICO header, one 16-byte entry per image, then the images).
# It also writes public/mail/opencash-lockup.png, the light lockup 64 px tall
# for the e-mail header (MAIL_LOGO_URL), since Gmail and Outlook show no SVG,
# and opencash-lockup-dark.png beside it for mail clients in dark mode.
#
# Usage: scripts/brand/favicons.sh   (needs rsvg-convert and python3)
set -euo pipefail

root="$(git rev-parse --show-toplevel)"
svg="$root/assets/brand/favicon.svg"
out="$root/public"
tmp="$(mktemp -d)"
trap 'rm -r "$tmp"' EXIT

cp "$svg" "$out/favicon.svg"
rsvg-convert -w 180 -h 180 "$svg" -o "$out/apple-touch-icon.png"
for size in 192 512; do
  rsvg-convert -w "$size" -h "$size" "$svg" -o "$out/icon-$size.png"
done
rsvg-convert -h 64 "$root/assets/brand/opencash-lockup-light.svg" -o "$out/mail/opencash-lockup.png"
rsvg-convert -h 64 "$root/assets/brand/opencash-lockup-dark.svg" -o "$out/mail/opencash-lockup-dark.png"
for size in 16 32 48; do
  rsvg-convert -w "$size" -h "$size" "$svg" -o "$tmp/$size.png"
done

python3 - "$out/favicon.ico" "$tmp/16.png" "$tmp/32.png" "$tmp/48.png" <<'PY'
import struct, sys
target, *pngs = sys.argv[1:]
images = [open(path, 'rb').read() for path in pngs]
sizes = [16, 32, 48]
offset = 6 + 16 * len(images)
entries = b''
for size, data in zip(sizes, images):
    entries += struct.pack('<BBBBHHII', size, size, 0, 0, 1, 32, len(data), offset)
    offset += len(data)
with open(target, 'wb') as ico:
    ico.write(struct.pack('<HHH', 0, 1, len(images)) + entries + b''.join(images))
PY
