//! Several clients of the user in one party: the leader invites, and the others follow it and fight at its side.
//!
//! No messages go between the clients. A follower reads the client of its leader, which runs on the same computer: where it is,
//! in which district and party. So it finds the leader again after a lost command, a crash or a restart.
//!
//! In the original only `Follower.au3` is about other players. It follows the first one it finds, and does nothing in outposts.

use std::sync::Arc;
use std::time::Duration;

use gw_api::teams::{leave_party, party_limit};
use gw_api::travel::travel_to_district;
use gw_core::{
    Agent, Command, Error, Game, Instance, MapId, MapState, Position, Result, Session, range,
};

use crate::Ended;
use crate::combat::FightOptions;
use crate::loot::Looter;
use crate::loot_rules::LootRules;
use crate::survival::is_other_player;
use crate::tactics::RuleBook;
use crate::targets::Leash;
use crate::watch::View;

const INVITE_AGAIN: Duration = Duration::from_secs(5);
/// Loading a map and leaving another party take their time.
const GATHER_LIMIT: Duration = Duration::from_secs(3 * 60);
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// Invites these characters until all of them are in the party. Only in outposts, and they have to accept by themselves, as
/// [`follow`] does. Heroes leave if there is no room for everyone.
// Utils.au3: InvitePlayer. The original does not look whether they come
pub fn gather(session: &Session, names: &[String]) -> Result<()> {
    if names.is_empty() {
        return Ok(());
    }
    if session.map()?.instance != Instance::Outpost {
        return Err(Error::Refused(
            "others can only join the party in an outpost".into(),
        ));
    }
    let expected = names.len() as u32 + 1;
    let party = session.party()?;
    if party.players >= expected {
        return Ok(());
    }
    let missing = (expected - party.players) as usize;
    if party.size() + missing > party_limit(session)? as usize && !party.heroes.is_empty() {
        session.info("The heroes leave, to make room for the others");
        session.send(Command::KickAllHeroes)?;
    }
    session.info(format!("Inviting {}", names.join(", ")));
    let mut invited_at = None;
    let waited = session.wait_until("inviting the others", GATHER_LIMIT, LOOK_AGAIN, || {
        if session.party()?.players >= expected {
            return Ok(true);
        }
        let now = session.now();
        if invited_at.is_none_or(|at| now.saturating_sub(at) >= INVITE_AGAIN) {
            invited_at = Some(now);
            // Those who are in the party already are not harmed by another invitation
            for name in names {
                match session.send(Command::Invite(name.clone())) {
                    Err(Error::CommandLost(_)) => {}
                    sent => sent?,
                }
            }
        }
        Ok(false)
    });
    match waited {
        Err(Error::Timeout { limit, .. }) => Err(Error::Failed(format!(
            "not everyone has joined the party within {} s: {}",
            limit.as_secs(),
            names.join(", ")
        ))),
        Err(error) => Err(error),
        Ok(()) => {
            session.info("Everyone is in the party");
            Ok(())
        }
    }
}

/// Whom to follow, and how.
pub struct Following<'a> {
    /// The client of the leader. Nothing is sent to it.
    pub leader: &'a dyn Game,
    /// For the messages.
    pub name: String,
    /// How to use the skills. `None`: from 1 to 8.
    pub rules: Option<Arc<RuleBook>>,
    pub loot: LootRules,
}

// Follower.py: LIMIT_OUTSIDE, LIMIT_IN_OUTPOST. The original waits without end
const LIMIT_OUTSIDE: Duration = Duration::from_secs(10 * 60);
const LIMIT_IN_OUTPOST: Duration = Duration::from_secs(30 * 60);
/// Clients in one party do not change the map at exactly the same time. Only after this long are they taken to be apart.
const APART: Duration = Duration::from_secs(20);
const ACCEPT_AGAIN: Duration = Duration::from_secs(3);
const RETURN_AGAIN: Duration = Duration::from_secs(5);

/// Foes this close are fought, and items picked up.
// Follower.au3: FOLLOWER_AGGRO_RANGE
const FIGHT_RANGE: f32 = 1_010.0;
/// A fight is left when the leader is farther away.
// Follower.au3: FOLLOWER_LEASH_RANGE
const LEASH: f32 = range::SPELLCAST - 200.0;
/// The leader may go on meanwhile.
const FIGHT_LIMIT: Duration = Duration::from_secs(30);

/// Follows the leader until the user stops it: travels to it, joins its party, walks behind it and fights at its side.
///
/// Ends with an error when the leader could not be reached for a long time.
pub fn follow(session: &Session, following: &Following) -> Result<()> {
    let mut follower = Follower::new(session, following);
    session.info(format!("Following {}", following.name));
    loop {
        match follower.step() {
            Ok(Step::Together) => follower.last_together = session.now(),
            Ok(Step::Waiting { what, limit }) => follower.wait_for(what, limit)?,
            // The map changes whenever the leader wants, and a dead player waits for the others
            Err(error)
                if error.is_passing()
                    || matches!(
                        error,
                        Error::PartyWiped
                            | Error::Defeated
                            | Error::Interrupted
                            | Error::CommandLost(_)
                    ) =>
            {
                session.debug(format!("Looking again: {error}"));
                follower.wait_for("the map", LIMIT_OUTSIDE)?;
            }
            Err(error) => return Err(error),
        }
        session.sleep(LOOK_AGAIN)?;
    }
}

enum Step {
    /// All is as it should be.
    Together,
    Waiting {
        what: &'static str,
        limit: Duration,
    },
}

struct Follower<'a> {
    session: &'a Session<'a>,
    following: &'a Following<'a>,
    options: FightOptions,
    looter: Looter,
    last_together: Duration,
    waits_for: Option<&'static str>,
    /// Since when the two are at different places. `None` while they are not.
    apart_since: Option<Duration>,
    /// The area in which it has resigned.
    resigned_in: Option<MapId>,
    accepted_at: Option<Duration>,
    returned_at: Option<Duration>,
}

/// Whether to send something again, and notes that it was sent.
fn is_due(session: &Session, sent_at: &mut Option<Duration>, pause: Duration) -> bool {
    let now = session.now();
    let is_due = sent_at.is_none_or(|at| now.saturating_sub(at) >= pause);
    if is_due {
        *sent_at = Some(now);
    }
    is_due
}

impl<'a> Follower<'a> {
    fn new(session: &'a Session<'a>, following: &'a Following<'a>) -> Self {
        let mut looter = Looter::new(following.loot.clone());
        looter.chests = false;
        Self {
            session,
            following,
            options: FightOptions {
                range: FIGHT_RANGE,
                timeout: FIGHT_LIMIT,
                // The leader decides that
                call_target: false,
                rules: following.rules.clone(),
                ..FightOptions::default()
            },
            looter,
            last_together: session.now(),
            waits_for: None,
            apart_since: None,
            resigned_in: None,
            accepted_at: None,
            returned_at: None,
        }
    }

    /// Something of the leader. That its game was closed must not look as if the own one was.
    fn of_leader<T>(&self, read: impl FnOnce(&dyn Game) -> Result<T>) -> Result<T> {
        read(self.following.leader).map_err(|error| match error {
            Error::GameClosed => {
                Error::Failed(format!("the game of {} was closed", self.following.name))
            }
            error => error,
        })
    }

    fn wait_for(&mut self, what: &'static str, limit: Duration) -> Result<()> {
        if self.waits_for != Some(what) {
            self.waits_for = Some(what);
            self.session.info(format!("Waiting for {what}"));
        }
        if self.session.now().saturating_sub(self.last_together) > limit {
            return Err(Error::Failed(format!(
                "{} could not be followed for {} minutes: still waiting for {what}",
                self.following.name,
                limit.as_secs() / 60
            )));
        }
        Ok(())
    }

    fn step(&mut self) -> Result<Step> {
        let mine = self.session.map()?;
        let theirs = self.of_leader(|leader| leader.map())?;
        if !mine.loaded || mine.instance != Instance::Explorable {
            self.resigned_in = None;
        }
        if !mine.loaded || !theirs.loaded {
            return Ok(Step::Waiting {
                what: "the map",
                limit: LIMIT_OUTSIDE,
            });
        }
        let is_same_party =
            self.session.party_id()? == self.of_leader(|leader| leader.party_id())?;
        let step = match (mine.instance, theirs.instance) {
            (Instance::Outpost, Instance::Outpost) => self.meet(&mine, &theirs, is_same_party)?,
            (Instance::Explorable, Instance::Explorable) if mine.id == theirs.id => {
                self.go_along(&mine)?
            }
            (Instance::Outpost, _) => Step::Waiting {
                what: "the leader to come back to an outpost",
                limit: LIMIT_IN_OUTPOST,
            },
            (Instance::Explorable, _) => self.go_back()?,
            (Instance::Loading, _) => return Err(Error::NotLoaded),
        };
        if matches!(step, Step::Together) {
            self.waits_for = None;
            self.apart_since = None;
        }
        Ok(step)
    }

    /// In outposts: gets to the leader, and into its party.
    fn meet(&mut self, mine: &MapState, theirs: &MapState, is_same_party: bool) -> Result<Step> {
        let session = self.session;
        let district = self.of_leader(|leader| leader.district())?;
        let is_there = mine.id == theirs.id && session.district()? == district;
        if is_there && is_same_party {
            return Ok(Step::Together);
        }
        // The game takes the whole party along, but not all clients show it at once. Leaving it in this moment would part them
        let now = session.now();
        let since = *self.apart_since.get_or_insert(now);
        if session.party()?.players > 1 && now.saturating_sub(since) < APART {
            return Ok(Step::Waiting {
                what: "the party to be complete",
                limit: LIMIT_IN_OUTPOST,
            });
        }
        // An invitation is for a player without a party. With heroes, this party could be the larger one and take the lead
        leave_party(session)?;
        if !is_there {
            travel_to_district(session, theirs.id, district)?;
            return Ok(Step::Waiting {
                what: "an invitation",
                limit: LIMIT_IN_OUTPOST,
            });
        }
        if is_due(session, &mut self.accepted_at, ACCEPT_AGAIN) {
            let party = self.of_leader(|leader| leader.party_id())?;
            // The game ignores it as long as there is no invitation
            session.send(Command::AcceptInvite(party))?;
        }
        Ok(Step::Waiting {
            what: "an invitation",
            limit: LIMIT_IN_OUTPOST,
        })
    }

    /// The leader is elsewhere. As this player has resigned, it can go back once nobody else is left.
    fn go_back(&mut self) -> Result<Step> {
        let session = self.session;
        if session.party()?.defeated && is_due(session, &mut self.returned_at, RETURN_AGAIN) {
            session.send(Command::ReturnToOutpost)?;
        }
        Ok(Step::Waiting {
            what: "the way back to the leader",
            limit: LIMIT_OUTSIDE,
        })
    }

    /// Outside: walks behind the leader, and fights the foes near it.
    fn go_along(&mut self, map: &MapState) -> Result<Step> {
        let session = self.session;
        if self.resigned_in != Some(map.id) {
            // Follower.au3: FollowerFarm resigns too. The party is defeated once everyone has, or is dead
            session.info("Resigning now, so that the leader can end this at any time");
            session.send(Command::Resign)?;
            self.resigned_in = Some(map.id);
            session.sleep_about(LOOK_AGAIN)?;
        }
        let view = View::read(session)?;
        let leader = self.of_leader(find_player)?;
        if view.me.is_dead() {
            return Ok(match leader.is_dead() {
                true => Step::Waiting {
                    what: "the party to go back",
                    limit: LIMIT_OUTSIDE,
                },
                false => Step::Together,
            });
        }
        if view.me.distance_to(&leader) < LEASH {
            let leash = Leash {
                center: leader.position,
                range: FIGHT_RANGE,
            };
            let is_left = || {
                let leader = find_player(self.following.leader);
                let me = session.player();
                matches!((leader, me), (Ok(leader), Ok(me)) if me.distance_to(&leader) > LEASH)
            };
            let options = &self.options;
            let fought = self
                .looter
                .kill_foes_until(session, options, Some(leash), Some(&is_left));
            if fought? == Ended::MapChanged {
                self.resigned_in = None;
                return Err(Error::NotLoaded);
            }
        }
        self.walk_behind(leader.position, leader.login_number)?;
        Ok(Step::Together)
    }

    fn walk_behind(&self, position: Position, login_number: u32) -> Result<()> {
        let view = View::read(self.session)?;
        let mut others = view.agents.iter();
        // Each client has its own IDs, but the same login numbers
        let seen = others
            .find(|agent| is_other_player(agent, &view.me) && agent.login_number == login_number);
        self.session.send(match seen {
            Some(leader) => Command::FollowPlayer(leader.id),
            None => Command::Move(position),
        })
    }
}

fn find_player(game: &dyn Game) -> Result<Agent> {
    game.agent(game.player_id()?)?.ok_or(Error::NotLoaded)
}
