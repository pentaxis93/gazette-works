# Vellumquay 4.2 ships on schedule

This is a hypothetical pitch. Vellumquay is an invented open-source project whose
build library turns source code into installable software. Thousands of teams
use the library, and the project runs a hosted build service for teams that
want it to do the work for them.

Vellumquay has released version 4.2 on its published quarterly schedule. Teams can
now reuse downloaded dependencies across local workspaces, saving a separate
download for each checkout. The release also fixes six reported bugs and keeps
the configuration format used by 4.1.

The release notes, tagged source and migration guide establish what ships.
A demonstration with two fresh workspaces would show readers what the shared
cache saves them. The release has been available for a day; the issue tracker
has too little experience with it to establish how upgrades fare across teams.

The story would explain what a team gets by upgrading and what it needs to
check before doing so. I would compare the cache behavior on a small project
and a large one, then follow the migration guide through an existing build.

## Headline

Vellumquay's new release lets workspaces share their downloads
