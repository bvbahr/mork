//! Which cracks the replica takes of those the server tells, and when one goes (slice/bashing, section 6).

use super::tests::{ORIGIN, along_x, hold_jobs, holding_one, next_edit, release_jobs, repair, wanting};
use super::*;
use crate::build::{Build, Denied, Look};
use crate::cracks::AsOf;
use crate::predict::{Builds, Judgement};
use crate::protocol::{CrackWord, DamageWord};

fn word(at: VoxelPos, stage: u8, version: u32) -> DamageWord {
    DamageWord::Block(CrackWord { at, stage, version })
}

fn take(replica: &mut Replica, tick: u64, at: VoxelPos, stage: u8, version: u32) {
    replica.on_crack(AsOf::end_of(tick), word(at, stage, version), along_x(0));
}

/// The stage shown at `at`, with what `builds` predict.
fn shown(replica: &Replica, builds: &Builds, at: VoxelPos) -> Option<u8> {
    replica.cracks_shown(builds).find(|crack| crack.at == at).map(|crack| crack.stage)
}

fn stage(replica: &Replica, at: VoxelPos) -> Option<u8> {
    shown(replica, &Builds::new(), at)
}

#[test]
fn an_old_crack_is_refused_behind_a_gap_and_one_taken_before_the_gap_showed_goes_with_it() {
    let at = along_x(2);
    // Held at 1, edit 2 lost, edit 3 replaces the voxel: then the old crack.
    let (mut replica, mut blocks, pool, worker) = holding_one();
    let _lost = next_edit(&mut blocks, 2, along_x(5));
    replica.hear_edit(next_edit(&mut blocks, 3, at));
    take(&mut replica, 10, at, 1, 1);
    assert_eq!(stage(&replica, at), None, "the gap is known");
    pool.stop();
    worker.join().expect("the worker ends");

    // Edit 2 lost and nothing newer heard: the crack is taken, on the block still drawn.
    let (mut replica, mut blocks, pool, worker) = holding_one();
    let _lost = next_edit(&mut blocks, 2, at);
    take(&mut replica, 10, at, 1, 1);
    assert_eq!(stage(&replica, at), Some(1), "no gap is known yet");
    replica.hear_edit(next_edit(&mut blocks, 3, along_x(5)));
    assert_eq!(stage(&replica, at), None, "the gap shows and the chunk is asked for anew");
    pool.stop();
    worker.join().expect("the worker ends");
}

#[test]
fn a_chunk_fetched_anew_or_let_go_takes_its_cracks_with_it() {
    let at = along_x(2);
    let (mut replica, mut blocks, pool, worker) = holding_one();
    take(&mut replica, 10, at, 2, 1);
    assert_eq!(stage(&replica, at), Some(2));
    next_edit(&mut blocks, 2, at);
    repair(&mut replica, 2, &blocks);
    assert_eq!(stage(&replica, at), None, "another chunk was installed");
    take(&mut replica, 12, at, 1, 2);
    assert_eq!(stage(&replica, at), Some(1), "there to be let go");
    replica.unwant(ORIGIN).expect("queue room");
    assert_eq!(stage(&replica, at), None);
    pool.stop();
    worker.join().expect("the worker ends");
}

#[test]
fn an_edit_said_again_keeps_the_crack_told_of_what_it_made_and_a_new_one_drops_it() {
    let at = along_x(2);
    let (mut replica, mut blocks, pool, worker) = holding_one();
    let second = next_edit(&mut blocks, 2, at);
    replica.hear_edit(second);
    take(&mut replica, 10, at, 1, 2);
    replica.hear_edit(second);
    assert_eq!(stage(&replica, at), Some(1), "a section repeated");
    replica.hear_edit(next_edit(&mut blocks, 3, at));
    assert_eq!(stage(&replica, at), None, "a new edit");

    // Edit 4 is late: a whole chunk brought it first.
    let late = next_edit(&mut blocks, 4, at);
    repair(&mut replica, 4, &blocks);
    take(&mut replica, 12, at, 2, 4);
    replica.hear_edit(late);
    assert_eq!(stage(&replica, at), Some(2), "a section a whole chunk covers");

    // Edit 5 is lost, and 6 is heard behind the gap.
    let _lost = next_edit(&mut blocks, 5, along_x(5));
    replica.hear_edit(next_edit(&mut blocks, 6, at));
    assert_eq!(stage(&replica, at), None, "a new edit behind a gap");
    pool.stop();
    worker.join().expect("the worker ends");
}

#[test]
fn a_crack_is_taken_only_for_the_chunk_as_the_server_had_it() {
    let at = along_x(2);
    let mut loading = wanting();
    take(&mut loading, 10, at, 1, 0);
    assert_eq!(stage(&loading, at), None, "a chunk still loading");

    let (mut replica, mut blocks, pool, worker) = holding_one();
    // Heard and not yet drawn: no job starts.
    let slots = hold_jobs(&mut replica);
    replica.hear_edit(next_edit(&mut blocks, 2, along_x(5)));
    assert_eq!(replica.chunk(ORIGIN).map(|chunk| chunk.state.version), Some(1), "not drawn");
    take(&mut replica, 10, at, 1, 1);
    assert_eq!(stage(&replica, at), None, "a word from before the edit heard");
    take(&mut replica, 10, at, 1, 3);
    assert_eq!(stage(&replica, at), None, "a word from after it: the edit is not heard yet");
    take(&mut replica, 10, at, 2, 2);
    assert_eq!(stage(&replica, at), Some(2), "heard and not yet drawn");
    release_jobs(&mut replica, slots);

    // The round after its edit was heard, the word that came too early is taken.
    replica.hear_edit(next_edit(&mut blocks, 3, along_x(6)));
    take(&mut replica, 12, at, 3, 3);
    assert_eq!(stage(&replica, at), Some(3));

    // In repair, after a gap: not even the newest version.
    let _lost = next_edit(&mut blocks, 4, along_x(7));
    replica.hear_edit(next_edit(&mut blocks, 5, along_x(6)));
    take(&mut replica, 14, at, 1, 5);
    assert_eq!(stage(&replica, at), None, "a chunk in repair");
    pool.stop();
    worker.join().expect("the worker ends");
}

#[test]
fn a_predicted_dig_hides_its_crack_until_it_is_refused_or_its_edit_is_heard() {
    let (at, beside) = (along_x(2), along_x(3));
    let (mut replica, mut blocks, pool, worker) = holding_one();
    take(&mut replica, 10, at, 2, 1);
    take(&mut replica, 10, beside, 1, 1);
    let dig = Build::Break { at, look: Look::new([0, 0, 1]).expect("a look") };
    let mut builds = Builds::new();
    builds.open(4, &crate::world::block::MorkBlockTable::default());

    assert!(builds.insert(1, dig, None));
    builds.judge(1, Judgement::Landed);
    assert_eq!((shown(&replica, &builds, at), shown(&replica, &builds, beside)), (None, Some(1)));
    builds.judge(1, Judgement::Denied(Denied::Taken));
    assert_eq!(shown(&replica, &builds, at), Some(2), "refused, it is back");

    assert!(builds.insert(2, dig, None));
    builds.judge(2, Judgement::Landed);
    assert!(builds.land(2, 2));
    assert_eq!(shown(&replica, &builds, at), None, "accepted, its edit not yet heard");
    replica.hear_edit(next_edit(&mut blocks, 2, at));
    assert_eq!(shown(&replica, &Builds::new(), at), None, "the edit cleared it");
    assert_eq!(shown(&replica, &Builds::new(), beside), Some(1), "and no other");
    pool.stop();
    worker.join().expect("the worker ends");
}
