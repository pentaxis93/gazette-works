# Public trial hosting assessment — 2026-09-20

**Do not deploy `674b16a`.** It creates releases that Caddy cannot traverse. The concurrent repair in `9828bd1` fixes that defect and passed my focused checks. One installation-procedure correction remains before deployment.

1. **Release permissions — fixed in `9828bd1`.**  
   At `674b16a`, `mkdtemp()` creates staging with mode `0700`, and activation preserves that mode when renaming it into `releases/`. I reproduced successful activation with an unreadable release directory. The repair normalizes validated directories to `0755`, including under umask `077`, while leaving uploads private during validation. I reviewed that repair and its regression test.

2. **Authorized-key SELinux labeling — remaining blocker.**  
   The new enrollment instructions run `restorecon` under the publication tree’s `httpd_sys_content_t` mapping. Live `matchpathcon` confirms that this labels `authorized_keys` as web content. A read-only policy query showed `sshd_t` denied reading that type and permitted reading `ssh_home_t`. Add this persistent exception **after installation and before the documented key-label restoration**:

   ```sh
   sudo semanage fcontext -a -t ssh_home_t '/var/www/gazette/\.ssh(/.*)?'
   sudo restorecon -RF /var/www/gazette/.ssh
   sudo matchpathcon -V /var/www/gazette/.ssh/authorized_keys
   ```

   Use `-m` instead of `-a` when updating an existing identical rule. Put this step in the maintained runbook and update applicable extracted-command coverage. Verify an actual key login afterward.

The restricted shell’s `--root` repair is correct: it accepts the publisher’s exact `/var/www/gazette` argument, rejects alternate or duplicate roots, and executes a fixed executable without evaluating shell syntax. Conditional activation, directory locking, manifest/hash validation, immutable existing-release comparison, and inspection agree with Gazette’s publisher and uncertainty-reconciliation flow.

The key must carry **`restrict`**. Live SSH configuration permits forwarding; the login shell alone cannot prevent it. OpenSSH documents that `restrict` disables forwarding, PTY allocation, and user startup files. [OpenSSH authorization options](https://man.openbsd.org/sshd.8#restrict)

For the controller, the installation sequence is:

```sh
# On weforge, inside the clean, reviewed, complete Ops Git checkout:
git status --short
git rev-parse HEAD
git submodule status --recursive

sudo host/radicle/install-tooling --check --source "$PWD"
sudo host/radicle/install-tooling --source "$PWD"
```

Use the repaired reviewed revision, preserve the pinned submodule `ee9d119c1722a2b94b32db7da929c00c8b581755`, and **omit `--initial-desired`** on this existing host.

Then enroll the dedicated public key using the new runbook procedure, with the SELinux correction above:

```sh
ssh-keygen -lf /var/tmp/gazette-delivery.pub
sudo install -d -o root -g root -m 0755 /var/www/gazette/.ssh

python3 - <<'PY'
from pathlib import Path
key = Path('/var/tmp/gazette-delivery.pub').read_text().strip()
assert len(key.splitlines()) == 1 and key.split()[0] == 'ssh-ed25519'
Path('/var/tmp/gazette-authorized-key').write_text('restrict ' + key + '\n')
PY

sudo install -o root -g root -m 0644 \
  /var/tmp/gazette-authorized-key \
  /var/www/gazette/.ssh/authorized_keys

sudo semanage fcontext -a -t ssh_home_t '/var/www/gazette/\.ssh(/.*)?'
sudo restorecon -RF /var/www/gazette/.ssh
```

Configure the publisher’s SSH alias to select the dedicated key and verified host key. Do not add a forced-command string invoking `delivery-shell`: this implementation expects OpenSSH to invoke it as the account’s login shell.

Verify through that actual key:

```sh
ssh -o BatchMode=yes gazette@weforge \
  /usr/local/libexec/weforge-seed/gazette-publish inspect \
  --root /var/www/gazette

# Must be refused:
ssh -o BatchMode=yes gazette@weforge id
ssh -o BatchMode=yes gazette@weforge \
  gazette-publish inspect --root /tmp/other
```

Also verify forwarding is refused. After DNS points to the VPS:

```sh
sudo caddy validate --config /etc/weforge-seed/Caddyfile --adapter caddyfile
sudo systemctl reload caddy
```

After the approved first publication, verify HTTPS manifest/article bytes, Caddy’s actual read access and SELinux labels, and seed Explorer/API/raw/Git continuity. Confirm durable subscriptions retain their pre-install hash:

```text
49709e72148325b4374b6f88a3c52068c5fe7b1cfb975dd4a6289321a4742a95
```

**Source-procedure gap:** the documented example checkout location `/var/lib/weforge-seed-source` does not exist on the host. The controller must transfer a complete clean Git checkout with reachable commit objects and the pinned submodule—not a `git archive` or a copied worktree whose `.git` points back to this machine. Record the transport/reconstruction commands, reviewed Ops revision, submodule revision, and required `rad://` submodule origin. Any Radicle retrieval must select an explicit profile.

Evidence and limits:

- Independently passed 15 Gazette tests after repair, 26 installer tests, and 7 topology tests.
- Supplied logs completed: 159 Ops tests and 72 Gazette tests passed.
- Live inspection confirmed enforcing SELinux, active Caddy/node/HTTPD, unchanged seed Caddy configuration, and durable Commons/Gazette subscriptions.
- Existing integration tests bypass real SSH authentication and the separate Caddy identity; their success does not establish those deployment boundaries.
- No edits, deployment, delegation, or runtime actions were performed by me.

The design is proportionate: one restricted operation, immutable directories, a lock, an atomic pointer, and the existing installer/Caddy suffice. No platform or scheduler is needed. After correcting key labeling and completing the concrete source-transfer procedure, the repaired contribution is ready for controlled deployment and live verification.

Controller disposition: the installer now owns the persistent ssh_home_t exception, and the runbook verifies its installed label. The source checkout is reconstructed on the VPS from retained Git bundles, including the pinned submodule and its required Radicle origin. Live checks follow installation.

## Installer repair assessment

Assessment: scoped sysusers repair is correct and ready for controlled retry.

- The failure came from `systemd-sysusers --root /` scanning all FCOS declarations. Both live install and `--check` now share `initialize_gazette_delivery()` and pass only `etc/sysusers.d/weforge-gazette.conf`; no other sysusers invocation exists. [installer](/var/home/core/src/.orca-worktrees/weforge-gazette/ops-gaz1/host/radicle/install-tooling:604)
- The regression test fails against the former broad call and verifies every recorded sysusers invocation ends in the Gazette declaration. Focused test passed locally; supplied full installer result is 26/26. [test](/var/home/core/src/.orca-worktrees/weforge-gazette/ops-gaz1/tests/test_radicle_tooling_install.py:280)
- `ssh_home_t` is a correct persistent, more-specific exception after the Gazette-wide `httpd_sys_content_t` mapping; it preserves Caddy access to publication content while permitting `sshd` to read `authorized_keys`. The installer ordering and test coverage confirm both mappings. [SELinux mappings](/var/home/core/src/.orca-worktrees/weforge-gazette/ops-gaz1/host/radicle/install-tooling:64) [runbook](/var/home/core/src/.orca-worktrees/weforge-gazette/ops-gaz1/host/radicle/README.md:126)

Caveats / blockers for a full live retry:

1. Commit the two scoped-repair files first: the documented installation procedure requires a clean, reviewed source checkout.
2. The known `/boot` health failure remains outside this repair, but it can still abort a successful installer run: if the health timer was active, the installer starts `host-health.service`; a failure triggers compensation. Do not repair the disk issue under this assignment—have the host owner resolve or explicitly handle that operational gate before expecting full installation success.
3. Do not reconcile accounts merely from the “Creating …” log lines. They do not establish a committed transaction. The observed absent `gazette` account and unchanged subscriptions support that no Gazette delivery state remains, but do not prove or disprove incidental FCOS account-file residue. Before acceptance, perform a read-only audit of the specific logged accounts and local account databases; remove nothing unless a concrete residual difference is established and separately authorized.

The restored tooling/Caddy configuration and active Caddy/node/httpd are consistent with the failed-install compensation. No source or host changes were made during this assessment.

Controller resolution: repair committed at `ea2060d`; publisher authorized rollback-deployment cleanup, which restored health. Retry installed tooling `97281673a371a1713ecc`. Account-database audit found only Gazette additions versus the pre-install backups. Real SSH inspection succeeded; general commands, alternate roots and forwarding were refused. Trusted HTTPS and seed-route continuity passed. Detailed host evidence is in the Ops contribution `88893ca`, `host/evidence/gazette-public-trial.md`.
