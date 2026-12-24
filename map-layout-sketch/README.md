# The map layout's sketch

A throwaway program, kept because its source says the rules of the layout more exactly than the design's prose does. It is not to be merged and nothing here is built by the repository. The design is DESIGN-map.md in slice/faceted-ground. The unit was task/map-design (U-B3DYJFH5EUPAZBQV), and every name keeps its prefix so that files find each other as they did.

- `…-sketch`: the rules (`src/layout.rs`), the first checks and the maps (`main.rs`, `second.rs`), tunnels and lone buildings (`third.rs`), the queue for squares (`queue.rs`). The option `new` is the layout as designed.
- `…-bench`: its work and time beside the generator of the day, which it takes from `core/` here. Its counts need `--features counted`.
- `…-disproof.md`: each check's bound, written before its first run, and what came out. It names files that were not kept (`w/`, the first four rounds' outputs), and `sketch-final` and `sketch-cover`, which were binaries.
- `…-fifth-*`: the outputs the design's tables quote. The source here is the one after them: only the measure of a tunnel's cover changed since. `…-sixth-cover-*` are from this source.
- `…-span-first-draft.txt` and `…-tunnel-options.txt` are from earlier builds, for the comparisons with the first draft and with longer tunnels.
- `…-reach.py`: that a place's search for its links needs 24 squares.

What the design knowingly does not take from the source: the sketch searches three squares each way for links where two are enough, keeps a cache between squares, and does not check content.
