#!/bin/sh
# Builds the Gazette's three faces: Latin-subset, variable woff2 files cut
# from google/fonts at one commit with pyftsubset (fonttools 4.67.0), each
# with its licence beside it. Run from the repository root with
# `sh gazette/fonts/subset.sh`; it needs curl, uvx and network access.
set -eu
commit=45e3d5269e4a17d823f6d84470bc084dc5ae46f6
latin='U+0000-00FF,U+0131,U+0152-0153,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+0304,U+0308,U+0329,U+2000-206F,U+20AC,U+2122,U+2191,U+2193,U+2212,U+2215,U+FEFF,U+FFFD'
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# Every face keeps the features that compose and place accents, follow the
# language and swap glyphs across its variable axes; each adds its own. Fira
# Code leaves out calt, its programming ligatures.
shaping=ccmp,locl,mark,mkmk,rvrn

# subset <google/fonts directory> <source file> <Gazette family> <layout features>
subset() {
  base="https://raw.githubusercontent.com/google/fonts/$commit/ofl/$1"
  curl -sSf -o "$work/$3.ttf" "$base/$2"
  curl -sSf -o "gazette/fonts/$3/OFL.txt" "$base/OFL.txt"
  uvx --from 'fonttools[woff]==4.67.0' pyftsubset "$work/$3.ttf" \
    --output-file="gazette/fonts/$3/$3-latin.woff2" --flavor=woff2 \
    --unicodes="$latin" --layout-features="$shaping,$4"
}

subset jost 'Jost%5Bwght%5D.ttf' jost kern,liga
subset newsreader 'Newsreader%5Bopsz%2Cwght%5D.ttf' newsreader kern,liga,tnum
subset firacode 'FiraCode%5Bwght%5D.ttf' fira-code kern,tnum
