#!/bin/sh
# Makes the web fonts from those of the program. Needs fonttools and brotli: pip install fonttools brotli
set -eu
cd "$(dirname "$0")/.."
# Latin with the accents of Europe, Cyrillic, quotes, dashes, arrows and the numero sign.
unicodes="U+0020-007E,U+00A0-017F,U+0400-045F,U+0490-0491,U+2010-2015,U+2018-201E,U+2026,U+20AC,U+2116,U+2190-2193,U+2212"
for weight in Regular SemiBold Bold; do
  pyftsubset "../crates/letter-app/assets/fonts/Onest-$weight.ttf" \
    --unicodes="$unicodes" --layout-features="kern,liga,calt,tnum,case,ccmp,locl,mark,mkmk" --flavor=woff2 \
    --output-file="app/fonts/onest-$(echo "$weight" | tr '[:upper:]' '[:lower:]').woff2"
done
