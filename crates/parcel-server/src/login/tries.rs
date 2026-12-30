//! Slows down guessing without shutting out the owner.
//!
//! Wrong tries are counted per sender, and once more for all strangers together, because an attacker may
//! have many addresses. After a few free tries the waits grow, but never beyond a limit. A browser that
//! was logged in before is no stranger: it has a count of its own, so nobody else can make it wait.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Sender {
    /// A browser that was logged in before. Holds the hash of its token.
    Known([u8; 32]),
    Stranger(IpAddr),
}

impl Sender {
    pub fn stranger(address: IpAddr) -> Self {
        Self::Stranger(match address.to_canonical() {
            // One home or one rented server has a whole /64, so its addresses count as one.
            IpAddr::V6(address) => Ipv6Addr::from_bits(address.to_bits() >> 64 << 64).into(),
            address => address,
        })
    }
}

struct Pace {
    /// Wrong tries before the first wait.
    free: u32,
    /// Doubles with every further wrong try.
    first: Duration,
    longest: Duration,
    /// After this time without a wrong try everything is forgotten.
    memory: Duration,
}

const ONE_SENDER: Pace = Pace {
    free: 3,
    first: Duration::from_secs(5),
    longest: Duration::from_secs(10 * 60),
    memory: Duration::from_secs(24 * 60 * 60),
};
const ALL_STRANGERS: Pace =
    Pace { free: 30, first: Duration::from_secs(1), longest: Duration::from_secs(30), memory: Duration::from_secs(60 * 60) };

#[derive(Debug, Clone, Copy, Default)]
struct Count {
    wrong: u32,
    last: Option<Instant>,
}

impl Count {
    fn wait(&self, pace: &Pace, now: Instant) -> Duration {
        let (Some(last), Some(further)) = (self.last, self.wrong.checked_sub(pace.free)) else { return Duration::ZERO };
        let pause = pace.first.saturating_mul(1 << further.min(20)).min(pace.longest);
        (last + pause).saturating_duration_since(now)
    }

    fn add(&mut self, pace: &Pace, now: Instant) {
        if self.is_old(pace, now) {
            self.wrong = 0;
        }
        *self = Self { wrong: self.wrong + 1, last: Some(now) };
    }

    fn is_old(&self, pace: &Pace, now: Instant) -> bool {
        self.last.is_none_or(|last| now.saturating_duration_since(last) >= pace.memory)
    }
}

#[derive(Default)]
pub struct Tries {
    senders: HashMap<Sender, Count>,
    strangers: Count,
}

impl Tries {
    /// How long this sender has to wait before the next try.
    fn wait(&self, sender: &Sender, now: Instant) -> Duration {
        let own = self.senders.get(sender).map_or(Duration::ZERO, |count| count.wait(&ONE_SENDER, now));
        match sender {
            Sender::Known(_) => own,
            Sender::Stranger(_) => own.max(self.strangers.wait(&ALL_STRANGERS, now)),
        }
    }

    /// Begins a try, or returns how long to wait. The try counts as wrong at once and until
    /// [`Tries::right`] is called. Otherwise many tries at the same moment would all be free.
    pub fn begin(&mut self, sender: &Sender, now: Instant) -> Result<(), Duration> {
        let wait = self.wait(sender, now);
        if !wait.is_zero() {
            return Err(wait);
        }
        self.senders.retain(|_, count| !count.is_old(&ONE_SENDER, now));
        self.senders.entry(sender.clone()).or_default().add(&ONE_SENDER, now);
        if let Sender::Stranger(_) = sender {
            self.strangers.add(&ALL_STRANGERS, now);
        }
        Ok(())
    }

    /// Returns how long to wait before the next try. The wait starts now, not when the try began.
    pub fn wrong(&mut self, sender: &Sender, now: Instant) -> Duration {
        if let Some(count) = self.senders.get_mut(sender) {
            count.last = Some(now);
        }
        self.wait(sender, now)
    }

    pub fn right(&mut self, sender: &Sender) {
        self.senders.remove(sender);
        if let Sender::Stranger(_) = sender {
            self.strangers.wrong = self.strangers.wrong.saturating_sub(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECOND: Duration = Duration::from_secs(1);

    fn address(last: u32) -> Sender {
        Sender::stranger(IpAddr::V4((0x0a00_0000 + last).into()))
    }

    #[test]
    fn waits_grow_and_end_with_the_right_password() {
        let mut tries = Tries::default();
        let mut now = Instant::now();
        let me = address(1);
        let mut waits = vec![];
        for _ in 0..12 {
            tries.begin(&me, now).unwrap();
            let wait = tries.wrong(&me, now);
            if !wait.is_zero() {
                assert_eq!(tries.begin(&me, now + wait / 2), Err(wait - wait / 2));
            }
            waits.push(wait.as_secs());
            now += wait;
        }
        assert_eq!(waits, [0, 0, 5, 10, 20, 40, 80, 160, 320, 600, 600, 600]);
        assert!(tries.wait(&address(2), now).is_zero(), "somebody else does not wait");

        tries.begin(&me, now).unwrap();
        tries.right(&me);
        assert!(tries.wait(&me, now).is_zero());
    }

    #[test]
    fn a_day_later_everything_is_forgotten() {
        let mut tries = Tries::default();
        let now = Instant::now();
        for _ in 0..3 {
            tries.begin(&address(1), now).unwrap();
        }
        assert!(tries.begin(&address(1), now).is_err());
        let tomorrow = now + ONE_SENDER.memory;
        tries.begin(&address(1), tomorrow).unwrap();
        assert!(tries.wait(&address(1), tomorrow).is_zero());
    }

    #[test]
    fn many_addresses_together_are_slowed_down_but_not_the_owner() {
        let mut tries = Tries::default();
        let start = Instant::now();
        let mut now = start;
        let mut checked = 0;
        for guess in 0.. {
            if now > start + 3600 * SECOND {
                break;
            }
            match tries.begin(&address(guess), now) {
                Ok(()) => checked += 1,
                Err(wait) => now += wait,
            }
        }
        assert!(checked < 160, "{checked} guesses in an hour");
        assert!(tries.wait(&address(u32::MAX >> 8), now) <= 30 * SECOND, "a new device never waits long");

        let owner = Sender::Known([7; 32]);
        assert!(tries.begin(&owner, now).is_ok());
        assert!(tries.wait(&owner, now).is_zero());
    }

    #[test]
    fn a_whole_ipv6_network_is_one_sender() {
        let sender = |text: &str| Sender::stranger(text.parse().unwrap());
        assert_eq!(sender("2001:db8:1:2::1"), sender("2001:db8:1:2:ffff::9"));
        assert_ne!(sender("2001:db8:1:2::1"), sender("2001:db8:1:3::1"));
        assert_eq!(sender("::ffff:10.0.0.1"), address(1));
    }
}
