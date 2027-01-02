//! What commands do.

use std::result::Result;

use gw_core::{AgentId, Command, Difficulty, ExactDistrict, Instance};

use super::act::works_on;
use super::{CINEMATIC_START, DEFEAT_TIME, Happened, PARTY_RESTS, TALK_RANGE, World};
use crate::fight::{Aim, SkillKind};
use crate::scenario::Map;
use crate::unit::{Doing, Role, Unit};

impl World {
    /// The player is told to do something else in the middle of a skill.
    fn gives_up_skill(&mut self) {
        let Some(player) = self.units.first().filter(|it| it.is_up()) else {
            return;
        };
        let used = player.cast.and_then(|cast| player.skills.get(cast.slot));
        if let Some(skill) = used.map(|slot| slot.skill.data.id) {
            let by = player.id();
            self.happened(Happened::SkillGivenUp { by, skill });
        }
    }

    /// Fails with the reason if it is not possible.
    pub(super) fn carry_out(&mut self, command: &Command) -> Result<(), &'static str> {
        if !self.map.loaded {
            return Err("no map is loaded");
        }
        let explorable = self.map.instance == Instance::Explorable;
        if let Command::Move(_) | Command::Attack(_) | Command::UseSkill { .. } = command {
            // The game looks at once whether the target is in range
            self.units.quietly(0).leg = None;
        }
        match *command {
            Command::Move(to) => {
                self.gives_up_skill();
                let player = self.living_player()?;
                // Walking ends a skill, but not its aftercast
                player.stop_cast();
                // "Auto attacking can be cancelled by moving": https://wiki.guildwars.com/wiki/Auto_attack. In six recordings the player
                // walked on right after Death's Charge, and "Make Haste!", which ends with an attack, stayed on it
                player.breaks_off_attack();
                player.doing = Doing::Walk(to);
                self.is_blocked = false;
                self.past = None;
                self.attacked = None;
                self.player_goes_to_the_lowest_ground(to);
            }
            Command::CancelAction => {
                self.gives_up_skill();
                self.living_player()?.stop();
                self.attacked = None;
            }
            Command::ChangeTarget(id) => {
                self.find(id).ok_or("there is no such agent")?;
                self.target = Some(id);
            }
            Command::CallTarget(id) => {
                self.living_player()?;
                self.living_foe(id)?;
                self.called = Some(id);
            }
            Command::Attack(id) => {
                self.living_foe(id)?;
                self.living_player()?.doing = Doing::Attack(id);
            }
            Command::UseSkill { slot, target } => {
                let now = self.now;
                let player = self.living_player()?;
                let used = player
                    .skills
                    .get(slot.index())
                    .filter(|used| used.skill.data.id.0 != 0)
                    .ok_or("the place is empty")?;
                let skill = used.skill.clone();
                if used.ready_at > now {
                    return Err("the skill is not recharged");
                }
                if used.adrenaline < skill.data.adrenaline {
                    return Err("there is not enough adrenaline");
                }
                if player.holds_another(&skill) {
                    return Err("the skill is for another kind of weapon");
                }
                if !player.is_ready(slot.index(), now) {
                    return Err("there is not enough energy");
                }
                let target = target.unwrap_or(player.id());
                let index = self.find(target).ok_or("there is no such agent")?;
                if !self.works(0, &skill, index) {
                    return Err("the skill does not work on this target");
                }
                let is_own = index == 0 || skill.aim == Aim::Own && !skill.deeds.is_empty();
                let is_near = || self.units[0].distance_to(&self.units[index]) <= skill.range;
                // https://wiki.guildwars.com/wiki/Activation_time: shouts, stances and attacks of pets "can be activated in the middle
                // of other actions". Flash enchantments "cannot be activated while activating other skills", as signets and hexes that
                // take no time. It says nothing about skills without a type.
                let is_for_casts = matches!(
                    skill.kind,
                    SkillKind::Stance | SkillKind::Shout | SkillKind::PetAttack
                );
                let waits =
                    self.units[0].cast.is_some() && !is_for_casts && skill.kind != SkillKind::Other;
                // Nobody walks to the target for a skill that is not for it
                let on = if is_own { self.units[0].id() } else { target };
                if skill.is_instant() && !waits && (is_own || is_for_casts && is_near()) {
                    self.use_at_once(0, slot.index(), on);
                } else {
                    self.units[0].doing = Doing::Use(slot.index(), on);
                }
            }
            Command::TalkTo(id) => {
                let npc = self.find(id).ok_or("there is no such agent")?;
                let is_npc = matches!(self.units[npc].role, Role::Npc { .. });
                let listens = self.units[npc].is_up() && self.units[npc].minds_player;
                let has_something = self.asks_to_join(npc).is_some() || self.gift_of(npc).is_some();
                if !is_npc && !listens && !has_something {
                    return Err("it is not an NPC");
                }
                self.living_player()?.doing = Doing::TalkTo(id);
                self.attacked = None;
            }
            Command::FollowPlayer(id) => {
                let other = self.find(id).ok_or("there is no such agent")?;
                if !self.units[other].is_companion() {
                    return Err("it is not another player");
                }
                self.living_player()?.doing = Doing::Follow(id);
                self.attacked = None;
            }
            Command::Dialog(dialog) => {
                let index = self
                    .talking_to
                    .and_then(|npc| self.find(npc))
                    .filter(|&npc| self.units[0].distance_to(&self.units[npc]) <= TALK_RANGE)
                    .ok_or("no dialog is open")?;
                let npc = self.units[index].id();
                let is_offered = self.is_offered(dialog);
                self.note_answer(dialog);
                self.happened(Happened::Answered { npc, dialog });
                if self.is_lesson(dialog) || self.answers_quest(npc, dialog) {
                    return Ok(());
                }
                if let Role::Npc { answers, .. } = &self.units[index].role {
                    let answers = answers.iter().filter(|(id, _)| *id == dialog);
                    let changes: Vec<_> = answers.map(|(_, change)| change.clone()).collect();
                    if !changes.is_empty() {
                        self.close_dialog();
                    }
                    for change in changes {
                        change(self);
                    }
                } else if is_offered {
                    self.answers_ally(index, dialog);
                }
            }
            Command::AbandonQuest(quest) => {
                if !self.quests().contains(&quest) {
                    return Err("the quest is not in the log");
                }
                self.end_quest(quest);
                self.forget_task(quest);
            }
            Command::SetActiveQuest(quest) => {
                if !self.quests().contains(&quest) {
                    return Err("the quest is not in the log");
                }
                self.make_active(quest);
            }
            Command::FlagHero { hero, at } => {
                if !explorable {
                    return Err("only possible in explorable areas");
                }
                let index = usize::from(hero.number());
                let is_hero = index < self.commanded();
                let unit = self.units.get_mut(index).filter(|_| is_hero);
                match unit.map(|unit| &mut unit.role) {
                    Some(Role::Hero { flag }) => *flag = at,
                    _ => return Err("there is no such hero"),
                }
            }
            Command::FlagParty(at) => {
                if !explorable {
                    return Err("only possible in explorable areas");
                }
                self.party_flag = at;
            }
            Command::UseHeroSkill { hero, slot, target } => {
                let index = usize::from(hero.number());
                if index >= self.commanded() {
                    return Err("there is no such hero");
                }
                self.use_hero_skill(index, slot.index(), target)?;
            }
            Command::Invite(ref name) => {
                if explorable {
                    return Err("only possible in outposts");
                }
                let friend = self.friends.iter().position(|friend| friend == name);
                self.friends
                    .remove(friend.ok_or("nobody with this name accepts")?);
                let at = self.living_player()?.agent.position;
                let id = self.new_id();
                let number = 100 + id.0;
                self.units.push(Unit::companion(id, number, &[at]));
            }
            Command::AcceptInvite(party) => {
                if self.invited_by != Some(party) {
                    return Err("this party has not invited the player");
                }
                self.party_id = party;
            }
            Command::SetRendering(draws) => self.is_drawn = draws,
            Command::SetStatus(status) => self.status = Some(status),
            Command::OpenStorage => {
                self.living_player()?;
                self.shows_storage = true;
            }
            Command::WatchWhispers => {
                self.whispers.get_or_insert(0);
            }
            Command::WatchFights => {
                self.fights.get_or_insert_default();
            }
            Command::DropBuff(id) => {
                if !self.end_maintained(|_, buff| buff.id == id) {
                    return Err("nobody maintains this enchantment");
                }
            }
            Command::WatchDialogs => self.watch_dialogs(),
            Command::SkipCinematic => {
                let (began, _) = self.cinematic.ok_or("no cinematic plays")?;
                if self.now - began < CINEMATIC_START {
                    return Err("the cinematic has only begun");
                }
                self.cinematic = None;
            }
            Command::SetDifficulty(difficulty) => {
                if explorable {
                    return Err("only possible in outposts");
                }
                self.hard_mode = difficulty == Difficulty::Hard;
            }
            Command::Travel {
                map,
                region,
                number,
                language,
            } => {
                let is_it = |to: &Map| to.id == map && to.instance == Instance::Outpost;
                let to = self.maps.iter().position(is_it);
                let to = to.ok_or("there is no such outpost to travel to")?;
                if self.is_locked(map) {
                    return Err("the outpost is not unlocked");
                }
                self.district = ExactDistrict {
                    region,
                    number: number.max(1),
                    language,
                };
                self.leave(to, self.maps[to].entry);
            }
            Command::EnterChallenge => {
                if explorable {
                    return Err("only possible in outposts");
                }
                let to = self.here().and_then(|map| map.challenge);
                let to = to.and_then(|id| self.next_map(id));
                let to = to.ok_or("this outpost has no challenge")?;
                let rests = |changed| self.now - changed >= PARTY_RESTS;
                if self.unsettled.is_none_or(rests) {
                    self.leave(to, self.maps[to].entry);
                } else {
                    self.send_back();
                }
            }
            Command::ReturnToOutpost => {
                if !self.defeated {
                    return Err("the party is not defeated");
                }
                let outpost = self.outpost.ok_or("the party came from no outpost")?;
                self.leave(outpost, self.maps[outpost].entry);
            }
            Command::Resign => {
                if !explorable {
                    return Err("only possible in explorable areas");
                }
                // Everyone has to do it
                if !self.units.iter().any(Unit::is_companion) {
                    self.defeat_at.get_or_insert(self.now + DEFEAT_TIME);
                }
            }
            // Takes away what holds only this player, not a real obstacle
            Command::Stuck => {
                self.living_player()?;
                self.block = None;
            }
            Command::Kneel => {
                self.living_player()?;
            }
            Command::BonusItems => {
                if self.bonus.is_empty() {
                    return Err("the account has no bonus items");
                }
                for stuff in self.bonus.clone() {
                    self.put_away(stuff, false);
                }
            }
            Command::AddHero(_)
            | Command::KickHero(_)
            | Command::KickAllHeroes
            | Command::AddHenchman(_)
            | Command::KickHenchman(_)
            | Command::LeaveParty
            | Command::SetHeroBehaviour { .. }
            | Command::ToggleHeroSkill { .. }
            | Command::LoadSkillbar { .. }
            | Command::ChangeSecondProfession { .. }
            | Command::IncreaseAttribute { .. }
            | Command::DecreaseAttribute { .. }
            | Command::ShowTitle(_)
            | Command::ChangeWeaponSet(_) => self.change_team(command)?,
            Command::UseItem(_)
            | Command::PickUp(_)
            | Command::DropItem { .. }
            | Command::MoveItem { .. }
            | Command::EquipItem(_)
            | Command::ChangeGold(_)
            | Command::GoToObject(_)
            | Command::OpenChest
            | Command::DonateFaction(_)
            | Command::DropBundle => self.change_items(command)?,
            Command::IdentifyItem { .. }
            | Command::StartSalvage { .. }
            | Command::SalvageMaterials
            | Command::SellItem { .. }
            | Command::BuyItem { .. }
            | Command::CraftItem { .. }
            | Command::AskPrice { .. }
            | Command::AcceptPrice(_) => self.trade(command)?,
        }
        if command.unsettles_party() {
            self.unsettled = Some(self.now);
        }
        Ok(())
    }

    /// Like the player, a hero only uses a skill that is ready, but it does not walk to the target.
    fn use_hero_skill(
        &mut self,
        index: usize,
        slot: usize,
        target: Option<AgentId>,
    ) -> Result<(), &'static str> {
        let hero = &self.units[index];
        if !hero.is_up() {
            return Err("the hero is dead");
        }
        if hero.cast.is_some() || !hero.is_ready(slot, self.now) {
            return Err("the skill is not ready");
        }
        let id = target.unwrap_or(hero.id());
        let target = &self.units[self.find(id).ok_or("there is no such agent")?];
        let skill = &hero.skills[slot].skill;
        if !works_on(skill, target) || hero.distance_to(target) > skill.range {
            return Err("the skill does not work on this target");
        }
        self.begin_cast(index, slot, id);
        Ok(())
    }

    pub(super) fn living_player(&mut self) -> Result<&mut Unit, &'static str> {
        self.units
            .first_mut()
            .filter(|player| player.is_up())
            .ok_or("the player is dead")
    }

    fn living_foe(&self, id: AgentId) -> Result<(), &'static str> {
        let index = self.find(id).ok_or("there is no such agent")?;
        if self.units[index].is_hostile() && self.units[index].is_up() {
            Ok(())
        } else {
            Err("it is not a living foe")
        }
    }
}
