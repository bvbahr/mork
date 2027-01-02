//! R256 besieging, the downlink (slice/bashing, "The runs"): one wide ring round the gathered crowd, the players in
//! pairs by the middle of each side, with the data limit's mobs as its hunters, all in every client's interest, so that
//! each player has hunters of its own and of others close by. Judged: the busiest client's download, that the siege
//! never leaves a player, and that no tick leaves a client waiting for the word of a deed while it has room for it.
//! Reported: B256's figures of the tick's work, where the bytes go, the worst the download could be, and how long words
//! wait where there is no room. The judged ticks begin once the siege has reached every player, as hunters come to each
//! side of the ring in their own time.

use std::ops::RangeInclusive;

use mork_server::stages::ToldTick;
use mork_server::stats::Carried;

use super::*;
use crate::support::{kbit_rounded_up, steady_budget};

/// The data limit's mobs: with the crowd, 256 actors in every client's interest.
const HUNTERS: usize = 248;
/// The ring: 20 m within, so that its face has room for the horde and hunters at it come within `close_hunter_m` of
/// the players, and 3 m thick.
const RING: Shape = Shape { inner_half: 20, thick: 6 };
/// Where the players stand, `[x, z]` in voxels from the ring's middle: a pair at the middle of each side, about a metre
/// from the wall and three from each other, the voxels' centres on the two sides an equal way in.
const PLACES: [[i32; 2]; PLAYERS] = [[17, -3], [17, 3], [-18, -3], [-18, 3], [-3, 17], [3, 17], [-3, -18], [3, -18]];
/// The hunters are raised outside each side of the ring, in a strip from a voxel clear of the wall out to where the
/// side's players still see them, and this far to either side of its middle, in metres.
const RAISE_DEPTH_M: f32 = 5.0;
const RAISE_HALF_ACROSS_M: f32 = 10.0;
/// How far the level ground reaches from the ring's middle: past the raise strips' corners.
const REACH_VOXELS: i32 = 48;
/// The flights the players are given to land by their places.
const FLIGHTS: usize = 3;
/// The ticks stood past the judged ones, in which what was queued within them is still sent, and as they are is held
/// to no drop.
const LAST_WORDS_TICKS: u64 = TICK_HZ as u64;
/// How long the siege may take to reach every player, past the wait B256 gives a siege.
const REACHED_WITHIN_TICKS: u64 = 60 * TICK_HZ as u64;
/// The swings a second that hunters of a client's own, close to it, are to begin at the least: what one hunter held at
/// a wall swings, so that the siege never leaves a player.
const OWN_SWINGS_A_SECOND_LEAST: u64 = 1;
/// The design's cost of the breaks on the wire, in bytes: a tick's edits are one datagram with a header, sent in a
/// packet with its own, and each break is an edit whose column has a new top.
const EDITS_HEADER_BYTES: u32 = 15;
const PACKET_BYTES: u32 = 58;
const BREAK_BYTES: u32 = 16 + 14;
const NAME: &str = "r256.besieged";

/// What the clients were sent in one fifth of the judged ticks.
struct Fifth {
    /// The numbers of its ticks, the skipped ones among them.
    ticks: RangeInclusive<u64>,
    /// Each client's connection over it: its bytes and the span they are over.
    carried: [(u64, Duration); PLAYERS],
}

impl Fifth {
    fn busiest_rate(&self) -> u64 {
        self.carried.iter().map(|&(bytes, over)| kbit_rounded_up(bytes, over)).max().expect("players")
    }
}

/// The places hunters are raised on, in metres from the ring's middle: a side's in turn, spread over its strip.
fn raise_places() -> Vec<[f32; 2]> {
    // Steps whose multiples' fractions fill a square evenly.
    const STEPS: [f32; 2] = [0.754_877_7, 0.569_840_3];
    #[allow(clippy::cast_precision_loss)] // a wall's few voxels
    let near = (RING.outer_half() + 1) as f32 * VOXEL_METRES;
    #[allow(clippy::cast_precision_loss)] // a few thousand places
    let places = (0..HUNTERS * HORDE_PLACES_PER_HUNTER).map(|n| {
        let [across, out] = STEPS.map(|step| (0.5 + step * (n / 4) as f32).fract());
        let (out, across) = (near + out * RAISE_DEPTH_M, (across - 0.5) * 2.0 * RAISE_HALF_ACROSS_M);
        match n % 4 {
            0 => [out, across],
            1 => [-out, across],
            2 => [across, out],
            _ => [across, -out],
        }
    });
    places.filter(|&place| RING.clear_of_wall(place)).collect()
}

/// Flies the players to their places by the sides of the ring about `[x, z]`, again where a flight stopped more than
/// a voxel off: farther off, a player may stand where the wall goes.
fn land_by_the_sides(siege: &mut Besieged<'_>, [x, z]: [i32; 2]) {
    let places = PLACES.map(|[dx, dz]| [x + dx, z + dz]);
    for _ in 0..FLIGHTS {
        siege.fly_to_columns(&places);
        siege.crowd.settle();
        let landed = siege.crowd.players.iter_mut().zip(places).all(|(player, [x, z])| {
            let [at_x, _, at_z] = player.player().position.voxel();
            (at_x - x).abs().max((at_z - z).abs()) <= 1
        });
        if landed {
            return;
        }
    }
    panic!("{NAME}: {FLIGHTS} flights left a player more than a voxel off its place");
}

/// The swings each client's close hunters began on the ticks of `told`, the clients in the order of `own`, their
/// actors.
fn own_swings<'t>(told: impl IntoIterator<Item = &'t ToldTick>, own: &[u16; PLAYERS]) -> [u64; PLAYERS] {
    let mut swings = [0; PLAYERS];
    for told in told {
        if let Some(client) = own.iter().position(|&own| own == told.own) {
            swings[client] += u64::from(told.left.swings);
        }
    }
    swings
}

/// The client with the fewest of `swings`, how many it has, and whether that is as many as the siege owes each client
/// in `ticks` ticks.
fn least_reached(swings: [u64; PLAYERS], ticks: u64) -> (usize, u64, bool) {
    let (client, &fewest) = swings.iter().enumerate().min_by_key(|&(_, &count)| count).expect("players");
    (client, fewest, fewest * u64::from(TICK_HZ) >= OWN_SWINGS_A_SECOND_LEAST * ticks)
}

/// The value `percent` of the way up `sorted`.
fn percentile(sorted: &[u32], percent: usize) -> u64 {
    u64::from(sorted[(sorted.len() * percent).div_ceil(100).saturating_sub(1)])
}

/// Checks that no tick of `told` left a client waiting for the word of a deed while it had room for it, and prints
/// each that did.
fn check_waiting(told: &[ToldTick], checks: &mut Checks) {
    let mut with_room = 0_u64;
    for told in told.iter().filter(|told| told.left.room && told.left.waiting > 0) {
        println!(
            "{NAME}: waiting with room: the client of actor {}, tick {}, {} deeds, the oldest {} ticks old",
            told.own, told.tick, told.left.waiting, told.left.oldest
        );
        with_room += 1;
    }
    report(&format!("{NAME}.waiting.with_room"), with_room, "count");
    checks.check(NAME, with_room == 0, || {
        format!("{with_room} client ticks left a deed's word waiting while they had room for it")
    });
}

/// Reports the client ticks of `told` that left a deed's word waiting, how old the oldest of each was, and how many of
/// them had one that had waited a `windup`, so that its swing had hit.
fn report_waiting(told: &[ToldTick], windup: u64) {
    let mut oldest: Vec<u32> = told.iter().filter(|told| told.left.waiting > 0).map(|told| told.left.oldest).collect();
    oldest.sort_unstable();
    let name = format!("{NAME}.waiting");
    report(&format!("{name}.counted"), oldest.len() as u64, "count");
    if oldest.is_empty() {
        return;
    }
    report(&format!("{name}.oldest.p50"), percentile(&oldest, 50), "ticks");
    report(&format!("{name}.oldest.p99"), percentile(&oldest, 99), "ticks");
    report(&format!("{name}.oldest.max"), percentile(&oldest, 100), "ticks");
    let at_windup = oldest.iter().filter(|&&age| u64::from(age) >= windup).count();
    report(&format!("{name}.at_windup"), at_windup as u64, "count");
}

/// The bytes `player`'s connection carried between two readings, and the span they are over.
fn carried(before: &ServerStats, after: &ServerStats, player: Fingerprint) -> (u64, Duration) {
    let of = |stats: &ServerStats| {
        let at = stats.players.iter().position(|&of| of == player).expect("the player was seated throughout");
        stats.connections[at]
    };
    let (before, after) = (of(before), of(after));
    // wall: measure
    (after.sent_bytes.saturating_sub(before.sent_bytes), after.age.saturating_sub(before.age))
}

/// What the server's connections carried between two readings: the busiest one's place in `after`, its rate in
/// kbit/s, its bytes and the span they are over.
fn busiest_download(before: &ServerStats, after: &ServerStats) -> (usize, u64, u64, Duration) {
    after
        .players
        .iter()
        .enumerate()
        .map(|(place, &player)| {
            let (bytes, over) = carried(before, after, player);
            (place, kbit_rounded_up(bytes, over), bytes, over)
        })
        .max_by_key(|&(_, rate, ..)| rate)
        .expect("a connection")
}

/// Each player's datagram bytes by what carried them (`Server::datagram_bytes_by_player`).
type ByCarried = [(Fingerprint, [u64; Carried::ALL.len()])];

/// What `player` was sent in datagrams, of `readings`, by what carried it.
fn of_player(readings: &ByCarried, player: Fingerprint) -> [u64; Carried::ALL.len()] {
    readings.iter().find(|(of, _)| *of == player).expect("the player is seated").1
}

/// Reports the busiest client's download between `before` and `after` by what carried it, from the datagram bytes
/// read at each.
fn report_bytes(before: &ServerStats, after: &ServerStats, [from, to]: [&ByCarried; 2]) {
    let (place, rate, bytes, over) = busiest_download(before, after);
    report(&format!("{NAME}.download"), rate, "kbit/s");
    let player = after.players[place];
    let (from, to) = (of_player(from, player), of_player(to, player));
    let mut in_datagrams = 0;
    for carried in Carried::ALL {
        let bytes = to[carried as usize] - from[carried as usize];
        in_datagrams += bytes;
        report(&format!("{NAME}.download.{}", carried.name()), kbit_rounded_up(bytes, over), "kbit/s");
    }
    // What is not a datagram's payload: the packets' own bytes and the streams.
    report(&format!("{NAME}.download.rest"), kbit_rounded_up(bytes.saturating_sub(in_datagrams), over), "kbit/s");
}

/// Reports the bytes a client's actors took of a tick, over every client and tick of `told`, against `budget`, the
/// content's.
fn report_actor_bytes(told: &[ToldTick], budget: u32) {
    let mut bytes: Vec<u32> = told.iter().map(|told| told.bytes).collect();
    bytes.sort_unstable();
    let name = format!("{NAME}.actor_bytes");
    report(&format!("{name}.budget"), u64::from(budget), "bytes");
    report(&format!("{name}.p50"), percentile(&bytes, 50), "bytes");
    report(&format!("{name}.p99"), percentile(&bytes, 99), "bytes");
    report(&format!("{name}.max"), percentile(&bytes, 100), "bytes");
    report(&format!("{name}.ticks_full"), told.iter().filter(|told| !told.left.room).count() as u64, "count");
    report(&format!("{name}.counted"), told.len() as u64, "count");
}

/// Checks that every client was told of every actor between `before` and `after`: a client told less downloads less.
fn check_all_told(before: &ServerStats, after: &ServerStats, checks: &mut Checks) {
    let client_ticks = after.actors_client_ticks - before.actors_client_ticks;
    let within = after.actors_in_interest - before.actors_in_interest;
    let (shed, untold) = (after.actors_shed - before.actors_shed, after.actors_untold - before.actors_untold);
    let actors = (HUNTERS + PLAYERS) as u64;
    checks.check(NAME, client_ticks > 0 && within >= client_ticks * actors, || {
        format!("{within} actors within {client_ticks} client ticks' interest, fewer than {actors} each")
    });
    checks.check(NAME, (shed, untold) == (0, 0), || format!("overload left out {untold} and shed {shed} actors"));
}

pub struct Gathered<'a> {
    siege: Besieged<'a>,
    hunters: Vec<ActorHandle>,
    /// The ids of the players' actors, by client.
    own: [u16; PLAYERS],
    fifths: Vec<Fifth>,
    /// The datagrams dropped over the judged ticks and those past them, in the outboxes and on the link.
    dropped: u64,
    /// The client the siege had not reached when the wait for it ran out, and the swings begun at it.
    unreached: Option<(usize, u64)>,
}

impl<'a> Gathered<'a> {
    /// The crowd, flown into one ring on level ground, the hunters raised round it, and the siege stood for as long
    /// as B256's and then until it has reached every player.
    pub fn raise(server: &'a Server) -> Self {
        let mut crowd = Crowd::start_full_view(server, PLAYERS);
        crowd.seat(NAME);
        let (centres, floors) = phase("r256.besieged.sites", Kind::SetUp, || sites(REACH_VOXELS));
        let ([x, z], floor) = (centres[0], floors[0]);
        println!("{NAME}: the ring at voxel {x}, {z}, its ground laid at {floor}");
        // One ring, which B256's checks take as its first site's.
        let mut siege = Besieged::of(crowd, [[x, z]; SITES], [floor; SITES]);
        siege.shape = RING;
        phase("r256.besieged.level", Kind::SetUp, || level_site(server, [x, z], floor, REACH_VOXELS));
        phase("r256.besieged.fly", Kind::SetUp, || land_by_the_sides(&mut siege, [x, z]));
        phase("r256.besieged.rings", Kind::SetUp, || siege.lay_rings(1));
        phase("r256.besieged.hands", Kind::SetUp, || siege.crowd.empty_hands());
        phase("r256.besieged.aim", Kind::SetUp, || siege.take_aim());
        for (n, player) in siege.crowd.players.iter_mut().enumerate() {
            let [dx, _, dz] = MorkPosition::of_voxel_centre([x, floor + 1, z]).to(&player.player().position);
            println!("{NAME}: player {n} stands {dx:.2} m, {dz:.2} m from the ring's middle");
        }
        let players: [ActorHandle; PLAYERS] = std::array::from_fn(|n| siege.player_handle(n));
        let hunters = phase("r256.besieged.hunt", Kind::SetUp, || {
            let hunters = siege.raise_hunters([[x, z]], [players], HUNTERS, &raise_places());
            for_ticks(server, blows().ticks, &mut siege.crowd.players, |_, player| {
                player.walk_once_a_tick(MoveInput::neutral());
            });
            hunters
        });
        let own = std::array::from_fn(|n| actor_of(&mut siege.crowd.players[n]));
        let mut gathered = Self { siege, hunters, own, fifths: Vec::new(), dropped: 0, unreached: None };
        phase("r256.besieged.await", Kind::Measuring, || {
            gathered.await_siege();
            let heard = gathered.siege.crowd.players[0].view().last_server_tick;
            gathered.siege.buried_at_start =
                gathered.fresh_hunters(heard).and_then(|hunters| gathered.buried(&hunters));
        });
        gathered
    }

    /// Stands the siege until every client's close hunters have begun, over as many ticks as a fifth of the judged ones
    /// has, what a fifth owes it, or `REACHED_WITHIN_TICKS` have gone by. Each such stretch has a recording of its own,
    /// as the log is read only once it has ended.
    fn await_siege(&mut self) {
        let server = self.siege.crowd.server;
        let fifth = MEASURED.hunt / FIFTHS as u64;
        let began = server.stats().last_tick();
        let (client, fewest, reached) = loop {
            server.record_stages();
            for_ticks(server, fifth, &mut self.siege.crowd.players, |_, player| {
                player.walk_once_a_tick(MoveInput::neutral());
            });
            let log = server.take_stages().expect("recording");
            let least = least_reached(own_swings(log.told(), &self.own), fifth);
            if least.2 || server.stats().last_tick() + fifth > began + REACHED_WITHIN_TICKS {
                break least;
            }
        };
        self.unreached = (!reached).then_some((client, fewest));
        report(&format!("{NAME}.wait"), server.stats().last_tick() - began, "ticks");
    }

    /// Where the first player is told the hunters are, by records all from after the server's tick `after`; none
    /// where it is not told anew of every one within `FRESH_WITHIN_TICKS`.
    fn fresh_hunters(&mut self, after: u64) -> Option<Vec<MorkPosition>> {
        let kind = crate::support::straight_kind();
        let server = self.siege.crowd.server;
        let until = server.stats().ticks + FRESH_WITHIN_TICKS;
        loop {
            let (_, told) = self.siege.crowd.players[0].told_actors();
            let hunters: Vec<MorkPosition> = told
                .iter()
                .filter(|(word, actor)| *word > after && actor.kind == kind)
                .map(|(_, actor)| actor.state.position)
                .collect();
            if hunters.len() == HUNTERS {
                return Some(hunters);
            }
            if server.stats().ticks >= until {
                return None;
            }
            for_ticks(server, 1, &mut self.siege.crowd.players, |_, player| {
                player.walk_once_a_tick(MoveInput::neutral());
            });
        }
    }

    /// `Besieged::buried` of the one ring's `hunters`.
    fn buried(&mut self, hunters: &[MorkPosition]) -> Option<Vec<f32>> {
        let sites = std::array::from_fn(|site| if site == 0 { hunters.to_vec() } else { Vec::new() });
        self.siege.buried(&sites)
    }

    /// The siege for `ticks`, the hunters at the wall and the players building, with what each fifth sent the clients
    /// kept to be judged and the bytes of the whole reported.
    pub fn besiege(&mut self, ticks: u64) {
        let server = self.siege.crowd.server;
        let (kind, placed) = (crate::support::straight_kind(), crate::support::placed_block());
        let identities: [Fingerprint; PLAYERS] = std::array::from_fn(|n| self.siege.crowd.players[n].identity());
        let (centre, builders) = (self.siege.centres[0], &mut self.siege.builders);
        let (players, breached, deepest) =
            (&mut self.siege.crowd.players, &mut self.siege.breached, &mut self.siege.deepest[0]);
        let fifths = &mut self.fifths;
        let before = server.stats();
        let carried_before = server.datagram_bytes_by_player();
        let mut frame = |n: usize, player: &mut ScriptedClient| {
            player.build_once_a_tick(|player, tick| builders[n].build(player, tick, placed));
            let (_, told) = player.told_actors();
            if n == 0 {
                let hunters = told.iter().filter(|(_, actor)| actor.kind == kind);
                let (inside, depth) = RING.come_to(centre, hunters.map(|(_, actor)| &actor.state.position));
                *breached += u64::from(inside > 0);
                *deepest = deepest.max(depth);
            }
        };
        let mut after = before.clone();
        for fifth in 0..FIFTHS as u64 {
            let share = ticks * (fifth + 1) / FIFTHS as u64 - ticks * fifth / FIFTHS as u64;
            for_ticks(server, share, players, &mut frame);
            let now = server.stats();
            fifths.push(Fifth {
                ticks: after.last_tick() + 1..=now.last_tick(),
                carried: identities.map(|player| carried(&after, &now, player)),
            });
            after = now;
        }
        let carried_after = server.datagram_bytes_by_player();
        for_ticks(server, LAST_WORDS_TICKS, players, &mut frame);
        let end = server.stats();
        let dropped = |stats: &ServerStats| stats.datagrams_dropped + stats.link.datagrams_dropped;
        self.dropped = dropped(&end) - dropped(&before);
        report_bytes(&before, &after, [&carried_before, &carried_after]);
        self.siege.around = Some((before, after));
        self.siege.window = ticks;
    }

    /// The numbers of the judged ticks.
    fn judged(&self) -> RangeInclusive<u64> {
        let (first, last) = (self.fifths.first().expect("a fifth"), self.fifths.last().expect("a fifth"));
        *first.ticks.start()..=*last.ticks.end()
    }

    /// Checks that no period was skipped within the judged ticks, as a slow server sends less a second, and reports the
    /// skipped ones by fifth.
    fn check_skipped(&self, log: &StageLog, checks: &mut Checks) {
        let mut all = 0;
        for (at, fifth) in self.fifths.iter().enumerate() {
            // The numbers no tick ran under, those after the fifth's last tick among them: it is they that stretch it.
            let ran = log.ticks().iter().filter(|tick| fifth.ticks.contains(&tick.tick)).count() as u64;
            let skipped = (fifth.ticks.end() + 1 - fifth.ticks.start()).saturating_sub(ran);
            report(&format!("{NAME}.fifth{}.skipped", at + 1), skipped, "ticks");
            all += skipped;
        }
        checks.check_measured(NAME, all == 0, || format!("{all} judged ticks were skipped: the run is void"));
    }

    /// Checks that a block broke in each fifth.
    fn check_breaks(&self, ticks: &[&TickStages], checks: &mut Checks) {
        for (at, fifth) in self.fifths.iter().enumerate() {
            let breaks: u64 = ticks
                .iter()
                .filter(|tick| fifth.ticks.contains(&tick.tick))
                .map(|tick| u64::from(tick.bashes.breaks))
                .sum();
            let name = format!("{NAME}.fifth{}", at + 1);
            checks.check(&name, breaks > 0, || "no block broke: the run is void".to_owned());
        }
    }

    /// Checks that in each fifth every client's own close hunters began `OWN_SWINGS_A_SECOND_LEAST` swings a second,
    /// and reports the fewest at any client, with each client's count.
    fn check_siege(&self, told: &[ToldTick], checks: &mut Checks) {
        for (at, fifth) in self.fifths.iter().enumerate() {
            let swings = own_swings(told.iter().filter(|told| fifth.ticks.contains(&told.tick)), &self.own);
            let ticks = (fifth.ticks.end() + 1).saturating_sub(*fifth.ticks.start());
            let (client, fewest, reached) = least_reached(swings, ticks);
            let name = format!("{NAME}.fifth{}", at + 1);
            println!("{name}: swings begun by each client's own close hunters {swings:?}");
            report(&format!("{name}.own_close_swings.fewest"), fewest, "swings");
            checks.check(&name, reached, || {
                format!("client {client}'s own close hunters began {fewest} swings in {ticks} ticks")
            });
        }
    }

    /// Reports and checks, from what `log` says of each client and tick, the bytes its actors took, the words left
    /// waiting and the siege of each client.
    fn report_told(&self, log: &StageLog, checks: &mut Checks) {
        let kind = crate::support::straight_kind();
        let bash = crate::support::shared().actors().hunt_table().bash(kind).expect("the hunter bashes");
        let judged = self.judged();
        let ticks = log.ticks().iter().filter(|tick| judged.contains(&tick.tick)).count();
        let of_judged: Vec<ToldTick> = log.told().iter().filter(|told| judged.contains(&told.tick)).copied().collect();
        checks.check(NAME, ticks > 0 && of_judged.len() >= ticks * PLAYERS, || {
            format!("{} of {} client ticks were kept: the run is void", of_judged.len(), ticks * PLAYERS)
        });
        report_actor_bytes(&of_judged, crate::support::server_content().world.told.bytes_per_tick);
        report_waiting(&of_judged, duration_ticks(bash.windup_s, TICK_HZ));
        check_waiting(log.told(), checks);
        self.check_siege(&of_judged, checks);
        self.report_worst(log);
    }

    /// Reports, for each fifth, the worst its download could be: the most that anything but actors took of any
    /// client's connection, the actors at the whole of their budget in every tick and blocks breaking at the server's
    /// cap in every tick.
    fn report_worst(&self, log: &StageLog) {
        let content = crate::support::server_content();
        let budget = content.world.told.bytes_per_tick;
        let cap = content.world.bash.expect("the content states bashing").breaks_per_tick;
        let every_tick = |bytes: u32| f64::from(bytes) * f64::from(TICK_HZ) * 8.0 / 1000.0;
        let breaks = every_tick(EDITS_HEADER_BYTES + PACKET_BYTES + cap * BREAK_BYTES);
        for (at, fifth) in self.fifths.iter().enumerate() {
            let other = self
                .own
                .iter()
                .zip(fifth.carried)
                .map(|(&own, (bytes, over))| {
                    let actors: u64 = log
                        .told()
                        .iter()
                        .filter(|told| told.own == own && fifth.ticks.contains(&told.tick))
                        .map(|told| u64::from(told.bytes))
                        .sum();
                    #[allow(clippy::cast_precision_loss)] // a fifth's few bytes
                    let rest = bytes.saturating_sub(actors) as f64;
                    rest * 8.0 / 1000.0 / over.as_secs_f64().max(1e-3)
                })
                .fold(0.0, f64::max);
            let worst = other + every_tick(budget) + breaks;
            report(&format!("{NAME}.fifth{}.download.worst", at + 1), worst, "kbit/s");
        }
    }

    /// Reports the siege's figures from its ticks in `log`, and checks that it was the siege the design means.
    pub fn report(&mut self, log: &StageLog, checks: &mut Checks) {
        let (before, after) = self.siege.around.take().expect("the siege was run");
        let hunters = self.fresh_hunters(log.ticks().last().expect("a tick of the siege").tick);
        let buried_at_end = hunters.as_ref().and_then(|hunters| self.buried(hunters));
        checks.check(NAME, buried_at_end.is_some() && self.siege.buried_at_start.is_some(), || {
            "the first player was not told anew of all the hunters and walls: the run is void".to_owned()
        });
        if let Some(hunters) = &hunters {
            let (inside, depth) = RING.come_to(self.siege.centres[0], hunters.iter());
            checks.check(NAME, inside == 0, || format!("{inside} hunters ended inside the ring: the run is void"));
            self.siege.deepest[0] = self.siege.deepest[0].max(depth);
        }
        check_buried(NAME, self.siege.buried_at_start.as_deref(), buried_at_end.as_deref(), checks);
        checks.check(NAME, self.unreached.is_none(), || {
            let (client, swings) = self.unreached.expect("unreached");
            format!(
                "the siege never reached client {client}, whose own close hunters began {swings} swings in the wait's \
                 last fifth: the run is void"
            )
        });
        // The judged ticks alone, as the download's fifths are: the log goes on past them.
        let judged = self.judged();
        let ticks: Vec<&TickStages> = log.ticks().iter().filter(|tick| judged.contains(&tick.tick)).collect();
        check_fifths(NAME, &ticks, HUNTERS, false, checks);
        for (at, fifth) in self.fifths.iter().enumerate() {
            let of: Vec<&TickStages> = ticks.iter().copied().filter(|tick| fifth.ticks.contains(&tick.tick)).collect();
            check_cracks(&format!("{NAME}.fifth{}", at + 1), &of, log.told(), &self.own, checks);
        }
        self.check_breaks(&ticks, checks);
        self.check_skipped(log, checks);
        for (at, fifth) in self.fifths.iter().enumerate() {
            let (name, rate) = (format!("{NAME}.fifth{}", at + 1), fifth.busiest_rate());
            report(&format!("{name}.download"), rate, "kbit/s");
            checks.check_measured(&name, rate <= steady_budget(), || {
                format!("the busiest download is {rate} kbit/s, over {}", steady_budget())
            });
        }
        check_all_told(&before, &after, checks);
        self.report_told(log, checks);
        let breached = self.siege.breached;
        checks.check(NAME, breached == 0, || format!("the ring was breached, seen on {breached} frames: void"));
        report(&format!("{NAME}.hits"), after.bash_hits - before.bash_hits, "hits");
        let builds = check_builds_land(NAME, &before, &after, self.siege.window, checks);
        report(&format!("{NAME}.builds"), builds, "builds");
        let dropped = self.dropped;
        checks.check(NAME, dropped == 0, || format!("{dropped} datagrams dropped: the run is void"));
        report(&format!("{NAME}.datagrams_dropped"), dropped, "datagrams");
        report(&format!("{NAME}.deepest"), f64::from(self.siege.deepest[0]), "m");
    }
}
