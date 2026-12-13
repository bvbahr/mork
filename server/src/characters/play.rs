//! Exact fractions of a second without a growing denominator. Each digit has a radix equal to
//! the largest power of one prime within the rate bound. Their product is `lcm(1..=MAX_TICK_HZ)`,
//! so long division of any tick remainder ends exactly. Most significant digit first for Ord.
use mork_core::content::MAX_TICK_HZ;

// The number and order of digits are part of the save format.
const DIGITS: usize = 168;
const RADICES: [u16; DIGITS] = {
    const FORMAT_RATE: u16 = 1000;
    assert!(MAX_TICK_HZ == FORMAT_RATE as u32);
    let mut result = [0; DIGITS];
    let mut count = 0;
    let mut prime = 2_u16;
    while prime <= FORMAT_RATE {
        let mut divisor = 2;
        while divisor <= prime / divisor && !prime.is_multiple_of(divisor) {
            divisor += 1;
        }
        if divisor > prime / divisor {
            let mut power = prime;
            while power <= FORMAT_RATE / prime {
                power *= prime;
            }
            result[count] = power;
            count += 1;
        }
        prime += 1;
    }
    assert!(count == DIGITS);
    result
};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Play {
    pub(crate) seconds: u64,
    pub(crate) fraction: [u16; DIGITS],
}

impl Play {
    pub(crate) const ZERO: Self = Self { seconds: 0, fraction: [0; DIGITS] };

    pub(crate) fn valid(&self) -> bool {
        self.fraction.iter().zip(RADICES).all(|(&digit, base)| digit < base)
    }

    pub(super) fn plus(mut self, ticks: u64, hz: u32) -> Self {
        let mut remainder = ticks % u64::from(hz);
        let mut carry = 0;
        if remainder != 0 {
            for (digit, base) in self.fraction.iter_mut().zip(RADICES) {
                remainder *= u64::from(base);
                *digit += u16::try_from(remainder / u64::from(hz)).expect("one digit");
                remainder %= u64::from(hz);
            }
            debug_assert_eq!(remainder, 0);
            for (digit, base) in self.fraction.iter_mut().zip(RADICES).rev() {
                *digit += carry;
                carry = u16::from(*digit >= base);
                *digit -= carry * base;
            }
        }
        if let Some(seconds) = self.seconds.checked_add(ticks / u64::from(hz) + u64::from(carry)) {
            self.seconds = seconds;
        } else {
            self.seconds = u64::MAX;
            self.fraction = RADICES.map(|base| base - 1);
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_rates_complete_a_second_exactly() {
        let second = Play::ZERO.plus(1, 1);
        for hz in 1..=MAX_TICK_HZ {
            let less = Play::ZERO.plus(u64::from(hz - 1), hz);
            assert!(less.valid() && less < second);
            assert_eq!(less.plus(1, hz), second);
        }
        assert_eq!(Play::ZERO.plus(29, 30).plus(1, 20), second.plus(1, 60));
    }
}
