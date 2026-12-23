// The aimed block's mark in colours of nothing else a client draws and with nothing showing through, for the window
// UI's runs (`harness run window-ui`), which look for it in their shots: `view-choices` from the player's eyes, where
// it must be, and `memory-short` from a viewpoint, where it must not. The harness reads the colours from the set.
export const loudMark = {
  shown: true,
  outline: { colour: [255, 0, 255], opacity_percent: 100 },
  outline_px: 2,
  side: { colour: [255, 255, 0], opacity_percent: 100 },
};
