/**
 * A content pack's entries keyed `<content pack>:<name>`, so that a content pack's files spell
 * only their own names.
 */
export function keyed<V>(contentPack: string, entries: Record<string, V>): Record<string, V> {
  const result: Record<string, V> = {};
  for (const name of Object.keys(entries)) {
    const value = entries[name];
    if (value !== undefined) {
      result[`${contentPack}:${name}`] = value;
    }
  }
  return result;
}

/**
 * The entries of `field` across `contentPacks`, each a `[content pack id, content pack]` pair, in
 * load order. Two content packs cannot give one key, since each spells its own id.
 */
export function merged(
  contentPacks: ReadonlyArray<readonly [string, Record<string, unknown>]>,
  field: string,
): Record<string, unknown> {
  const all: Record<string, unknown> = {};
  for (const [id, contentPack] of contentPacks) {
    if (Object.hasOwn(contentPack, field)) {
      const entries = contentPack[field] as Record<string, unknown>;
      Object.assign(all, keyed(id, entries));
    }
  }
  return all;
}
