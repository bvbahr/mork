//! The client's content, handed to C as plain data: the C client never parses content itself, it
//! asks the core, which validates it once (PILLARS.md, "Typed moddability").

use std::path::Path;

use mork_core::content::{ClientContent, Content, ContentError};
use mork_core::session::MorkSessionSpec;

/// What the client needs from its content before it can open a window or a connection.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MorkSettings {
    /// Goes into `MorkConfig::net_threads`.
    pub net_threads: u32,
    /// Goes into `MorkConfig::worker_threads`.
    pub worker_threads: u32,
    /// What the client asks of a session: the window of chunks it holds, the spare slots and the
    /// actors it draws.
    pub session: MorkSessionSpec,
    pub window_width: u32,
    pub window_height: u32,
    /// Server ticks a visit listens to, and how long it may wait beyond the time they take.
    pub visit_ticks: u32,
    pub visit_timeout_ms: u32,
    /// The cube of chunks a visit holds: its centre, in chunk coordinates, and the chunks on each
    /// side of it. The content check has made sure it fits the session and the world.
    pub visit_centre: [i32; 3],
    pub visit_radius: u32,
}

impl MorkSettings {
    pub fn load(folder: &Path) -> Result<Self, ContentError> {
        ClientContent::load(folder).map(Self::from)
    }
}

impl From<ClientContent> for MorkSettings {
    fn from(content: ClientContent) -> Self {
        Self {
            net_threads: content.net_threads,
            worker_threads: content.worker_threads,
            session: MorkSessionSpec {
                resident_chunks: content.world.resident_chunks,
                spare_slots: content.world.spare_slots,
                actors: content.world.actors,
            },
            window_width: content.window.width,
            window_height: content.window.height,
            visit_ticks: content.visit.ticks,
            visit_timeout_ms: content.visit.timeout_ms,
            visit_centre: content.visit.chunks.centre,
            visit_radius: content.visit.chunks.radius,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_content_becomes_settings() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../content");
        let settings = MorkSettings::load(&folder).expect("the shipped client content loads");
        assert!(settings.net_threads >= 1 && settings.window_width > 0 && settings.window_height > 0);
    }
}
