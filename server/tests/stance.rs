//! A player's stance over the running server: it is the session's alone. Its own binary, as it runs on a content set no
//! shared scenario runs on.

mod support;

use mork_capi::state::MorkConnState;
use mork_core::movement::{Action, MorkMovementMode, MoveInput};
use support::{Player, ScriptedClient, start_server, wait_for};

const TICK_HZ: u32 = 30;

fn entered(player: &Player, address: std::net::SocketAddr) -> ScriptedClient {
    let mut client = ScriptedClient::start_as(player, None);
    client.enter(address);
    client.pump_until("the server to tell the player's actor", |view| view.player.tick > 0);
    client
}

#[test]
fn a_player_who_leaves_lying_joins_standing() {
    support::choose_content("test-prone");
    let server = start_server(TICK_HZ, None);
    let player = Player::new();
    let mut first = entered(&player, server.local_addr());
    first.stepping();
    first.walk(MoveInput { action: Action::LieDown, ..MoveInput::default() });
    let lying = wait_for(
        "lying down",
        || {
            first.walk_once_a_tick(MoveInput::default());
            first.player()
        },
        |player| player.mode == MorkMovementMode::Prone,
    );
    assert!(lying.grounded != 0, "lies on the ground");
    first.disconnect();
    first.pump_until("the session to close", |view| view.state == MorkConnState::Closed);
    wait_for("the seat to be free", || server.stats(), |stats| stats.seats_taken == 0);

    let mut again = entered(&player, server.local_addr());
    again.stepping();
    let still = again.walk(MoveInput::default());
    again.pump_until("neutral inputs applied", |view| view.player.applied_seq >= still);
    let stood = again.player();
    assert_eq!((stood.mode, stood.grounded != 0), (MorkMovementMode::Walk, true));
    assert_eq!(server.stats().characters_replaced, 0, "the character was taken up again, not made anew");
    server.stop();
}
