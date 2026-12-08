// Content that differs from other content states only what it changes (D-4YGMDV6C6WHJW46H), so it
// never drifts from what it is made from. A change that names a key the base lacks is refused, as
// it would change nothing; an addition says so with `new`, and is refused where the key is taken.
local marker = '__overlay_new__';
local isNew(value) = std.isObject(value) && std.objectHasAll(value, marker);

{
  // `value`, added where the base has nothing.
  new(value):: { [marker]:: value },

  // `base` with `changes` laid over it: objects change key by key, anything else is replaced.
  change(base, changes, at='')::
    assert std.isObject(base) : 'the overlay changes %s, which is not an object' % at;
    base + {
      [key]:
        local path = at + '/' + key;
        local change = changes[key];
        if isNew(change) then
          assert !std.objectHas(base, key) : 'the overlay adds %s, which is already there' % path;
          change[marker]
        else
          assert std.objectHas(base, key) : 'the overlay changes %s, which the base does not have' % path;
          if std.isObject(change) then $.change(base[key], change, path) else change
      for key in std.objectFields(changes)
    },
}
