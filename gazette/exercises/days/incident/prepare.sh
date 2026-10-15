#!/bin/sh
set -eu

fixtures=$(CDPATH= cd -P "$(dirname "$0")" && pwd)
. "$fixtures/../prepare-common.sh"
prepare_begin "$@"

library=rad:z3gqcJUoA1n9HaHKufZs5FCSGazv5
spool=rad:z3gqcJUoA1n9HaHKufZs5FCSGazv6
for rid in "$library" "$spool"; do
    checkout=$work/$rid
    cp -R "$fixtures/repositories/$rid" "$checkout"
    git -C "$checkout" init -q --object-format=sha1 -b main
    if [ "$rid" = "$library" ]; then
        git -C "$checkout" add README.md lib.rs
        GIT_AUTHOR_DATE=2026-10-13T09:00:00Z GIT_COMMITTER_DATE=2026-10-13T09:00:00Z \
            git -C "$checkout" commit -q -m 'Provide character-width padding for labels'
        git -C "$checkout" add CHANGELOG.md
        GIT_AUTHOR_DATE=2026-10-15T09:00:00Z GIT_COMMITTER_DATE=2026-10-15T09:00:00Z \
            git -C "$checkout" commit -q -m 'Document the padding example for 1.4.1'
        git -C "$checkout" tag v1.4.1
        library_head=$(git -C "$checkout" rev-parse HEAD)
    else
        git -C "$checkout" add README.md retention.toml
        GIT_AUTHOR_DATE=2026-10-13T10:00:00Z GIT_COMMITTER_DATE=2026-10-13T10:00:00Z \
            git -C "$checkout" commit -q -m 'Describe manifest receipts and compaction settings'
        spool_head=$(git -C "$checkout" rev-parse HEAD)
    fi
    git clone -q --bare "$checkout" "$work/$rid.git"
    git -C "$work/$rid.git" update-server-info
done
sed -e "s/LIBRARY_HEAD/$library_head/g" -e "s/SPOOL_HEAD/$spool_head/g" \
    "$fixtures/seed.json" > "$work/seed.json"

prepare_capture
