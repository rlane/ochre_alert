import net from 'node:net';

/**
 * Pure-Node TCP/WebSocket latency + jitter + forced-drop proxy for Upgrade #6.
 * Preserves strict FIFO byte ordering per direction (never reorders/corrupts frames)
 * while injecting realistic RTT (`rttMs ± jitterMs`).
 */
export class ImpairedWsProxy {
  constructor({
    targetHost = '127.0.0.1',
    targetPort,
    listenHost = '127.0.0.1',
    listenPort = 0,
    rttMs = 120,
    jitterMs = 30,
  }) {
    this.targetHost = targetHost;
    this.targetPort = targetPort;
    this.listenHost = listenHost;
    this.listenPort = listenPort;
    this.rttMs = rttMs;
    this.jitterMs = jitterMs;
    this.server = null;
    this.activePairs = new Set();
    this.stats = {
      connectionsOpened: 0,
      connectionsDropped: 0,
      bytesClientToServer: 0,
      bytesServerToClient: 0,
    };
  }

  sampleOneWayDelayMs() {
    const halfRtt = this.rttMs * 0.5;
    const halfJitter = this.jitterMs * 0.5;
    const delta = (Math.random() * 2 - 1) * halfJitter;
    return Math.max(5, Math.round(halfRtt + delta));
  }

  async start() {
    return new Promise((resolve, reject) => {
      this.server = net.createServer((clientSock) => {
        this.stats.connectionsOpened++;
        clientSock.setNoDelay(true);
        const upstreamSock = net.createConnection({
          host: this.targetHost,
          port: this.targetPort,
        });
        upstreamSock.setNoDelay(true);

        const pair = {
          clientSock,
          upstreamSock,
          closed: false,
          timers: new Set(),
          c2sNextAt: 0,
          s2cNextAt: 0,
        };
        this.activePairs.add(pair);

        const cleanup = () => {
          if (pair.closed) return;
          pair.closed = true;
          for (const t of pair.timers) clearTimeout(t);
          pair.timers.clear();
          this.activePairs.delete(pair);
          clientSock.destroy();
          upstreamSock.destroy();
        };

        const enqueueForward = (dir, dstSock, chunk) => {
          if (pair.closed) return;
          const now = Date.now();
          const delay = this.sampleOneWayDelayMs();
          // Enforce monotonic FIFO delivery timestamps so TCP stream never reorders
          const deliverAt =
            dir === 'c2s'
              ? Math.max(now + delay, pair.c2sNextAt)
              : Math.max(now + delay, pair.s2cNextAt);
          if (dir === 'c2s') {
            pair.c2sNextAt = deliverAt;
            this.stats.bytesClientToServer += chunk.length;
          } else {
            pair.s2cNextAt = deliverAt;
            this.stats.bytesServerToClient += chunk.length;
          }
          const wait = Math.max(0, deliverAt - now);
          const timer = setTimeout(() => {
            pair.timers.delete(timer);
            if (!pair.closed && !dstSock.destroyed) {
              dstSock.write(chunk);
            }
          }, wait);
          pair.timers.add(timer);
        };

        clientSock.on('data', (chunk) => enqueueForward('c2s', upstreamSock, Buffer.from(chunk)));
        upstreamSock.on('data', (chunk) => enqueueForward('s2c', clientSock, Buffer.from(chunk)));

        clientSock.on('error', cleanup);
        upstreamSock.on('error', cleanup);
        clientSock.on('close', cleanup);
        upstreamSock.on('close', cleanup);
      });

      this.server.on('error', reject);
      this.server.listen(this.listenPort, this.listenHost, () => {
        const addr = this.server.address();
        this.listenPort = typeof addr === 'object' && addr ? addr.port : this.listenPort;
        resolve({
          url: `ws://${this.listenHost}:${this.listenPort}`,
          port: this.listenPort,
        });
      });
    });
  }

  /**
   * Abruptly severs all active TCP/WebSocket connections to test mid-battle reconnect.
   */
  dropAllConnections() {
    let dropped = 0;
    for (const pair of Array.from(this.activePairs)) {
      pair.closed = true;
      for (const t of pair.timers) clearTimeout(t);
      pair.timers.clear();
      pair.clientSock.destroy();
      pair.upstreamSock.destroy();
      this.activePairs.delete(pair);
      dropped++;
    }
    this.stats.connectionsDropped += dropped;
    return dropped;
  }

  async stop() {
    this.dropAllConnections();
    if (!this.server) return;
    await new Promise((resolve) => {
      this.server.close(() => resolve());
    });
    this.server = null;
  }
}
