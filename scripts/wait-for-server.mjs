#!/usr/bin/env node
// Waits until a game server of a certain version is up.
// usage: node scripts/wait-for-server.mjs <wss://host> <commit> [seconds]     (needs Node.js 22)
const [host, commit, seconds = '900'] = process.argv.slice(2);
if (!commit) {
  console.error('usage: wait-for-server.mjs <wss://host> <commit> [seconds]');
  process.exit(2);
}
const url = `${host}/v/${commit}`;

/** What the server at `url` says it was built from. */
function askVersion() {
  return new Promise((resolve) => {
    const ws = new WebSocket(url);
    ws.binaryType = 'arraybuffer';
    const done = (answer) => {
      clearTimeout(timer);
      ws.close();
      resolve(answer);
    };
    const timer = setTimeout(() => done('no answer'), 10_000);
    ws.onerror = () => done('not reachable');
    ws.onclose = () => done('not reachable');
    ws.onmessage = ({ data }) => {
      const found = /"git_commit":"([^"]*)"/.exec(new TextDecoder().decode(data));
      done(found ? found[1] : 'unknown');
    };
  });
}

const deadline = Date.now() + Number(seconds) * 1000;
let answer;
do {
  answer = await askVersion();
  if (answer === commit) {
    console.log(`${url} is up`);
    process.exit(0);
  }
  console.log(`${url}: ${answer}`);
  await new Promise((r) => setTimeout(r, Math.min(10_000, Math.max(0, deadline - Date.now()))));
} while (Date.now() < deadline);
console.error('Gave up. The website stays as it was. See `journalctl --user -u ochre-agent` on the game server.');
process.exit(1);
