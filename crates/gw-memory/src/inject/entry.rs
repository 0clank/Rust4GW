//! What goes into a slot of the queue for each command.

use gw_core::{AgentId, Command, Faction, HeroIndex, Member, Position, Result};

use super::code::Handlers;

// GWA2_Headers.au3
const QUEST_ABANDON: u32 = 0x11;
const QUEST_SET_ACTIVE: u32 = 0x14;
const HERO_BEHAVIOR: u32 = 0x15;
const HERO_SKILL_TOGGLE: u32 = 0x19;
const HERO_FLAG_SINGLE: u32 = 0x1A;
const HERO_FLAG_ALL: u32 = 0x1B;
const HERO_ADD: u32 = 0x1E;
const HERO_KICK: u32 = 0x1F;
const CALL_TARGET: u32 = 0x23;
const ACTION_ATTACK: u32 = 0x26;
const ACTION_CANCEL: u32 = 0x28;
const BUFF_DROP: u32 = 0x29;
const DROP_ITEM: u32 = 0x2C;
const ITEM_EQUIP: u32 = 0x30;
const FACTION_DEPOSIT: u32 = 0x35;
const INTERACT_PLAYER: u32 = 0x33;
const INTERACT_NPC: u32 = 0x39;
const DIALOG_SEND: u32 = 0x3B;
const ITEM_INTERACT: u32 = 0x3F;
const PROFESSION_CHANGE: u32 = 0x41;
const SIGNPOST_RUN: u32 = 0x51;
const OPEN_CHEST: u32 = 0x53;
const TITLE_DISPLAY: u32 = 0x58;
const TITLE_HIDE: u32 = 0x59;
const LOAD_SKILLBAR: u32 = 0x5D;
const CINEMATIC_SKIP: u32 = 0x63;
const SEND_CHAT: u32 = 0x64;
const ITEM_MOVE: u32 = 0x72;
const CHANGE_GOLD: u32 = 0x7C;
const ITEM_USE: u32 = 0x7E;
const SET_DIFFICULTY: u32 = 0x9B;
const PARTY_ACCEPT_INVITE: u32 = 0x9C;
const PARTY_INVITE_NPC: u32 = 0x9F;
const PARTY_LEAVE: u32 = 0xA2;
const PARTY_RETURN_TO_OUTPOST: u32 = 0xA7;
const PARTY_KICK_NPC: u32 = 0xA8;
const MAP_TRAVEL: u32 = 0xB1;

/// Coordinate of a flag that calls the hero back: infinity as a float.
// GWA2.au3: CancelHero
const NO_FLAG: u32 = 0x7F80_0000;

/// Stands for all heroes when they are kicked.
// GWA2.au3: KickAllHeroes
const ALL_HEROES: u32 = 0x28;

/// The action of weapon set 1 is one more.
// GWA2.au3: ChangeWeaponSet
const WEAPON_SETS: u32 = 0x80;
// GWA2.au3: DropBundle
const DROP_BUNDLE: u32 = 0xCD;
// GWA2_Assembly.au3: CONTROL_TYPE_ACTIVATE
const ACTIVATE: u32 = 0x20;

// GWA2_Assembly.au3: UIMSG_SHOW_XUNLAI_CHEST
const SHOW_STORAGE: u32 = 0x1000_0040;
/// Two bytes that say that the panes for materials and for the anniversary are unlocked.
// GWA2_Assembly.au3: OPEN_XUNLAI_STRUCT, InitializeCommandStructures
const PANES: u32 = 0x0101;

/// Length of the text in a chat packet, in UTF-16 units.
// GWA2.au3: SendChat
const CHAT_LENGTH: usize = 122;
/// The longest name the game allows for a character is 19.
const NAME_LENGTH: usize = 19;

/// Which code of the hook carries out a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Handler {
    PacketSend,
    SendChat,
    UseSkill,
    UseHeroSkill,
    ChangeTarget,
    MoveTo,
    Action,
    IncreaseAttribute,
    DecreaseAttribute,
    EnterMission,
    PlayerStatus,
    UiMessage,
    Trade(super::trade::Handler),
    /// Code of its own, which ends at [`Handlers::end`].
    Own(u32),
}

impl Handler {
    pub fn address(self, handlers: &Handlers) -> u32 {
        match self {
            Self::PacketSend => handlers.packet_send,
            Self::SendChat => handlers.send_chat,
            Self::UseSkill => handlers.use_skill,
            Self::UseHeroSkill => handlers.use_hero_skill,
            Self::ChangeTarget => handlers.change_target,
            Self::MoveTo => handlers.move_to,
            Self::Action => handlers.action,
            Self::IncreaseAttribute => handlers.increase_attribute,
            Self::DecreaseAttribute => handlers.decrease_attribute,
            Self::EnterMission => handlers.enter_mission,
            Self::PlayerStatus => handlers.player_status,
            Self::UiMessage => handlers.ui_message,
            Self::Trade(handler) => handler.address(&handlers.trade),
            Self::Own(address) => address,
        }
    }
}

/// A command as the game takes it, for [`super::Hook::send`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub(super) handler: Handler,
    /// Offset in the slot and bytes. Never the first 4 bytes: they are for the address of the handler.
    pub(super) values: Vec<(u32, Vec<u8>)>,
}

impl Entry {
    /// Whether it needs [`super::Hook::watch_trader`] before.
    pub fn needs_trader(&self) -> bool {
        matches!(self.handler, Handler::Trade(handler) if handler.needs_trader())
    }

    /// Some commands need more than they say: `player` gives the agent of the player, `hero` that of a hero. They are only
    /// asked if the command needs them, and their errors are passed on. For [`Command::StartSalvage`] there is
    /// [`Entry::start_salvage`].
    ///
    /// `player` has to fail while there is no player, as while a map loads: the original does not move then.
    pub fn new(
        command: &Command,
        player: impl Fn() -> Result<AgentId>,
        hero: impl Fn(HeroIndex) -> Result<AgentId>,
    ) -> Result<Self> {
        // GWA2.au3: GetHeroID, where 0 is the player
        let member = |of| match of {
            Member::Player => player(),
            Member::Hero(index) => hero(index),
        };
        Ok(match *command {
            // GWA2.au3: Move. MOVE_STRUCT has a third number, the plane, that is never set. With one, the server ended the
            // connection
            Command::Move(Position { x, y }) => {
                player()?;
                Self::numbers(Handler::MoveTo, &[x.to_bits(), y.to_bits(), 0])
            }
            // GWA2.au3: CancelAction
            Command::CancelAction => packet(0x4, ACTION_CANCEL, &[]),
            // GWA2.au3: ChangeTarget
            Command::ChangeTarget(target) => Self::numbers(Handler::ChangeTarget, &[target.0]),
            // GWA2.au3: CallTarget
            Command::CallTarget(target) => packet(0xC, CALL_TARGET, &[0xA, target.0]),
            // GWA2.au3: Attack, without calling the target
            Command::Attack(target) => packet(0xC, ACTION_ATTACK, &[target.0, 0]),
            // GWA2.au3: UseSkill, without calling the target
            Command::UseSkill { slot, target } => {
                let player = player()?;
                let target = target.unwrap_or(player);
                Self::numbers(
                    Handler::UseSkill,
                    &[player.0, slot.index() as u32, target.0, 0],
                )
            }
            // GWA2.au3: GoNPC
            Command::TalkTo(npc) => packet(0xC, INTERACT_NPC, &[npc.0]),
            // GWA2.au3: GoPlayer
            Command::FollowPlayer(player) => packet(0x8, INTERACT_PLAYER, &[player.0]),
            // GWA2.au3: Dialog
            Command::Dialog(answer) => packet(0x8, DIALOG_SEND, &[answer.0]),
            // GWA2.au3: AbandonQuest
            Command::AbandonQuest(quest) => packet(0x8, QUEST_ABANDON, &[quest.0]),
            // GWA2_Headers.au3: HEADER_QUEST_SET_ACTIVE
            Command::SetActiveQuest(quest) => packet(0x8, QUEST_SET_ACTIVE, &[quest.0]),
            // GWA2.au3: CommandHero and CancelHero
            Command::FlagHero { hero: index, at } => {
                let agent = hero(index)?;
                let (x, y) = flag(at);
                packet(0x14, HERO_FLAG_SINGLE, &[agent.0, x, y, 0])
            }
            // GWA2.au3: CommandAll and CancelAll
            Command::FlagParty(at) => {
                let (x, y) = flag(at);
                packet(0x10, HERO_FLAG_ALL, &[x, y, 0])
            }
            // GWA2.au3: UseHeroSkill
            Command::UseHeroSkill {
                hero: index,
                slot,
                target,
            } => {
                let hero = hero(index)?;
                let target = target.unwrap_or(hero);
                Self::numbers(
                    Handler::UseHeroSkill,
                    &[hero.0, target.0, slot.index() as u32],
                )
            }
            // GWA2.au3: DropBuff
            Command::DropBuff(buff) => packet(0x8, BUFF_DROP, &[buff.0]),
            // See `DialogHook`, `WhisperHook`, `FightHook` and `Hook::draw`
            Command::WatchDialogs
            | Command::WatchWhispers
            | Command::WatchFights
            | Command::SetRendering(_) => {
                return Err(gw_core::Error::Failed(
                    "the queue has no such command".to_owned(),
                ));
            }
            // GWA2.au3: SkipCinematic
            Command::SkipCinematic => packet(0x4, CINEMATIC_SKIP, &[]),
            // GWA2.au3: SwitchMode
            Command::SetDifficulty(difficulty) => packet(0x8, SET_DIFFICULTY, &[difficulty as u32]),
            // GWA2.au3: MoveMap
            Command::Travel {
                map,
                region,
                number,
                language,
            } => packet(
                0x18,
                MAP_TRAVEL,
                &[map.0, region.0.cast_unsigned(), number, language.0, 0],
            ),
            // GWA2.au3: EnterChallenge. It hands over only the handler, so the game gets whatever a command before has left
            // in the slot. ENTER_MISSION_STRUCT has a number there that is never set, so 0 is what was meant
            Command::EnterChallenge => Self::numbers(Handler::EnterMission, &[0]),
            // GWA2.au3: SetPlayerStatus
            Command::SetStatus(status) => Self::numbers(Handler::PlayerStatus, &[status as u32]),
            // GWA2.au3: OpenXunlaiWindow, which does not look whether there is a character
            Command::OpenStorage => {
                player()?;
                Self::numbers(Handler::UiMessage, &[SHOW_STORAGE, 0, PANES])
            }
            // GWA2.au3: ReturnToOutpost
            Command::ReturnToOutpost => packet(0x4, PARTY_RETURN_TO_OUTPOST, &[]),
            // Utils.au3: Resign
            Command::Resign => chat("/resign"),
            // Utils.au3: CheckAndSendStuckCommand
            Command::Stuck => chat("/stuck"),
            // Utils.au3: EnterFissureOfWoe
            Command::Kneel => chat("/kneel"),
            // LDOA.au3: GetBonusWeapons
            Command::BonusItems => chat("/bonus"),
            // GWA2.au3: AddHero
            Command::AddHero(id) => packet(0x8, HERO_ADD, &[id.0]),
            // GWA2.au3: KickHero
            Command::KickHero(id) => packet(0x8, HERO_KICK, &[id.0]),
            // GWA2.au3: KickAllHeroes
            Command::KickAllHeroes => packet(0x8, HERO_KICK, &[ALL_HEROES]),
            // GWA2.au3: AddNpc
            Command::AddHenchman(id) => packet(0x8, PARTY_INVITE_NPC, &[id.0]),
            // GWA2.au3: KickNpc
            Command::KickHenchman(id) => packet(0x8, PARTY_KICK_NPC, &[id.0]),
            // GWA2.au3: LeaveParty, without kicking the heroes
            Command::LeaveParty => packet(0x4, PARTY_LEAVE, &[]),
            // Utils.au3: InvitePlayer
            Command::Invite(ref name) => {
                if name.is_empty() || name.encode_utf16().count() > NAME_LENGTH {
                    return Err(gw_core::Error::Failed(format!(
                        "\"{name}\" is not the name of a character"
                    )));
                }
                chat(&format!("/invite {name}"))
            }
            // GWA2_Headers.au3: HEADER_PARTY_ACCEPT_INVITE. The original has no function that sends it, and does not say what
            // comes with it. That it is the ID of the party that invited comes from the public headers of GWToolbox
            Command::AcceptInvite(party) => packet(0x8, PARTY_ACCEPT_INVITE, &[party]),
            // GWA2.au3: SetHeroBehaviour
            Command::SetHeroBehaviour {
                hero: index,
                behaviour,
            } => packet(0xC, HERO_BEHAVIOR, &[hero(index)?.0, behaviour as u32]),
            // GWA2.au3: ToggleHeroSkillSlot
            Command::ToggleHeroSkill { hero: index, slot } => packet(
                0xC,
                HERO_SKILL_TOGGLE,
                &[hero(index)?.0, slot.index() as u32],
            ),
            // GWA2.au3: LoadSkillBar
            Command::LoadSkillbar { of, skills } => {
                let mut values = vec![member(of)?.0, 8];
                values.extend(skills.map(|skill| skill.map_or(0, |id| id.0)));
                packet(0x2C, LOAD_SKILLBAR, &values)
            }
            // GWA2.au3: ChangeSecondProfession
            Command::ChangeSecondProfession { of, to } => {
                packet(0xC, PROFESSION_CHANGE, &[member(of)?.0, to as u32])
            }
            // GWA2.au3: IncreaseAttribute
            Command::IncreaseAttribute { of, attribute } => {
                Self::numbers(Handler::IncreaseAttribute, &[attribute.0, member(of)?.0])
            }
            // GWA2.au3: DecreaseAttribute
            Command::DecreaseAttribute { of, attribute } => {
                Self::numbers(Handler::DecreaseAttribute, &[attribute.0, member(of)?.0])
            }
            // GWA2.au3: SetDisplayedTitle
            Command::ShowTitle(Some(title)) => packet(0x8, TITLE_DISPLAY, &[title.0]),
            Command::ShowTitle(None) => packet(0x4, TITLE_HIDE, &[]),
            // GWA2.au3: ChangeWeaponSet with GWA2_Assembly.au3: PerformAction
            Command::ChangeWeaponSet(set) => {
                player()?;
                let action = WEAPON_SETS + u32::from(set.number());
                Self::numbers(Handler::Action, &[action, ACTIVATE, 0])
            }
            // GWA2.au3: UseItem
            Command::UseItem(item) => packet(0x8, ITEM_USE, &[item.0]),
            // GWA2.au3: PickUpItem
            Command::PickUp(agent) => packet(0xC, ITEM_INTERACT, &[agent.0, 0]),
            // GWA2.au3: DropItem
            Command::DropItem { item, count } => packet(0xC, DROP_ITEM, &[item.0, count]),
            // GWA2.au3: MoveItem
            Command::MoveItem { item, bag, slot } => {
                let slot = u32::from(slot).saturating_sub(1);
                packet(0x10, ITEM_MOVE, &[item.0, bag, slot])
            }
            // GWA2.au3: EquipItem
            Command::EquipItem(item) => packet(0x8, ITEM_EQUIP, &[item.0]),
            // GWA2.au3: ChangeGold
            Command::ChangeGold(gold) => packet(0xC, CHANGE_GOLD, &[gold.carried, gold.stored]),
            // GWA2.au3: GoSignpost
            Command::GoToObject(object) => packet(0xC, SIGNPOST_RUN, &[object.0, 0]),
            // GWA2.au3: OpenChest
            Command::OpenChest => packet(0x8, OPEN_CHEST, &[2]),
            // GWA2.au3: DonateFaction
            Command::DonateFaction(faction) => {
                let side = match faction {
                    Faction::Kurzick => 0,
                    Faction::Luxon => 1,
                };
                packet(0x10, FACTION_DEPOSIT, &[0, side, Command::DONATION])
            }
            // GWA2.au3: DropBundle with GWA2_Assembly.au3: PerformAction
            Command::DropBundle => {
                player()?;
                Self::numbers(Handler::Action, &[DROP_BUNDLE, ACTIVATE, 0])
            }
            Command::IdentifyItem { .. }
            | Command::StartSalvage { .. }
            | Command::SalvageMaterials
            | Command::SellItem { .. }
            | Command::BuyItem { .. }
            | Command::CraftItem { .. }
            | Command::AskPrice { .. }
            | Command::AcceptPrice(_) => super::trade::entry(command)?,
        })
    }

    /// Numbers of 4 bytes, one after the other.
    pub(super) fn numbers(handler: Handler, numbers: &[u32]) -> Self {
        let bytes = numbers.iter().flat_map(|number| number.to_le_bytes());
        Self {
            handler,
            values: vec![(4, bytes.collect())],
        }
    }
}

fn flag(at: Option<Position>) -> (u32, u32) {
    at.map_or((NO_FLAG, NO_FLAG), |at| (at.x.to_bits(), at.y.to_bits()))
}

/// Like the original, always writes places for ten values. `size` says how much of it is sent: the header and the values.
// GWA2_Assembly.au3: SendPacket
pub(super) fn packet(size: u32, header: u32, values: &[u32]) -> Entry {
    let mut numbers = vec![size, header];
    numbers.extend(values);
    numbers.resize(12, 0);
    Entry::numbers(Handler::PacketSend, &numbers)
}

/// `text` begins with the sign of the channel, and must not be longer than the packet.
///
/// Like the original, leaves the 4 bytes at `+8` as they are, although they are sent.
// GWA2.au3: SendChat
fn chat(text: &str) -> Entry {
    let mut units: Vec<u16> = text.encode_utf16().collect();
    units.resize(CHAT_LENGTH, 0);
    let text = units.into_iter().flat_map(u16::to_le_bytes).collect();
    Entry {
        handler: Handler::SendChat,
        values: vec![(12, text), (4, SEND_CHAT.to_le_bytes().to_vec())],
    }
}
