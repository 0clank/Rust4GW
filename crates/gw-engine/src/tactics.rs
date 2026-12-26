//! Fighting by rules: which skill to use next, on whom, and why.
//!
//! The rules of each skill come from JSON files, see `docs/skill-rules.md`. There are no lists of combos: each skill says what
//! it needs, and that is compared with what the game shows right now, such as the combo point on the foe.
//!
//! - [`rules`] is what the files say.
//! - `decide` chooses the next skill. It only looks at values that it is given.
//! - `play` reads these values, uses the skill, and looks whether it worked.
//! - `losses` guesses how soon a foe will be dead.
//! - `spirits` knows which spirits the player has made.
//! - `swaps` takes another weapon set for a skill or a moment.
//! - `help` heals and revives the party when no foe is near.

mod decide;
mod help;
mod losses;
mod play;
pub mod rules;
mod spirits;
mod swaps;

pub(crate) use help::fallen;
pub(crate) use play::Memory;
pub use play::overview;
pub use rules::{BuildRules, RuleBook, SkillRule};
pub use swaps::{Swap, Use};
