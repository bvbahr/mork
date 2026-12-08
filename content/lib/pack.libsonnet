{
  // A pack's entries keyed `pack:name`, so that a pack's files spell only their own names.
  keyed(pack, entries):: { [pack + ':' + name]: entries[name] for name in std.objectFields(entries) },

  // The entries of `field` across `packs`, each a [pack id, pack] pair, in load order. Two packs
  // cannot give one key, since each spells its own id.
  merged(packs, field):: std.foldl(
    function(all, pack) all + (if std.objectHas(pack[1], field) then $.keyed(pack[0], pack[1][field]) else {}),
    packs,
    {}
  ),
}
