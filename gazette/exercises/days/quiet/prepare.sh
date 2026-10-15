#!/bin/sh
set -eu

fixtures=$(CDPATH= cd -P "$(dirname "$0")" && pwd)
. "$fixtures/../prepare-common.sh"
prepare_begin "$@"

rid=rad:z3gqcJUoA1n9HaHKufZs5FCSGazv7
checkout=$work/$rid
cp -R "$fixtures/repositories/$rid" "$checkout"
git -C "$checkout" init -q --object-format=sha1 -b main
git -C "$checkout" add README.md
GIT_AUTHOR_DATE=2026-10-14T10:00:00Z GIT_COMMITTER_DATE=2026-10-14T10:00:00Z \
    git -C "$checkout" commit -q -m 'Document route filenames containing spaces'
docs_head=$(git -C "$checkout" rev-parse HEAD)
git clone -q --bare "$checkout" "$work/$rid.git"
git -C "$work/$rid.git" update-server-info
sed "s/DOCS_HEAD/$docs_head/g" "$fixtures/seed.json" > "$work/seed.json"

prepare_capture
