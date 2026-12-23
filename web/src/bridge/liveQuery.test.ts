import { expect, test } from 'vitest';
import { LiveQuery } from './liveQuery';

/** Lets promises that are already settled run their callbacks. */
const settle = () => new Promise((resolve) => setTimeout(resolve));

test('the last answer stands until the next one arrives', async () => {
  const query = new LiveQuery('none');
  expect(query.get('a', () => Promise.resolve('A'))).toBe('none');
  await settle();
  expect(query.get('b', () => Promise.resolve('B'))).toBe('A');
  await settle();
  expect(query.latest).toBe('B');
});

test('a question is asked once, and one at a time', async () => {
  const asked: string[] = [];
  const query = new LiveQuery('');
  const get = (key: string) =>
    query.get(key, () => {
      asked.push(key);
      return Promise.resolve(key);
    });
  get('a');
  get('a');
  get('b');
  expect(asked).toEqual(['a']);
  await settle();
  get('b');
  await settle();
  get('b');
  expect(asked).toEqual(['a', 'b']);
});

test('an answer from before a reset is dropped, and so is a failure', async () => {
  const query = new LiveQuery('');
  query.get('a', () => Promise.resolve('old'));
  query.reset('new');
  await settle();
  expect(query.latest).toBe('new');
  query.get('b', () => Promise.reject(new Error('stopped')));
  await settle();
  expect(query.latest).toBe('new');
});
