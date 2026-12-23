/**
 * The answer to a question that is asked every frame, but takes the simulation a moment.
 * Until the answer to a new question is there, the last one stands.
 */
export class LiveQuery<T> {
  private key = '';
  private pending: symbol | null = null;

  constructor(private answer: T) {}

  /** `key` says what is asked: `ask` runs only when it changes, and one at a time. */
  public get(key: string, ask: () => Promise<T>): T {
    if (key !== this.key && !this.pending) {
      this.key = key;
      const request = Symbol(key);
      this.pending = request;
      ask()
        .then(
          (answer) => {
            if (this.pending === request) this.answer = answer;
          },
          () => {
            // The simulation was stopped, or refused. The last answer stands.
          }
        )
        .finally(() => {
          if (this.pending === request) this.pending = null;
        });
    }
    return this.answer;
  }

  /** The last answer. */
  public get latest(): T {
    return this.answer;
  }

  /** Forgets everything, including an answer that is still on its way. */
  public reset(answer: T): void {
    this.key = '';
    this.pending = null;
    this.answer = answer;
  }
}
