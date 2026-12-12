// Content that differs from other content states only what it changes (D-AMIDXHPWYNKEHYTE), so it
// never drifts from what it is made from. A change that names a key the base lacks is refused, as
// it would change nothing; an addition says so with `added`, and is refused where the key is taken.

class Added<V = unknown> {
  readonly value: V;
  constructor(value: V) {
    this.value = value;
  }
}

/** `value`, added where the base has nothing. */
export function added<V>(value: V): Added<V> {
  return new Added(value);
}

type PlainRecord = Record<string, unknown>;

export type Changes<T> = {
  [K in keyof T]?: T[K] extends readonly unknown[]
    ? T[K] | Added<unknown>
    : T[K] extends PlainRecord
      ? Changes<T[K]> | Added<unknown>
      : T[K] | Added<unknown>;
} & (string extends keyof T ? Record<string, unknown> : Record<never, never>);

function isPlainObject(value: unknown): value is PlainRecord {
  if (typeof value !== 'object' || value === null) {
    return false;
  }
  const proto: unknown = Object.getPrototypeOf(value);
  return proto === Object.prototype || proto === null;
}

function changeAt(base: unknown, changes: unknown, at: string): PlainRecord {
  if (!isPlainObject(base)) {
    throw new Error(`the overlay changes ${at}, which is not an object`);
  }
  if (!isPlainObject(changes)) {
    throw new Error(`the overlay at ${at} is not an object`);
  }
  const result: PlainRecord = { ...base };
  for (const key of Object.keys(changes)) {
    const path = `${at}/${key}`;
    const patch = changes[key];
    if (patch === undefined) {
      throw new Error(`the overlay sets ${path} to undefined`);
    }
    if (patch instanceof Added) {
      if (Object.hasOwn(base, key)) {
        throw new Error(`the overlay adds ${path}, which is already there`);
      }
      if (patch.value === undefined) {
        throw new Error(`the overlay sets ${path} to undefined`);
      }
      result[key] = patch.value;
    } else {
      if (!Object.hasOwn(base, key)) {
        throw new Error(`the overlay changes ${path}, which the base does not have`);
      }
      result[key] = isPlainObject(patch) ? changeAt(base[key], patch, path) : patch;
    }
  }
  return result;
}

/** `base` with `changes` laid over it: objects change key by key, anything else is replaced. */
export function change<T extends PlainRecord>(base: T, changes: Changes<T>): T {
  return changeAt(base, changes, '') as T;
}
