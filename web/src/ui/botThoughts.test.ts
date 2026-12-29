import { expect, test } from 'vitest';
import { ThoughtQueue } from './botThoughts';

const thought = (text: string, isShift = false) => ({
  playerId: 1,
  teamId: 1,
  name: 'Bot',
  tick: 0,
  isShift,
  text,
});

test('shows a lone thought at once and spaces out the next', () => {
  const queue = new ThoughtQueue();
  queue.offer(thought('a'), 0);
  queue.offer(thought('b'), 0);
  expect(queue.next(0)?.text).toBe('a');
  expect(queue.next(3999)).toBeNull();
  expect(queue.next(4000)?.text).toBe('b');
  expect(queue.next(9000)).toBeNull();
});

test('prefers changes of plan and drops old lines when crowded', () => {
  const queue = new ThoughtQueue();
  queue.offer(thought('musing'), 0);
  queue.offer(thought('shift', true), 0);
  expect(queue.next(0)?.text).toBe('shift');
  expect(queue.next(8001)).toBeNull();
});

test('does not repeat a line that another bot just said', () => {
  const queue = new ThoughtQueue();
  queue.offer(thought('a'), 0);
  expect(queue.next(0)?.text).toBe('a');
  queue.offer(thought('a'), 5000);
  expect(queue.next(5000)).toBeNull();
  queue.offer(thought('a'), 61000);
  expect(queue.next(61000)?.text).toBe('a');
});

test('exports, restores, and truncates queued thoughts by tick', () => {
  const queue = new ThoughtQueue();
  queue.offer({ ...thought('early'), tick: 100 }, 0);
  queue.offer({ ...thought('late'), tick: 800 }, 0);
  queue.truncateAfterTick(500);
  const saved = queue.exportState();
  expect(saved.waiting.map((t) => t.text)).toEqual(['early']);
  const restored = new ThoughtQueue();
  restored.restoreState(saved, 1000);
  expect(restored.next(1000)?.text).toBe('early');
  expect(restored.next(6000)).toBeNull();
});
