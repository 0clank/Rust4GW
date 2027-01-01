//! One number for everything that happens in a run, to tell after a change that is only meant to make the simulation faster whether
//! everything is still exactly the same.

use std::fmt::{self, Write as _};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gw_sim::{Sim, World};

/// Between two looks at where everybody is, and how they are.
const EVERY: Duration = Duration::from_millis(100);

/// FNV-1a: http://www.isthe.com/chongo/tech/comp/fnv/
struct Sum(u64);

impl Sum {
    fn add(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = (self.0 ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3);
        }
    }
}

impl fmt::Write for Sum {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.add(text.as_bytes());
        Ok(())
    }
}

#[derive(Clone)]
pub struct Fingerprint(Arc<Mutex<Sum>>);

impl Fingerprint {
    /// Looks at everybody from now on.
    pub fn watch(sim: &Sim) -> Self {
        let sum = Self(Arc::new(Mutex::new(Sum(0xcbf2_9ce4_8422_2325))));
        let own = sum.clone();
        sim.world(|world| look(world, own));
        sum
    }

    /// Adds what the bot says.
    pub fn says(&self, text: &str) {
        if let Ok(mut sum) = self.0.lock() {
            sum.add(text.as_bytes());
        }
    }

    /// The number, with everything that has happened in it too.
    pub fn read(&self, sim: &Sim) -> u64 {
        let Ok(mut sum) = self.0.lock() else {
            return 0;
        };
        for entry in sim.log() {
            // A sum cannot fail
            let _ = write!(sum, "{entry:?}");
        }
        sum.0
    }
}

fn look(world: &mut World, sum: Fingerprint) {
    if let Ok(mut sum) = sum.0.lock() {
        for (_, is_awake, agent, health) in world.fighting() {
            let numbers = [
                agent.id.0,
                agent.plane,
                u32::from(is_awake),
                agent.position.x.to_bits(),
                agent.position.y.to_bits(),
                agent.velocity.0.to_bits(),
                agent.velocity.1.to_bits(),
                agent.energy.to_bits(),
                health.to_bits(),
            ];
            for number in numbers {
                sum.add(&number.to_le_bytes());
            }
        }
    }
    world.after(EVERY, |world| look(world, sum));
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use gw_core::{Command, Control, MapId, Position, Session};
    use gw_sim::{Foe, Map, Scenario, ms};

    fn of_a_walk(seed: u64, to: f32) -> u64 {
        let map = Map::explorable(MapId(1), Position::default()).foe(Foe::at(900.0, 0.0));
        let sim = Scenario::new(map).seed(seed).start();
        let fingerprint = Fingerprint::watch(&sim);
        let session = Session::new(&sim, Control::new(), 1, |_| {});
        session.send(Command::Move(Position::new(to, 0.0))).unwrap();
        session.sleep(ms(3_000)).unwrap();
        fingerprint.read(&sim)
    }

    #[test]
    fn it_is_only_the_same_if_everything_is() {
        assert_eq!(of_a_walk(1, 300.0), of_a_walk(1, 300.0));
        // The log only differs in the command, and after that by the place of the player
        assert_ne!(of_a_walk(1, 300.0), of_a_walk(1, 300.1));
    }
}
