#!/usr/bin/env python3
"""Runs the game server versions that players need, side by side.

Called every 30 seconds by ochre-agent.timer. Each time it compares what runs with what should:

- The release of the commit that the branch `live` is at, so that it is ready before the website
  offers it. The release workflow waits for that. It is reachable at /v/<commit> only.
- The version that the website offers, according to its version.json. This one is also at /.
- Older versions until their matches are over. After a grace period, for players whose browser
  still has the old page, they take no new matches and exit after the last one.

Moving `live` back to an older commit therefore rolls the server back as well.
"""

import hashlib
import json
import os
import re
import shutil
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

SITE = "https://rlane.github.io/ochre_alert"
REPO = "https://github.com/rlane/ochre_alert"
RELEASES = f"{REPO}/releases"
# What `git ls-remote` asks for. Unlike the API, it allows a request every 30 seconds.
BRANCHES = f"{REPO}/info/refs?service=git-upload-pack"

COMMIT = re.compile(r"[0-9a-f]{12}")
UNIT = re.compile(r"rts-server@([0-9a-f]{12})\.service")

GRACE_SECS = 15 * 60  # GitHub Pages lets browsers cache a page for 10 minutes.
MAX_DRAIN_SECS = 4 * 3600
MAX_RUNNING = 3
KEEP_VERSIONS = 3
MAX_DOWNLOAD_BYTES = 200 * 1024 * 1024


def log(message):
    print(message, flush=True)


def fetch(url):
    with urllib.request.urlopen(url, timeout=30) as response:
        data = response.read(MAX_DOWNLOAD_BYTES + 1)
    if len(data) > MAX_DOWNLOAD_BYTES:
        raise ValueError(f"{url} is too large")
    return data


def site_version(data):
    return json.loads(data)["commit"]


def live_branch(data):
    found = re.search(rb"([0-9a-f]{40}) refs/heads/live[\n\0]", data)
    if not found:
        raise ValueError("there is no branch `live`")
    return found[1][:12].decode()


def systemctl(*args):
    """Returns the output, or None if the command failed."""
    result = subprocess.run(["systemctl", "--user", *args], capture_output=True, text=True)
    return result.stdout if result.returncode == 0 else None


def ask_version(path):
    """The commit that the server at a socket says it was built from, or None."""
    request = (
        "GET / HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
        "Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
    )
    data = b""
    try:
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(5)
            sock.connect(str(path))
            sock.sendall(request.encode())
            while len(data) < 65536:
                chunk = sock.recv(4096)
                if not chunk:
                    return None
                data += chunk
                found = re.search(rb'"git_commit":"([0-9a-f]{12})', data)
                if found:
                    return found[1].decode()
    except OSError:
        pass
    return None


class Agent:
    def __init__(self, home, run, fetch=fetch, systemctl=systemctl, ask_version=ask_version, now=time.time):
        self.versions = home / "versions"
        self.state = home / "state"
        self.run_dir = run
        self.fetch = fetch
        self.systemctl = systemctl
        self.ask_version = ask_version
        self.now = now()
        self.versions.mkdir(parents=True, exist_ok=True)
        self.state.mkdir(parents=True, exist_ok=True)

    def tick(self):
        # Without an answer, everything stays as it was. After a reboot that starts the version
        # that players had last.
        offered = self.look_up("offered", f"{SITE}/version.json", site_version)
        live = self.look_up("live", BRANCHES, live_branch)
        if offered:
            self.ensure_running(offered, must=True)
            self.make_default(offered)
        if live and live != offered:
            self.ensure_running(live, must=False)
        default = self.default()
        for commit in self.running():
            if commit in (offered, live, default):
                self.keep(commit)
            else:
                self.retire(commit)
        self.delete_old_versions({offered, live, default})

    def look_up(self, name, url, parse):
        """The commit that `parse` finds in the answer from `url`, or the last known one."""
        known = self.state / name
        try:
            commit = parse(self.fetch(url))
            if not COMMIT.fullmatch(commit):
                raise ValueError(f"bad commit {commit!r}")
        except urllib.error.HTTPError as err:
            if err.code != 404:  # 404: nothing published yet.
                log(f"{url}: {err}")
        except (OSError, ValueError, KeyError, TypeError) as err:
            log(f"{url}: {err}")
        else:
            if not known.exists() or known.read_text() != commit:
                log(f"{name} version is now {commit}")
                known.write_text(commit)
        return known.read_text() if known.exists() else None

    def running(self):
        out = self.systemctl(
            "list-units", "--plain", "--no-legend", "--state=active,activating", "rts-server@*.service"
        )
        return UNIT.findall(out or "")

    def ensure_running(self, commit, must):
        running = self.running()
        if commit in running or self.ask_version(self.socket(commit)) == commit:
            return
        if not must and len(running) >= MAX_RUNNING:
            log(f"{commit} has to wait: {len(running)} versions are running already")
            return
        try:
            self.install(commit)
        except (OSError, ValueError, KeyError) as err:
            log(f"cannot install {commit}: {err}")
            return
        log(f"starting {commit}")
        self.systemctl("reset-failed", self.unit(commit))
        if self.systemctl("start", self.unit(commit)) is None:
            log(f"cannot start {commit}")

    def install(self, commit):
        target = self.versions / commit
        if (target / "rts-server").exists():
            return
        base = f"{RELEASES}/download/build-{commit}"
        release = json.loads(self.fetch(f"{base}/release.json"))
        if release["commit"] != commit:
            raise ValueError(f"the release is for {release['commit']}")
        binary = self.fetch(f"{base}/rts-server")
        if hashlib.sha256(binary).hexdigest() != release["server_sha256"]:
            raise ValueError("wrong checksum")
        partial = self.versions / f"{commit}.partial"
        shutil.rmtree(partial, ignore_errors=True)
        partial.mkdir()
        (partial / "rts-server").write_bytes(binary)
        (partial / "rts-server").chmod(0o755)
        shutil.rmtree(target, ignore_errors=True)
        partial.rename(target)

    def default(self):
        try:
            return Path(os.readlink(self.run_dir / "current.sock")).stem
        except OSError:
            return None

    def make_default(self, commit):
        if self.default() == commit:
            return
        # Right after a start this may fail, and the next call gets another chance.
        if self.ask_version(self.socket(commit)) != commit:
            log(f"{commit} does not answer yet")
            return
        link = self.run_dir / "next.sock"
        link.unlink(missing_ok=True)
        link.symlink_to(f"{commit}.sock")
        link.replace(self.run_dir / "current.sock")
        log(f"{commit} is now the default")

    def keep(self, commit):
        marker = self.marker(commit)
        if marker.exists():
            log(f"{commit} is needed again")
            self.systemctl("kill", "--signal=SIGUSR2", self.unit(commit))
            marker.unlink()

    def retire(self, commit):
        marker = self.marker(commit)
        if not marker.exists():
            log(f"{commit} is out of date")
            marker.write_text(str(self.now))
        age = self.now - float(marker.read_text())
        if age >= GRACE_SECS + MAX_DRAIN_SECS:
            log(f"stopping {commit}, although it may still have matches")
            self.systemctl("stop", self.unit(commit))
        elif age >= GRACE_SECS:
            # Every time, because the server forgets it if it crashes and restarts.
            self.systemctl("kill", "--signal=SIGUSR1", self.unit(commit))

    def delete_old_versions(self, needed):
        running = self.running()
        for marker in self.state.glob("retired-*"):
            if marker.name.removeprefix("retired-") not in running:
                marker.unlink()
        unused = [d for d in self.versions.iterdir() if d.name not in needed and d.name not in running]
        unused.sort(key=lambda d: d.stat().st_mtime, reverse=True)
        for old in unused[KEEP_VERSIONS:]:
            shutil.rmtree(old)

    def marker(self, commit):
        """Holds the time since when nobody needs the version any more."""
        return self.state / f"retired-{commit}"

    def socket(self, commit):
        return self.run_dir / f"{commit}.sock"

    def unit(self, commit):
        return f"rts-server@{commit}.service"


if __name__ == "__main__":
    Agent(Path.home() / "ochre", Path(os.environ["XDG_RUNTIME_DIR"]) / "ochre").tick()
    sys.exit(0)
