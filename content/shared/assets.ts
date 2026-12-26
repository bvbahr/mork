// The release the art comes from, its manifest's digest and every asset pack the game wants — skelly's
// remote archives (assets/skelly-release.json) and mork's own baked figures (assets/figures.json) — so each
// digest is written once (PILLARS, zero drift) and the content load holds the unpacked asset packs to them.
import figuresPin from '../../assets/figures.json' with { type: 'json' };
import pin from '../../assets/skelly-release.json' with { type: 'json' };

const assetPacks: Record<string, string> = {};
for (const [name, entry] of Object.entries(pin.asset_packs)) {
  assetPacks[name] = entry.sha256;
}
for (const [name, entry] of Object.entries(figuresPin.packs)) {
  assetPacks[name] = entry.sha256;
}

export default {
  release: pin.tag,
  manifest: pin.manifest.sha256,
  asset_packs: assetPacks,
};
