{
  // A content pack's entries keyed `<content pack>:<name>`, so that a content pack's files spell
  // only their own names.
  keyed(contentPack, entries):: { [contentPack + ':' + name]: entries[name] for name in std.objectFields(entries) },

  // The entries of `field` across `contentPacks`, each a [content pack id, content pack] pair, in
  // load order. Two content packs cannot give one key, since each spells its own id.
  merged(contentPacks, field):: std.foldl(
    function(all, contentPack)
      all + (if std.objectHas(contentPack[1], field) then $.keyed(contentPack[0], contentPack[1][field]) else {}),
    contentPacks,
    {}
  ),
}
