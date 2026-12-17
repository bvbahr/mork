//! A server this repo ships never announces more actor slots than the base client draws: the client declines such a
//! server (`Decline::TooManyActors`), which is for third-party servers, not for the sets the repo's own clients play.

use std::path::PathBuf;

use mork_core::content::{ClientContent, Local, ServerContent};

/// The most the base client draws of a server's actors: the milestone's target, ruled by the owner on 2026-12-17.
const BASE_MOST: u32 = 256;

/// The compiled folder of every set under the checkout's `MORK_OUT`, base and `content/sets/*` alike.
fn shipped_sets() -> Vec<PathBuf> {
    let out =
        std::env::var_os("MORK_OUT").expect("MORK_OUT names the checkout's build folder: run the tests under mise");
    let mut folders: Vec<PathBuf> = std::fs::read_dir(PathBuf::from(out).join("content"))
        .expect("the sets are compiled")
        .map(|entry| entry.expect("a readable entry").path())
        .filter(|path| path.join("server.json").is_file())
        .collect();
    folders.sort();
    folders
}

#[test]
fn every_set_the_repo_ships_announces_at_most_the_actors_the_base_client_draws() {
    let most = ClientContent::load(&mork_test_support::content::compiled("base"))
        .expect("the base client loads")
        .world
        .remote_actors;
    assert_eq!(most, BASE_MOST, "the base client's most is the owner's bound: changing it is the owner's call");
    let sets = shipped_sets();
    assert!(sets.len() > 1, "the base and the sets beside it are compiled: {sets:?}");
    for folder in sets {
        let announced = ServerContent::load(&folder).expect("the set's server content loads").capacity.actors;
        assert!(
            announced <= most,
            "{} announces {announced} actor slots, past the {most} the base client draws",
            folder.display()
        );
    }
}
