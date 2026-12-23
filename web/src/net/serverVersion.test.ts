import { expect, test } from 'vitest';
import type { ServerInfoMessage } from './netProtocol';
import { hasUncommittedChanges, versionProblem } from './serverVersion';

const server = (git_commit: string, allow_any_version = false): ServerInfoMessage => ({
  type: 'server_info',
  git_commit,
  allow_any_version,
});

test('only builds of the same commit can play together', () => {
  expect(versionProblem(server('0123456789ab'), '0123456789ab')).toBeNull();
  expect(versionProblem(server('0123456789ab'), '0123456')).toBeNull();
  const problem = versionProblem(server('0123456789ab'), 'fedcba987654');
  expect(problem).toContain('server 0123456, you fedcba9');
  expect(problem).toContain('Reload the page');
});

test('uncommitted changes do not matter, but are noticed', () => {
  expect(versionProblem(server('0123456789ab-dirty'), '0123456789ab')).toBeNull();
  expect(hasUncommittedChanges('0123456789ab-dirty')).toBe(true);
  expect(hasUncommittedChanges('0123456789ab')).toBe(false);
});

test('a build without a commit is refused, unless the server allows it', () => {
  expect(versionProblem(null, '0123456789ab')).toContain('server unknown');
  expect(versionProblem(server('unknown'), 'unknown')).not.toBeNull();
  expect(versionProblem(server('0123456789ab'), null)).toContain('you unknown');
  expect(versionProblem(server('unknown', true), null)).toBeNull();
});
