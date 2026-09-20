# Dedicated identity assessment — 2026-09-20

**Not ready to deploy.** Verdict applies to clean commit `cf88fe18ff7a20a66b584583b7ffde185704f3fc`, reviewed against base `4632d612f650953f3b73665567db1e42fcf3e6bf`.

The approach is sufficient and proportionate: one dedicated rootless container, one persistent Gazette profile, and a two-file public projection for the existing operator. Image reuse is reasonable; no new agent runtime, credential mounts, publication repository, or platform-wide qualification is needed.

Five blocking fixes remain:

1. **The pinned image lacks the node executable.** [Quadlet line 16](/var/home/core/src/.orca-worktrees/weforge-gazette/babbie-gaz1/recipes/gazette/quadlets/gazette-node.container:16) selects `/opt/p93/bin/radicle-node`. Babbie has the exact pinned image, ID `4b8440eebfd50e51efad0169aa3c146d8f1e85840ed875e75f45dae676b99998`, but executing that path in the existing container using that image fails with “executable file … not found.” The [image builder](/var/home/core/src/.orca-worktrees/weforge-gazette/babbie-gaz1/recipes/orca/p93_orca/supply.py:341) extracts only `rad` and `git-remote-rad` from the Radicle archive. Declare delivery of the pinned node binary, build the resulting image, and update both image references. Verify `radicle-node --version` and `--help` against that exact image. No controller restart is necessary.

2. **First provisioning cannot create the store.** [Apply line 37](/var/home/core/src/.orca-worktrees/weforge-gazette/babbie-gaz1/recipes/gazette/apply:37) runs unprivileged directory creation. On Babbie, `/var/mnt/stores` is root-owned `0755`, has no granting ACL, and is not writable by `core`; `gazette` does not exist. Declare narrowly scoped creation of `/var/mnt/stores/gazette` owned by `core:core`, mode `0700`, before unprivileged initialization. Verify fresh preparation and repeated preparation preserve the same identity.

3. **Boot activation and the documented start command are incorrect.** The Quadlet has no `[Install]` section, while [README line 28](/var/home/core/src/.orca-worktrees/weforge-gazette/babbie-gaz1/recipes/gazette/README.md:28) uses `enable --now` on a generated service. Add `[Install]` with `WantedBy=default.target`; use `systemctl --user start gazette-node.service`. Quadlet generates enablement from that section. [Podman documentation](https://docs.podman.io/en/latest/markdown/podman-systemd.unit.5.html#enabling-unit-files). Babbie already has `Linger=yes`. Verify generation and the resulting `default.target` dependency; describe preparation accurately as configuring future automatic startup without starting immediately.

4. **Export rejects symlinks too late.** [Exporter lines 22–43](/var/home/core/src/.orca-worktrees/weforge-gazette/babbie-gaz1/recipes/gazette/export-public:22) resolve the destination before checking its root, then create/chmod directories before checking `keys`. Temporary-fixture reproduction showed:
   - A root symlink succeeds and writes into its target.
   - A `keys` symlink is rejected, but its target changes from `0700` to `0755` first.

   Validate the supplied destination and relevant existing directories before mutation. Canonicalize the private-store boundary consistently. Add regression checks requiring rejection without changes to target contents or permissions.

5. **The store override disagrees with the runtime mount.** [Apply line 17](/var/home/core/src/.orca-worktrees/weforge-gazette/babbie-gaz1/recipes/gazette/apply:17) accepts `GAZETTE_STORE`, but the installed Quadlet always mounts `/var/mnt/stores/gazette/radicle`. An override can provision/export one identity while the service uses another location. The simplest repair is to reject noncanonical production stores; alternatively render and verify one consistent path throughout. Cover this behavior explicitly.

Fresh verification: five Gazette contract tests and the health-render fixtures passed through `tests/run`; Babbie’s Quadlet dry-run generated the expected command. SELinux is enforcing, the proposed private volume uses `:Z`, port 8777 is free, and the Tailscale address matches. Existing tests do not detect the five issues above.

After repairs and assessment of the replacement commit, the deployment sequence is:

```sh
# On Babbie as core, from the repaired, reviewed checkout:
recipes/gazette/apply
systemctl --user cat gazette-node.service
systemctl --user start gazette-node.service
systemctl --user is-active gazette-node.service
podman inspect gazette-node
podman exec gazette-node /opt/p93/bin/rad self --did
podman exec gazette-node /opt/p93/bin/rad self --alias
podman exec gazette-node /opt/p93/bin/rad node status
recipes/gazette/export-public /var/home/core/src/.gazette-radicle-public
```

Read back the generated boot dependency, image ID, sole profile mount, ownership/MCS labels, and exported file list. In the operator session, verify the exported profile returns the same DID and alias and contains no private key. These are the remaining narrow live checks for this identity prerequisite.

No source edits, deployment, profile creation, delegation, or runtime management were performed.

## Repair verification

Accepted. No blocking repair regressions found in `d733d03` over base `cf88fe1`.

Verified:

1. `Containerfile` layers `radicle-node` onto the pinned immutable base. `apply` verifies archive SHA-256, builds with `--pull=never --network=none`, checks `radicle-node --version`, and uses the resulting image ID for both Quadlet and auth. Host evidence confirms image `sha256:677eafcd…e60e4c4`, Radicle `1.10.2`.
2. Store creation uses narrowly scoped `sudo install`, owner `core`, mode `0700`, before unprivileged key creation.
3. Quadlet has `Pull=never` and `[Install] WantedBy=default.target`; preparation reloads but does not start. Documentation uses `start`, not `enable --now`.
4. Export validates root and `keys` symlinks before mutation; regression tests preserve target permissions/content.
5. Noncanonical `GAZETTE_STORE` exits before host checks or other operations.

`tests/run -q` independently passed all 152 tests; `git diff --check` and shell syntax checks pass. The current worktree is clean. The retained complexity—one image layer, one private profile, and a public-only projection—is justified by the node binary gap and identity boundary.

Remaining live checks, not performed here:

```sh
# On Babbie as core, from the reviewed Ops checkout:
GAZETTE_RADICLE_ARCHIVE=/path/to/radicle-1.10.2-x86_64-unknown-linux-musl.tar.xz \
  recipes/gazette/apply

systemctl --user cat gazette-node.service
systemctl --user list-dependencies default.target
systemctl --user start gazette-node.service
systemctl --user is-active gazette-node.service
podman inspect gazette-node
podman exec gazette-node /opt/p93/bin/rad self --did
podman exec gazette-node /opt/p93/bin/rad self --alias
podman exec gazette-node /opt/p93/bin/rad node status
recipes/gazette/export-public /var/home/core/src/.gazette-radicle-public
```

Read back the exact image ID, `core:core`/`0700` store ownership, SELinux MCS labels, sole private-store mount, default-target dependency, and exported file list. Confirm the public projection yields the same DID/alias and contains no private key. A reboot remains explicitly untested.
