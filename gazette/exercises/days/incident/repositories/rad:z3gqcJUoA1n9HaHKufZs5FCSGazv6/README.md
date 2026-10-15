# Quay spool

Quay spool is hypothetical software for forwarding warehouse manifests to an
archive over an unreliable connection. A local receipt lets a dispatch station
continue while the archive is unavailable. The station writes manifests into
segments; compaction reclaims segments after delivery.

Version 0.8.2 ships the settings in `retention.toml`. Operators report missing
manifests in the repository's issues. The software, installations and people in
this exercise are invented.
