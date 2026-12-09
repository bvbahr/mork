// The release the art comes from, its manifest's digest and the asset packs the game wants of it, each by
// its name to its archive's digest: all of them the asset pin's (assets/skelly-release.json), so each is
// written once (PILLARS, zero drift) and the content load holds the unpacked asset packs to them.
local pin = import '../../assets/skelly-release.json';

{
  release: pin.tag,
  manifest: pin.manifest.sha256,
  asset_packs: { [name]: pin.asset_packs[name].sha256 for name in std.objectFields(pin.asset_packs) },
}
