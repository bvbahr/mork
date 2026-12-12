// The release the art comes from, its manifest's digest and the asset packs the game wants of it, each by
// its name to its archive's digest: all of them the asset pin's (assets/skelly-release.json), so each is
// written once (PILLARS, zero drift) and the content load holds the unpacked asset packs to them.
import pin from '../../assets/skelly-release.json' with { type: 'json' };

const assetPacks: Record<string, string> = {};
for (const [name, entry] of Object.entries(pin.asset_packs)) {
  assetPacks[name] = entry.sha256;
}

export default {
  release: pin.tag,
  manifest: pin.manifest.sha256,
  asset_packs: assetPacks,
};
