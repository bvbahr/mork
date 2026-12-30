//! The client's session beside a server that gives its streams little credit, or takes nothing
//! from them: what one full stream holds back, and what it leaves to go on.

use crate::protocol::ChunkVersions;
use std::future::Future;
use std::net::Ipv4Addr;
use std::pin::{Pin, pin};
use std::time::Instant;

use mork_test_support::Scratch;
use mork_test_support::content::compiled;

use super::tests::{next_event, test_announcement, test_link, test_server_config, test_welcome};
use super::*;
use crate::movement::MoveInput;
use crate::net::server::{Listener, Session, SessionEnd};
use crate::protocol::BuildOutcome;
use crate::world::ChunkPos;

const HANG_GUARD: Duration = Duration::from_secs(5);

/// A few messages' worth of credit for each stream.
const SCANT_WINDOW: u32 = 256;

async fn within<T>(what: &str, future: impl Future<Output = T>) -> T {
    // wall: guard
    timeout(HANG_GUARD, future).await.unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// A client's driver, and a server that gives each of its streams `window` bytes of credit.
struct Rig {
    shared: &'static Shared,
    listener: Listener,
    announcement: MorkAnnouncement,
    _folder: Scratch,
}

impl Rig {
    /// Must be called inside the runtime, which runs the driver.
    fn new(name: &str, window: u32) -> Self {
        Self::driven_on(name, window, &tokio::runtime::Handle::current())
    }

    /// [`Rig::new`] with the driver on the runtime of `driver`, which a test may hold while the server goes on.
    fn driven_on(name: &str, window: u32, driver: &tokio::runtime::Handle) -> Self {
        let content = SharedContent::load(&compiled("test")).expect("the test content pack loads");
        let mut config = test_server_config();
        config.capacity.stream_receive_bytes = window;
        let server_key = Credential::generate();
        let folder = Scratch::new(name);
        let link = test_link(&folder, &content);
        let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &server_key, None, &config).expect("bind");
        link.pins.pin(listener.local_addr(), server_key.fingerprint()).expect("pin");
        let shared: &'static Shared = Box::leak(Box::new(Shared::new()));
        driver.spawn(drive(shared, link));
        Self { shared, listener, announcement: test_announcement(&content), _folder: folder }
    }

    /// Joins the client, and returns the server's side of the welcomed session.
    async fn join(&self) -> Session {
        let mut session = self.asked().await;
        session.welcome(test_welcome()).await.expect("welcome");
        assert!(matches!(next_event(self.shared).await, Event::Connected { .. }));
        session
    }

    /// Takes the client as far as its join, which the server has read and not answered.
    async fn asked(&self) -> Session {
        assert!(self.shared.send_command(Command::Connect { address: self.listener.local_addr() }));
        let pending = within("a connection", self.listener.accept()).await.expect("a client");
        let mut session = within("the handshake", pending.establish()).await.expect("established");
        within("a hello", session.receive_hello()).await.expect("hello");
        session.announce(&self.announcement).await.expect("announce");
        assert!(matches!(next_event(self.shared).await, Event::AwaitingContent));
        assert!(self.shared.send_command(Command::Join));
        assert!(matches!(within("the join", session.next_message()).await, Ok(Message::Join)));
        session
    }
}

fn want(n: i32) -> Command {
    Command::Want { pos: ChunkPos::new(n, 0, 0), full: true }
}

/// The input numbered `seq`, every field that can tell one from another made from it, so that one
/// read back shows whether it came whole.
fn input(seq: u32) -> QueuedInput {
    let input = MoveInput { yaw: u16::try_from(seq).expect("a small number"), ..MoveInput::default() };
    QueuedInput { seq, placement: seq, tick: u64::from(seq) << 32, input, hand: None, build: None, mode: None }
}

fn queue_input(shared: &Shared, seq: u32) -> bool {
    shared.send_input(input(seq))
}

/// Queues wants until the command ring stays full, which is when the client has stopped taking
/// them: a refusal is followed by a pause, so that the driver has had its turn.
async fn fill_with_wants(shared: &Shared) {
    let (mut queued, mut refused_in_a_row) = (0, 0);
    while refused_in_a_row < 100 {
        if shared.send_command(want(queued)) {
            (queued, refused_in_a_row) = (queued + 1, 0);
        } else {
            refused_in_a_row += 1;
            tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
        }
        assert!(queued < 100_000, "the client never stopped taking wants");
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime")
}

/// One thread, for a test that holds the clock (`tokio::time::pause`): the driver runs only when
/// the test yields to it, and a paused clock moves by itself only when the runtime has nothing
/// left to do, which a test that waits by `stepped` and `quiet` never lets happen.
fn held_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("runtime")
}

/// Polls `future` once, and lets the other tasks and the sockets have their turn if it is not done.
async fn step<F: Future>(future: Pin<&mut F>) -> Option<F::Output> {
    select! {
        biased;
        done = future => Some(done),
        () = tokio::task::yield_now() => None,
    }
}

/// `within` under a held clock.
async fn stepped<T>(what: &str, future: impl Future<Output = T>) -> T {
    let mut future = pin!(future);
    // wall: guard
    let start = Instant::now();
    loop {
        if let Some(done) = step(future.as_mut()).await {
            return done;
        }
        // wall: guard
        assert!(start.elapsed() < HANG_GUARD, "timed out waiting for {what}");
    }
}

/// `next_event` under a held clock, which its sleeping between looks would not outlast.
async fn stepped_event(shared: &Shared) -> Event {
    stepped("a client event", async {
        loop {
            if let Some(event) = shared.poll_event() {
                return event;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
}

/// Whether nothing comes of `future` under a held clock in many turns of the driver and the
/// sockets, far more than what is already due takes to arrive over loopback.
async fn quiet<F: Future>(future: Pin<&mut F>) -> bool {
    let mut future = future;
    for _ in 0..2_000 {
        if step(future.as_mut()).await.is_some() {
            return false;
        }
    }
    true
}

#[test]
fn a_full_control_stream_holds_back_neither_an_input_nor_a_datagram() {
    runtime().block_on(async {
        let rig = Rig::new("stalled-control", SCANT_WINDOW);
        // The server reads nothing more of the control stream.
        let session = rig.join().await;
        fill_with_wants(rig.shared).await;

        assert!(queue_input(rig.shared, 7), "an input is accepted beside a full command ring");
        let mut inputs = session.inputs();
        let heard = within("the input", inputs.next()).await.expect("an input");
        assert_eq!(heard.seq, 7);

        let outcome = BuildOutcome::Landed { seq: 7, version: 1, others: ChunkVersions::NONE };
        assert!(session.ticker().send(Message::Builds(vec![outcome]).encode().into()));
        assert!(matches!(next_event(rig.shared).await, Event::BuildOutcome(said) if said == outcome));
    });
}

#[test]
fn messages_cut_anywhere_by_the_credit_arrive_whole_and_in_order() {
    const SENT: u32 = 100;
    runtime().block_on(async {
        // Less than any message here, so that each goes out in pieces.
        let rig = Rig::new("pieces", 7);
        let mut session = rig.join().await;
        let mut inputs = session.inputs();
        let shared = rig.shared;
        // Each ring refuses on its own, so each is filled on its own.
        let queue_wants = async {
            for n in 0..SENT {
                let want = want(i32::try_from(n).expect("a small number"));
                while !shared.send_command(want) {
                    tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
                }
            }
        };
        let queue_inputs = async {
            for n in 0..SENT {
                while !queue_input(shared, n) {
                    tokio::time::sleep(Duration::from_millis(1)).await; // wall: pace
                }
            }
        };
        let read_inputs = async {
            for n in 0..SENT {
                let heard = inputs.next().await.expect("a whole input");
                let sent = input(n);
                assert_eq!(
                    (heard.seq, heard.placement, heard.tick, heard.input),
                    (sent.seq, sent.placement, sent.tick, sent.input)
                );
            }
        };
        let read_wants = async {
            for n in 0..SENT {
                let pos = ChunkPos::new(i32::try_from(n).expect("a small number"), 0, 0);
                let heard = session.next_message().await.expect("a whole want");
                assert_eq!(heard, Message::Want { pos, full: true });
            }
        };
        within("every message", async { tokio::join!(queue_wants, queue_inputs, read_inputs, read_wants) }).await;
    });
}

/// Joins, holds the clock, and queues more inputs than the input stream's credit holds, then the
/// leaving.
async fn leave_with_inputs_queued(rig: &Rig) -> Session {
    let session = rig.join().await;
    tokio::time::pause();
    (1..=40).for_each(|seq| assert!(queue_input(rig.shared, seq)));
    assert!(rig.shared.send_command(Command::Disconnect));
    session
}

#[test]
fn the_inputs_queued_before_leaving_are_written_before_the_goodbye() {
    held_runtime().block_on(async {
        let rig = Rig::new("goodbye-after-inputs", SCANT_WINDOW);
        let mut session = leave_with_inputs_queued(&rig).await;
        // Nothing reads the inputs yet, so most are unwritten, and the goodbye waits for them.
        assert!(quiet(pin!(session.next_message())).await, "a goodbye written while inputs waited");

        let mut inputs = session.inputs();
        for seq in 1..=40 {
            assert_eq!(stepped("an input", inputs.next()).await.expect("an input").seq, seq);
        }
        assert!(matches!(stepped("the goodbye", session.next_message()).await, Ok(Message::Bye)));
        session.end(SessionEnd::Clean);
        assert!(matches!(stepped_event(rig.shared).await, Event::Closed));
    });
}

#[test]
fn a_server_that_takes_no_inputs_holds_the_goodbye_only_so_long() {
    // Either side of the limit: more than the timer's millisecond.
    const MARGIN: Duration = Duration::from_millis(5);
    held_runtime().block_on(async {
        let rig = Rig::new("goodbye-untaken", SCANT_WINDOW);
        let mut session = leave_with_inputs_queued(&rig).await;
        {
            let mut goodbye = pin!(session.next_message());
            assert!(quiet(goodbye.as_mut()).await, "a goodbye before any time had passed");
            tokio::time::advance(GOODBYE_TIMEOUT.saturating_sub(MARGIN)).await;
            assert!(quiet(goodbye.as_mut()).await, "a goodbye short of the limit");
            tokio::time::advance(MARGIN * 2).await;
            assert!(matches!(stepped("the goodbye", goodbye).await, Ok(Message::Bye)));
        }
        session.end(SessionEnd::Clean);
        assert!(matches!(stepped_event(rig.shared).await, Event::Closed));
    });
}

#[test]
fn an_input_stream_the_server_stops_fails_a_leaving_session() {
    held_runtime().block_on(async {
        let rig = Rig::new("goodbye-stopped", SCANT_WINDOW);
        let session = leave_with_inputs_queued(&rig).await;
        let mut inputs = session.inputs();
        // One read, so that the server has the stream to stop, with most of them still to write.
        stepped("an input", inputs.next()).await.expect("an input");
        drop(inputs);
        let end = stepped_event(rig.shared).await;
        assert!(matches!(end, Event::Failed(MorkFailure::Transport)), "the failed write ends the session");
    });
}

#[test]
fn an_input_left_over_from_a_session_is_not_sent_in_the_next() {
    runtime().block_on(async {
        let rig = Rig::new("leftover-input", SCANT_WINDOW);
        let first = rig.join().await;
        // More than the input stream's credit holds: the rest wait, a write under way among them.
        (1..=40).for_each(|seq| assert!(queue_input(rig.shared, seq)));
        tokio::time::sleep(Duration::from_millis(100)).await; // wall: pace
        first.end(SessionEnd::Replaced);
        // The end is told by its code, whatever it cut off.
        assert!(matches!(next_event(rig.shared).await, Event::Replaced));
        // And one the API thread made before it heard of the end.
        assert!(queue_input(rig.shared, 41));

        let second = rig.join().await;
        assert!(queue_input(rig.shared, 100));
        let mut inputs = second.inputs();
        assert_eq!(within("an input", inputs.next()).await.expect("an input").seq, 100);
    });
}

#[test]
fn a_join_replaced_while_it_waits_for_its_welcome_ends_replaced_and_is_not_tried_again() {
    held_runtime().block_on(async {
        let rig = Rig::new("replaced-waiting", SCANT_WINDOW);
        let session = stepped("the join", rig.asked()).await;
        session.end(SessionEnd::Replaced);
        assert!(matches!(stepped_event(rig.shared).await, Event::Replaced), "told as a playing session is");
        {
            let mut again = pin!(rig.listener.accept());
            assert!(quiet(again.as_mut()).await, "a client of a replaced join connects again by itself");
        }
        assert!(rig.shared.poll_event().is_none(), "and says nothing more");
    });
}

#[test]
fn a_join_replaced_behind_its_welcome_ends_replaced_and_is_never_connected() {
    // The client's side has one thread, which the test holds.
    let client = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().expect("runtime");
    runtime().block_on(async {
        let rig = Rig::driven_on("replaced-welcomed", SCANT_WINDOW, client.handle());
        let mut session = rig.asked().await;
        let (holds, held) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        client.spawn(async move {
            holds.send(()).expect("the test waits");
            let _ = released.recv();
        });
        held.recv().expect("the client is held");

        // The welcome and then the close wait at the client's socket, so that it reads them together.
        let [welcomes, _] = session.frames_sent();
        session.welcome(test_welcome()).await.expect("welcome");
        within("the welcome to be sent", async {
            while session.frames_sent()[0] == welcomes {
                tokio::task::yield_now().await;
            }
        })
        .await;
        let [_, datagrams] = session.frames_sent();
        session.end(SessionEnd::Replaced);
        within("the close to be sent", async {
            while session.frames_sent()[1] == datagrams {
                tokio::task::yield_now().await;
            }
        })
        .await;
        drop(release);

        let event = next_event(rig.shared).await;
        assert!(
            matches!(event, Event::Replaced),
            "{}",
            match event {
                Event::Connected { .. } => "connected",
                Event::Failed(_) => "failed",
                _ => "something else",
            }
        );
    });
}

/// A write that sees the connection's end first must not speak for it: it would hide how the
/// session ended, and which of the two `select!` sees first is chance.
#[test]
fn a_write_the_connections_end_cuts_off_is_no_failure() {
    runtime().block_on(async {
        let listener = Listener::bind(([127, 0, 0, 1], 0).into(), &Credential::generate(), None, &test_server_config())
            .expect("bind");
        let endpoint = socket::open((Ipv4Addr::LOCALHOST, 0).into(), None, None, Arc::default()).expect("an endpoint");
        let connecting = endpoint
            .connect_with(client_config(&Credential::generate()), listener.local_addr(), SERVER_NAME)
            .expect("connect");
        // The server's side is established once the client has a stream open and written to.
        let opened = async {
            let connection = connecting.await.expect("connected");
            let (mut send, _) = connection.open_bi().await.expect("a stream");
            send.write_all(&[0]).await.expect("written");
            (connection, send)
        };
        let accepted = async { within("a connection", listener.accept()).await.expect("a client").establish().await };
        let ((connection, mut stream), session) = within("both ends", async { tokio::join!(opened, accepted) }).await;
        let _session = session.expect("established");
        close(&connection, CloseCode::Done);

        let mut outgoing = Outgoing::default();
        outgoing.put(&Message::Join);
        assert!(outgoing.write_some(&mut stream).await.is_ok(), "the end is the datagram side's to report");
        assert!(outgoing.is_through(), "and the message is let go, so that no branch spins on it");
    });
}
