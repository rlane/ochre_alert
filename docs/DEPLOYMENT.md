# Deployment

The web client and the server must come from the same commit, but they cannot be updated at the same moment, and browsers keep old pages open. So the host runs one server process per version, and each client connects to the one of its own version. Everything in `deploy/host` runs as user services of `gameserver`.

```
 browser > Tailscale Funnel :8443 > nginx :8090 ┬ /v/<commit> > $XDG_RUNTIME_DIR/ochre/<commit>.sock
                                                └ /           > …/current.sock (a symlink)
```

- **Release** (`.github/workflows/pages.yml`): builds server and client, creates the GitHub release, waits until the agent has started the server, and only then publishes the website. If the server does not come up within 15 minutes, the website stays as it was.
- **Client:** connects to `/`. If that server has another version, it tries `/v/<its own commit>`, and otherwise looks again every 10 seconds. So it also works with a single server without a router.
- **Agent** (`agent.py`, every 30 seconds): starts the server of the newest GitHub release `build-<commit>`, makes the version that the website's `version.json` names the default, and retires the others.
- **Retired server:** after 15 minutes it gets `SIGUSR1`: it refuses new lobbies, and exits after its last match. After 4 more hours it is stopped. `SIGUSR2` takes the first signal back.
- **Replays:** all versions save the replay of every match in `~/ochre/replays` (`.part` while the match runs). The oldest are deleted while less than 20% of the disk is free. A replay can only be read by a build with the same replay format and protocol version, such as the one named in its file name.
- **Website** (`scripts/assemble-site.mjs`): has the newest build at the top, and all recent builds at `/v/<commit>/`. A player who reloads during a match is sent there to rejoin.
- `server_info` is the only message that clients read from servers of other versions. Do not change its format.

| Task | How |
|---|---|
| Release | Push to `master`. Changes to documentation, tools, `ai_arena/`, `deploy/` and workflows alone only run the tests |
| Roll back | Run the *Release* workflow by hand with `rollback_to` set to the commit of an earlier release. Its server may take a minute to start, and clients wait for it |
| Update the agent or router | `./scripts/setup-server-host.sh` (also lists what root has to do once on a new host) |
| See what runs | `systemctl --user list-units 'rts-server@*'` |
| See what happened | `journalctl --user -u ochre-agent -u 'rts-server@*'` |
| Get the replays | `scp 'gameserver@ochre-alert:ochre/replays/*.oareplay' .` |
| Test an update during a match | `node tools/playtest/version-update-verify.mjs` |

At most 3 versions run at once, unless the website needs another one. If old versions still have matches, a release may have to wait and fail; run its `publish` job again later. Crashes and reboots still end the matches of that server. Whoever can push to `master` can run programs as `gameserver` on the host.
