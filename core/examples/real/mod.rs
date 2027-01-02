//! Generated chunks (`chosen`) in the form of the made-up ones (`recorded`), with marks set on each of them by hand, as
//! no building is generated yet.

use std::error::Error;

#[path = "../chosen/mod.rs"]
mod chosen;
#[path = "../recorded/mod.rs"]
pub mod recorded;

use chosen::maps::Draw;

/// Writes the file that the first argument after `write` names: as many chunks as the second says, each with its
/// `answer`.
pub fn write(answer: fn(&recorded::Chunk) -> u64) -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [what, file, count] = args.as_slice() else { return Err("usage: write FILE CHUNKS".into()) };
    if what != "write" {
        return Err("usage: write FILE CHUNKS".into());
    }
    let (mut chunks, mut draw) = (Vec::new(), Draw::new());
    chosen::chunks(count.parse()?, &[], |_, _, _, chunk| {
        let chosen::Chunk { at, blocks, mut ground, .. } = chunk;
        for (index, code) in chosen::marks(&mut draw, chunks.len()) {
            ground.set_mark(recorded::place(index), chosen::mark_of(code));
        }
        chunks.push(recorded::Chunk { at, voxels: blocks.to_vec(), ground });
    })?
    .hold()?;
    recorded::write_all(file, chunks, answer)
}
