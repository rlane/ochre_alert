"""Run with: python3 -m unittest discover -s deploy/host"""

import hashlib
import json
import os
import tempfile
import unittest
import urllib.error
from pathlib import Path

import agent

A, B, C, D = ("a" * 12, "b" * 12, "c" * 12, "d" * 12)


class Host:
    """A pretend host, website and release page."""

    def __init__(self, root):
        self.home, self.run = root / "home", root / "run"
        self.run.mkdir()
        self.offered = self.live = None
        self.online = True
        self.bad_checksum = False
        self.up = {}  # commit -> signals received
        self.time = 1000.0

    def fetch(self, url):
        if not self.online:
            raise urllib.error.URLError("offline")
        if url.endswith("version.json"):
            commit = self.offered
        elif "/info/refs" in url:
            return self.branches()
        else:
            commit = url.split("build-")[1].split("/")[0]
        if commit is None:
            raise urllib.error.HTTPError(url, 404, "not found", {}, None)
        binary = commit.encode()
        if url.endswith("rts-server"):
            return binary + (b"!" if self.bad_checksum else b"")
        return json.dumps(
            {"commit": commit, "server_sha256": hashlib.sha256(binary).hexdigest()}
        ).encode()

    def branches(self):
        """As GitHub sends it. Other branches have names that are almost the same."""
        refs = [("e", "HEAD"), ("e", "refs/heads/alive"), ("e", "refs/heads/live-2")]
        lines = [f"{c * 40} {name}" for c, name in refs]
        if self.live:
            lines.append(f"{self.live.ljust(40, '0')} refs/heads/live")
        lines.append(f"{'e' * 40} refs/tags/live")
        lines = [f"{len(line) + 5:04x}{line}\n" for line in lines]
        return ("001e# service=git-upload-pack\n0000" + "".join(lines) + "0000").encode()

    def systemctl(self, verb, *args):
        if verb == "list-units":
            return "".join(f"rts-server@{c}.service loaded active running x\n" for c in self.up)
        commit = args[-1].removeprefix("rts-server@").removesuffix(".service")
        if verb == "start":
            assert (self.home / "versions" / commit / "rts-server").exists()
            self.up[commit] = []
        elif verb == "stop":
            del self.up[commit]
        elif verb == "kill":
            self.up[commit].append(args[0].removeprefix("--signal=SIG"))
        return ""

    def ask_version(self, path):
        return path.stem if path.stem in self.up else None

    def tick(self, secs=30):
        self.time += secs
        agent.Agent(
            self.home, self.run, self.fetch, self.systemctl, self.ask_version, lambda: self.time
        ).tick()

    def default(self):
        return Path(os.readlink(self.run / "current.sock")).stem


class AgentTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.host = Host(Path(tmp.name))
        agent.log = lambda message: None

    def publish(self, commit):
        self.host.live = commit
        self.host.tick()
        self.host.offered = commit
        self.host.tick()

    def test_a_release_runs_before_the_website_offers_it(self):
        self.publish(A)
        self.host.live = B
        self.host.tick()
        self.assertEqual(set(self.host.up), {A, B})
        self.assertEqual(self.host.default(), A)
        self.host.offered = B
        self.host.tick()
        self.assertEqual(self.host.default(), B)
        self.assertEqual(self.host.up[A], [])

    def test_an_old_version_drains_after_the_grace_period_and_stops_in_the_end(self):
        self.publish(A)
        self.publish(B)
        self.host.tick(agent.GRACE_SECS - 60)
        self.assertEqual(self.host.up[A], [])
        self.host.tick(60)
        self.assertEqual(self.host.up[A], ["USR1"])
        self.host.tick(agent.MAX_DRAIN_SECS)
        self.assertEqual(set(self.host.up), {B})
        self.assertEqual(self.host.up[B], [])

    def test_moving_the_live_branch_back_rolls_back(self):
        self.publish(A)
        self.publish(B)
        self.host.tick(agent.GRACE_SECS)
        self.host.live = A
        self.host.tick()
        self.assertEqual(self.host.up[A], ["USR1", "USR2"])
        self.assertEqual(self.host.default(), B)
        self.host.offered = A
        self.host.tick()
        self.assertEqual(self.host.default(), A)
        self.assertEqual(self.host.up[A], ["USR1", "USR2"])
        del self.host.up[A]  # A crash that systemd gave up on, or an exit just before SIGUSR2.
        self.host.tick()
        self.assertIn(A, self.host.up)

    def test_without_a_live_branch_only_the_offered_version_runs(self):
        self.host.offered = A
        self.host.tick()
        self.assertEqual(set(self.host.up), {A})
        self.assertEqual(self.host.default(), A)

    def test_nothing_changes_while_the_website_is_away(self):
        self.publish(A)
        self.host.online = False
        self.host.tick(agent.GRACE_SECS)
        self.assertEqual(self.host.up, {A: []})
        # A reboot forgets the processes and sockets.
        self.host.up = {}
        (self.host.run / "current.sock").unlink()
        self.host.tick()
        self.assertEqual(self.host.default(), A)

    def test_a_server_from_before_the_agent_stays_the_default(self):
        self.host.ask_version = lambda path: path.stem
        (self.host.run / "current.sock").symlink_to(f"{D}.sock")
        self.host.tick()
        self.assertEqual(self.host.default(), D)

    def test_refuses_damaged_binaries_and_bad_names(self):
        self.host.bad_checksum = True
        self.publish(A)
        self.assertEqual(self.host.up, {})
        self.host.bad_checksum = False
        self.host.live = self.host.offered = "../../evil"
        self.host.tick()
        self.assertEqual(set(self.host.up), {A})

    def test_limits_the_number_of_versions_but_not_for_the_offered_one(self):
        for commit in (A, B, C):
            self.publish(commit)
        self.host.live = D
        self.host.tick()
        self.assertNotIn(D, self.host.up)
        self.host.offered = D
        self.host.tick()
        self.assertEqual(self.host.default(), D)

    def test_deletes_old_binaries(self):
        for i in range(10):
            self.publish(f"{i:012x}")
            self.host.tick(agent.GRACE_SECS + agent.MAX_DRAIN_SECS)
        self.host.tick()
        self.assertEqual(len(list((self.host.home / "versions").iterdir())), 1 + agent.KEEP_VERSIONS)


if __name__ == "__main__":
    unittest.main()
