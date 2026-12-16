//! The told wire's timing (D-PLHL4VJV6T22U665), which both sides derive from the tick rate: the floor interval `N`,
//! the ticks between sends of an actor that is not among the told every tick, and the expiry horizon `E_t`, how
//! long a told actor may go unheard before the client expires it. The server derives `E_t` from its covered loss
//! trace and the `Welcome` carries it; the client judges the `Welcome` against the same bounds, so that no
//! configuration the server accepts is refused by its clients, and none it refuses is sent.
//!
//! One rule: 1 <= `N` < `E_t` <= 255. `N` is at least one because a zero interval has no classes; `E_t` is at
//! most 255 because a departure's age is a byte; `E_t` is past `N` so that the horizon outlasts a floor interval
//! with room for at least a tick of delay or loss.

use std::fmt;

pub mod budget;

/// The longest horizon the wire holds: a departure's age is a byte, and every send of one falls within `E_t`.
pub const MAX_EXPIRY_TICKS: u32 = u8::MAX as u32;

/// The floor interval `N` in issued ticks: half a second of them.
pub const fn floor_interval(tick_hz: u32) -> u32 {
    tick_hz / 2
}

/// The bound a tick rate and horizon break.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ToldBound {
    /// `N` is zero.
    NoFloorInterval { tick_hz: u32 },
    /// `E_t` is not past `N`.
    ExpiryNotPastFloor { floor_interval: u32, expiry_ticks: u32 },
    /// `E_t` is past what a byte holds, or past what `u32` holds when derived (`None`).
    ExpiryTooLong { expiry_ticks: Option<u32> },
}

impl fmt::Display for ToldBound {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoFloorInterval { tick_hz } => {
                write!(out, "a floor interval of at least 1 tick needs a tick rate of at least 2 Hz, not {tick_hz} Hz")
            }
            Self::ExpiryNotPastFloor { floor_interval, expiry_ticks } => {
                write!(out, "an expiry of {expiry_ticks} ticks is not past the floor interval of {floor_interval}")
            }
            Self::ExpiryTooLong { expiry_ticks: Some(ticks) } => {
                write!(out, "an expiry of {ticks} ticks is past the {MAX_EXPIRY_TICKS} a departure's age holds")
            }
            Self::ExpiryTooLong { expiry_ticks: None } => {
                write!(out, "the expiry overflows 32 bits, past the {MAX_EXPIRY_TICKS} a departure's age holds")
            }
        }
    }
}

/// `E_t` = (L + 1) x `N` + delay ticks, for `losses_covered` consecutive lost updates of one actor and a delay and
/// reordering bound of `delay_ms`, or the bound the configuration breaks.
pub fn expiry_ticks(tick_hz: u32, losses_covered: u32, delay_ms: u32) -> Result<u8, ToldBound> {
    let floor = floor_interval(tick_hz);
    let delay_ticks = (u64::from(delay_ms) * u64::from(tick_hz)).div_ceil(1000);
    let expiry = losses_covered
        .checked_add(1)
        .and_then(|periods| periods.checked_mul(floor))
        .and_then(|loss| u32::try_from(delay_ticks).ok().and_then(|delay| loss.checked_add(delay)));
    let expiry = expiry.ok_or(ToldBound::ExpiryTooLong { expiry_ticks: None })?;
    let expiry_ticks = u8::try_from(expiry).map_err(|_| ToldBound::ExpiryTooLong { expiry_ticks: Some(expiry) })?;
    check(tick_hz, expiry_ticks).map(|()| expiry_ticks)
}

/// Whether `expiry_ticks` is a horizon the tick rate admits: 1 <= `N` < `E_t`.
pub fn check(tick_hz: u32, expiry_ticks: u8) -> Result<(), ToldBound> {
    let (floor, expiry) = (floor_interval(tick_hz), u32::from(expiry_ticks));
    if floor == 0 {
        return Err(ToldBound::NoFloorInterval { tick_hz });
    }
    if floor >= expiry {
        return Err(ToldBound::ExpiryNotPastFloor { floor_interval: floor, expiry_ticks: expiry });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_at_thirty_hertz_derive_forty_eight_ticks() {
        assert_eq!((floor_interval(30), expiry_ticks(30, 2, 100)), (15, Ok(48)));
    }

    #[test]
    fn the_delay_rounds_up_to_whole_ticks() {
        // 1 ms at 30 Hz is 0.03 ticks, which still takes one.
        assert_eq!(expiry_ticks(30, 2, 1), Ok(46));
        assert_eq!(expiry_ticks(30, 2, 0), Ok(45));
        assert_eq!(expiry_ticks(30, 2, 34), Ok(47), "34 ms is 1.02 ticks, two");
    }

    #[test]
    fn a_tick_rate_of_159_hertz_is_admitted_and_160_refused_at_the_defaults() {
        assert_eq!(expiry_ticks(159, 2, 100), Ok(253), "3 x 79 + 16");
        assert_eq!(expiry_ticks(160, 2, 100), Err(ToldBound::ExpiryTooLong { expiry_ticks: Some(256) }), "3 x 80 + 16");
    }

    #[test]
    fn no_loss_and_no_delay_leave_a_horizon_that_is_not_past_the_floor() {
        assert_eq!(expiry_ticks(30, 0, 0), Err(ToldBound::ExpiryNotPastFloor { floor_interval: 15, expiry_ticks: 15 }));
        assert!(expiry_ticks(30, 0, 1).is_ok(), "a tick of delay is enough");
    }

    #[test]
    fn a_floor_interval_of_nothing_is_refused() {
        assert_eq!(expiry_ticks(1, 2, 100), Err(ToldBound::NoFloorInterval { tick_hz: 1 }));
        assert_eq!(check(0, 9), Err(ToldBound::NoFloorInterval { tick_hz: 0 }));
    }

    #[test]
    fn an_overflowing_derivation_is_a_refusal_and_not_a_wrap() {
        assert_eq!(expiry_ticks(30, u32::MAX, 100), Err(ToldBound::ExpiryTooLong { expiry_ticks: None }));
        assert_eq!(expiry_ticks(30, u32::MAX - 1, 0), Err(ToldBound::ExpiryTooLong { expiry_ticks: None }));
    }

    #[test]
    fn the_client_s_check_names_each_bound_by_value() {
        assert_eq!(check(30, 16), Ok(()));
        assert_eq!(check(30, 15), Err(ToldBound::ExpiryNotPastFloor { floor_interval: 15, expiry_ticks: 15 }));
        assert_eq!(check(509, 255), Ok(()), "N 254 is the most a byte of horizon admits");
        assert_eq!(check(510, 255), Err(ToldBound::ExpiryNotPastFloor { floor_interval: 255, expiry_ticks: 255 }));
        assert!(check(30, 0).is_err());
    }
}
