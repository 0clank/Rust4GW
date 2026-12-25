//! Going to NPCs, dialogs and blessings.

use std::time::Duration;

use gw_core::{
    Agent, AgentId, AgentKind, Allegiance, Answer, Command, DialogId, DialogWindow, Error, ModelId,
    Position, Result, Session, TitleId, range,
};

pub use gw_core::Faction;

use crate::wait::{has_left, read_patiently, try_send};

/// Which NPC to talk to: the nearest one that fits.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NpcFilter {
    /// Near this point. `None`: near the player.
    pub at: Option<Position>,
    /// Only this kind. Also finds animals then.
    pub model: Option<ModelId>,
}

/// An NPC further away from the given point is another one.
// CampaignStory.au3: CAMPAIGN_STORY_FIND_RANGE
const FIND_RANGE: f32 = 1_200.0;
/// The same for shrines.
// SoO.au3: SoOTakeBlessingAt
const SHRINE_RANGE: f32 = 2_000.0;
// CampaignStory.au3: CAMPAIGN_STORY_FIND_MS
const FIND_LIMIT: Duration = Duration::from_secs(20);

/// The NPC as it is now, or `None` if none that fits is in sight. The game shows only NPCs within the compass range of the
/// player.
// Utils-Agents.au3: GetNearestNPCToCoords, CampaignStory.au3: CampaignStoryFindNPC
pub fn find_npc(session: &Session, filter: &NpcFilter) -> Result<Option<Agent>> {
    find_within(session, filter, find_range(filter))
}

/// All NPCs that fit, the nearest first.
pub fn find_npcs(session: &Session, filter: &NpcFilter) -> Result<Vec<Agent>> {
    all_within(session, filter, find_range(filter))
}

/// How far from its point an NPC may be.
fn find_range(filter: &NpcFilter) -> f32 {
    match filter.model {
        Some(_) => range::exact::PARTY,
        None => FIND_RANGE,
    }
}

fn find_within(session: &Session, filter: &NpcFilter, within: f32) -> Result<Option<Agent>> {
    Ok(all_within(session, filter, within)?.into_iter().next())
}

fn all_within(session: &Session, filter: &NpcFilter, within: f32) -> Result<Vec<Agent>> {
    let at = match filter.at {
        Some(at) => at,
        None => session.player()?.position,
    };
    let fits = |agent: &Agent| {
        let is_right = match filter.model {
            Some(model) => {
                agent.model == model
                    && !agent.is_dead()
                    && matches!(agent.allegiance, Allegiance::Npc | Allegiance::Animal)
            }
            None => agent.is_npc(),
        };
        is_right && agent.kind == AgentKind::Living
    };
    let agents = session.agents()?.into_iter().filter(fits);
    let mut found: Vec<_> = agents
        .map(|agent| (agent.position.distance_to(at), agent))
        .filter(|(distance, _)| *distance < within)
        .collect();
    found.sort_by(|(a, _), (b, _)| a.total_cmp(b));
    Ok(found.into_iter().map(|(_, agent)| agent).collect())
}

/// Waits for the NPC to come into sight.
// Utils.au3: GoNearestNPCToCoords, which waits without end and then takes any NPC
fn wait_for_npc(session: &Session, filter: &NpcFilter, within: f32) -> Result<Agent> {
    let mut found = None;
    let look = || {
        found = find_within(session, filter, within)?;
        Ok(found.is_some())
    };
    match session.wait_until("finding the NPC", FIND_LIMIT, PAUSE, look) {
        Ok(()) | Err(Error::Timeout { .. }) => {}
        Err(error) => return Err(error),
    }
    if let Some(npc) = found {
        return Ok(npc);
    }
    let me = read_patiently(session, || session.player())?;
    let mut problem = "there is no such NPC".to_owned();
    if let Some(at) = filter.at {
        let away = me.position.distance_to(at);
        problem = format!(
            "there is no such NPC near {}, {}, and the player is {away:.0} away from there",
            at.x, at.y
        );
    }
    Err(Error::Failed(problem))
}

const PAUSE: Duration = Duration::from_millis(250);
/// Close enough to talk.
// Utils.au3: GoNearestNPCToCoords, GoToAgent
const TALK_RANGE: f32 = 250.0;
/// Times the player stood still before it gives up.
// Utils.au3: GoToAgent
const BLOCKED_END: u32 = 14;
/// More than enough for all the way across the compass.
const WALK_LIMIT: Duration = Duration::from_secs(60);

/// Goes to an NPC in sight, in a straight line, and talks to it. Its dialog is then open if the game did what it was told:
/// that cannot be read.
// Utils.au3: GoNearestNPCToCoords and GoToNPC, which go on as if they had arrived when something is in the way
pub fn go_to_npc(session: &Session, npc: AgentId) -> Result<()> {
    let map = read_patiently(session, || session.map())?;
    let start = session.now();
    let mut blocked = 0;

    // The original does not look, and the game closes itself if somebody is chosen who is not there
    if read_patiently(session, || session.agent(npc))?.is_none() {
        return failed("the NPC is gone");
    }
    try_send(session, Command::ChangeTarget(npc))?;
    session.sleep_about(PAUSE)?;
    let mut is_asked = try_send(session, Command::TalkTo(npc))?;
    session.sleep_about(PAUSE)?;
    loop {
        let read = || Ok((session.player()?, session.agent(npc)?));
        let (me, npc_now) = match read_patiently(session, read) {
            // Nobody can be read while the next map loads
            Err(error) if !error.is_passing() => return Err(error),
            _ if has_left(session, &map)? => {
                return failed("the map changed on the way to the NPC");
            }
            result => result?,
        };
        let Some(npc_now) = npc_now else {
            return failed("the NPC is gone");
        };
        if me.has_no_health() || me.is_dead() {
            return failed("the player died on the way to the NPC");
        }
        if is_asked && me.distance_to(&npc_now) <= TALK_RANGE {
            // GoToAgent waits this long for the dialog to open
            return session.sleep_about(Duration::from_secs(1));
        }
        if !me.is_moving() {
            blocked += 1;
        }
        if blocked >= BLOCKED_END || session.now().saturating_sub(start) > WALK_LIMIT {
            return failed("the player does not get to the NPC");
        }
        session.sleep_about(PAUSE)?;
        try_send(session, Command::Move(npc_now.position))?;
        session.sleep_about(PAUSE)?;
        is_asked = try_send(session, Command::TalkTo(npc))?;
        session.sleep_about(PAUSE)?;
    }
}

fn failed<T>(why: &str) -> Result<T> {
    Err(Error::Failed(why.into()))
}

/// The open dialog window once it stays as it is and all its texts are there, or as it is after the time limit. `None` if none is
/// open. Needs [`Command::WatchDialogs`].
pub fn wait_for_dialog(session: &Session, limit: Duration) -> Result<Option<DialogWindow>> {
    const QUIET: Duration = Duration::from_millis(500);
    let mut window = DialogWindow::default();
    let mut since = session.now();
    let look = || {
        let now = read_patiently(session, || session.dialog())?;
        let now = now.ok_or_else(|| {
            let why = "what NPCs say is only known after somebody asked to watch the dialogs";
            Error::Failed(why.into())
        })?;
        if now.messages != window.messages {
            since = session.now();
        }
        window = now;
        let is_quiet = session.now() >= since + QUIET;
        Ok(is_quiet && window.complete && window.npc.is_some())
    };
    match session.wait_until("the dialog", limit, Duration::from_millis(100), look) {
        Ok(()) | Err(Error::Timeout { .. }) => {}
        Err(error) => return Err(error),
    }
    Ok(Some(window).filter(|window| window.npc.is_some()))
}

/// Whether one of these has to be looked up in the dialog window.
pub fn has_text(answers: &[Answer]) -> bool {
    answers
        .iter()
        .any(|answer| matches!(answer, Answer::Text(_)))
}

/// Number of messages of the dialog window. `None` if nobody watches it.
fn messages(session: &Session) -> Result<Option<u32>> {
    let window = read_patiently(session, || session.dialog())?;
    Ok(window.map(|window| window.messages))
}

/// Waits until the open dialog offers an answer with this text, and gives its number. `None`, with a warning that names what is
/// offered instead, if it does not come. [`Error::Failed`] if nobody watches the dialogs.
///
/// `after` is the number of messages before the page was asked for: the window can still show the one before it.
pub fn find_offer(session: &Session, text: &str, after: Option<u32>) -> Result<Option<DialogId>> {
    const LIMIT: Duration = Duration::from_secs(4);
    const QUIET: Duration = Duration::from_millis(300);
    // Some texts never come
    const QUIET_WITHOUT_TEXTS: Duration = Duration::from_secs(1);
    let mut window = DialogWindow::default();
    let mut since = session.now();
    let mut found = Vec::new();
    let look = || {
        let now = read_patiently(session, || session.dialog())?;
        let now = now.ok_or_else(|| {
            let why = "the texts of answers are only known if the dialogs were watched before talking to the NPC";
            Error::Failed(why.into())
        })?;
        if now.messages != window.messages {
            since = session.now();
        }
        window = now;
        if after == Some(window.messages) {
            return Ok(false);
        }
        let quiet = if window.complete {
            QUIET
        } else {
            QUIET_WITHOUT_TEXTS
        };
        if session.now() < since + quiet {
            return Ok(false);
        }
        let offers = window.offers_with(text).into_iter();
        found = offers.map(|offer| offer.id).collect();
        found.dedup();
        Ok(!found.is_empty())
    };
    match session.wait_until("the answer", LIMIT, Duration::from_millis(100), look) {
        Ok(()) | Err(Error::Timeout { .. }) => {}
        Err(error) => return Err(error),
    }
    if let [id] = found[..] {
        return Ok(Some(id));
    }
    let texts = window.offers.iter().map(|offer| match &offer.text {
        Some(text) => format!("{text:?}"),
        None => format!("0x{:X}", offer.id.0),
    });
    let texts: Vec<_> = texts.collect();
    let problem = match found.is_empty() {
        true => "The NPC does not offer",
        false => "The NPC offers more than one answer with",
    };
    let offered = match texts.is_empty() {
        true => "nothing".into(),
        false => texts.join(", "),
    };
    session.warn(format!("{problem} {text:?}. Offered: {offered}"));
    Ok(None)
}

/// Gives these answers in the open dialog, one after the other. Whether they had an effect cannot be read. If one leads to
/// another map, the rest is left out. Fails if one is given by its text and the NPC does not offer it.
// GWA2.au3: Dialog, CampaignStory.au3: CampaignStorySendDialog
pub fn answer(session: &Session, answers: &[Answer]) -> Result<()> {
    answer_after(session, answers, None)
}

/// `opened` is the number of messages before the dialog was opened.
fn answer_after(session: &Session, answers: &[Answer], opened: Option<u32>) -> Result<()> {
    let map = read_patiently(session, || session.map())?;
    let reads_window = has_text(answers);
    let mut before = opened;
    for answer in answers {
        if has_left(session, &map)? {
            break;
        }
        let dialog = match answer {
            Answer::Id(id) => *id,
            Answer::Text(text) => match find_offer(session, text, before) {
                Ok(Some(id)) => id,
                // The answer before it led away, a moment later
                _ if has_left(session, &map)? => break,
                Ok(None) => return Err(Error::Failed(format!("the NPC does not offer {text:?}"))),
                Err(error) => return Err(error),
            },
        };
        if reads_window {
            before = messages(session)?;
        }
        session.send(Command::Dialog(dialog))?;
        session.sleep_about(Duration::from_secs(1))?;
    }
    Ok(())
}

/// Finds an NPC, goes to it and gives these answers. It has to be in sight, or come into sight soon.
// CampaignStory.au3: CampaignStoryTalk, without what depends on quests
pub fn talk(session: &Session, filter: &NpcFilter, answers: &[Answer]) -> Result<()> {
    let npc = wait_for_npc(session, filter, find_range(filter))?;
    let mut before = None;
    if has_text(answers) {
        session.send(Command::WatchDialogs)?;
        before = messages(session)?;
    }
    go_to_npc(session, npc.id)?;
    answer_after(session, answers, before)
}

/// Takes the blessing of the shrine near this point, which has to be in sight or come into sight soon.
///
/// A priest of the other side wants a bribe: see [`get_gold_for_blessing`](crate::gold::get_gold_for_blessing). Nothing here
/// checks whether the priest gave the blessing.
// Utils.au3: TakeFactionBlessing
pub fn take_blessing(session: &Session, at: Position, faction: Faction) -> Result<()> {
    let shrine = NpcFilter {
        at: Some(at),
        model: None,
    };
    let priest = wait_for_npc(session, &shrine, SHRINE_RANGE)?;
    // Read first: without it, the answers are not known
    let points = read_patiently(session, || session.factions())?;
    let needs_bribe = match faction {
        Faction::Luxon => points.kurzick > points.luxon,
        Faction::Kurzick => points.luxon > points.kurzick,
    };
    go_to_npc(session, priest.id)?;
    let dialogs: &[u32] = if needs_bribe {
        &[0x81, 0x2, 0x84, 0x86]
    } else {
        &[0x85, 0x86]
    };
    let dialogs: Vec<_> = dialogs
        .iter()
        .copied()
        .map(|id| DialogId(id).into())
        .collect();
    answer(session, &dialogs)
}

/// Points with which a title is complete.
// Vaettirs.au3: GetVaettirsNornBlessing, Raptors.au3: GetRaptorsAsuraBlessing
const FULL_TITLE: u32 = 160_000;

/// Takes the blessing with which foes bring points for a title such as that of the Norn, from the NPC near this point. False
/// if the title is complete: then nothing happens. If its points cannot be read, the blessing is taken.
// The same two functions. Nothing there checks whether the blessing was given
pub fn take_title_blessing(session: &Session, at: Position, title: TitleId) -> Result<bool> {
    match read_patiently(session, || session.title_points(title)) {
        Ok(points) if points >= FULL_TITLE => return Ok(false),
        Err(error) if !error.is_passing() => return Err(error),
        _ => {}
    }
    session.info("Taking the blessing for the title");
    let npc = NpcFilter {
        at: Some(at),
        model: None,
    };
    talk(session, &npc, &[DialogId(0x84).into()])?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wait::tests::{count, play};
    use gw_core::{Control, Factions, MapId};
    use gw_sim::{Happened, Map, Npc, Scenario, Sim, Value, ms};

    const FIELD: MapId = MapId(200);

    fn field() -> Map {
        Map::explorable(FIELD, Position::new(0.0, 0.0))
    }

    fn near(x: f32) -> NpcFilter {
        NpcFilter {
            at: Some(Position::new(x, 0.0)),
            model: None,
        }
    }

    /// What NPCs were told, in order.
    fn answers(sim: &Sim) -> Vec<u32> {
        let log = sim.log().into_iter();
        log.filter_map(|entry| match entry.what {
            Happened::Answered { dialog, .. } => Some(dialog.0),
            _ => None,
        })
        .collect()
    }

    fn is_talk(command: &Command) -> bool {
        matches!(command, Command::TalkTo(_))
    }

    fn why(error: Error) -> String {
        match error {
            Error::Failed(why) => why,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn nobody_is_chosen_who_is_gone() {
        let sim = Scenario::new(field()).start();
        let gone = go_to_npc(&play(&sim), AgentId(185)).unwrap_err();
        assert_eq!(why(gone), "the NPC is gone");
        assert_eq!(count(&sim, |c| matches!(c, Command::ChangeTarget(_))), 0);
    }

    #[test]
    fn walks_to_the_npc_and_answers_in_order() {
        let sim = Scenario::new(field().npc(Npc::at(4_000.0, 0.0))).start();
        let dialogs = [DialogId(0x85), DialogId(0x86)].map(Answer::from);
        talk(&play(&sim), &near(3_900.0), &dialogs).unwrap();
        assert_eq!(answers(&sim), [0x85, 0x86]);
    }

    fn text(text: &str) -> Answer {
        Answer::Text(text.into())
    }

    /// Asks a question first. Both pages have an answer with the same text.
    fn guild_registrar() -> Npc {
        Npc::at(300.0, 0.0)
            .answer(DialogId(0x81), |world| {
                let offers = [(DialogId(0x2), "Go on"), (DialogId(0x3), "Stop")];
                world.after(ms(1_500), move |world| world.say("Well?", &offers));
            })
            .text(DialogId(0x81), "Go on")
    }

    #[test]
    fn answers_are_found_by_their_text_on_the_page_that_comes_next() {
        let sim = Scenario::new(field().npc(guild_registrar())).start();
        let session = play(&sim);
        talk(&session, &near(300.0), &[text("go on"), text("Go on")]).unwrap();
        assert_eq!(answers(&sim), [0x81, 0x2]);
    }

    #[test]
    fn an_answer_that_is_not_offered_is_not_replaced_by_another() {
        for (wanted, given) in [
            (vec![text("Stop")], vec![]),
            (vec![text("Go on"), text("o")], vec![0x81]),
        ] {
            let sim = Scenario::new(field().npc(guild_registrar())).start();
            let error = talk(&play(&sim), &near(300.0), &wanted).unwrap_err();
            assert!(why(error).contains("does not offer"));
            assert_eq!(answers(&sim), given);
        }
    }

    #[test]
    fn the_text_of_an_answer_needs_somebody_who_watched_the_dialog() {
        let sim = Scenario::new(field().npc(guild_registrar())).start();
        let session = play(&sim);
        talk(&session, &near(300.0), &[]).unwrap();
        let error = answer(&session, &[text("Go on")]).unwrap_err();
        assert!(why(error).contains("watched"));
    }

    #[test]
    fn the_blessing_for_a_title_is_left_out_once_it_is_complete() {
        // GWA2_ID.au3: ID_NORN_TITLE, ID_ASURA_TITLE
        let (norn, asura) = (TitleId(41), TitleId(38));
        let take = |points, is_unreadable: bool| {
            let map = field().npc(Npc::at(1_000.0, 0.0));
            let sim = Scenario::new(map)
                .title(norn, points)
                .title(asura, 160_000)
                .start();
            if is_unreadable {
                sim.world(|world| world.unreadable(Value::Titles, ms(60_000)));
            }
            let taken = take_title_blessing(&play(&sim), Position::new(1_000.0, 0.0), norn);
            (taken, answers(&sim))
        };
        assert_eq!(take(159_999, false), (Ok(true), vec![0x84]));
        assert_eq!(take(160_000, false), (Ok(false), vec![]));
        assert_eq!(take(160_000, true), (Ok(true), vec![0x84]));
    }

    #[test]
    fn a_lost_talk_is_sent_again_on_the_way() {
        let sim = Scenario::new(field().npc(Npc::at(1_000.0, 0.0))).start();
        sim.world(|world| world.lose_next_of(1, is_talk));
        talk(&play(&sim), &near(1_000.0), &[DialogId(0x84).into()]).unwrap();
        assert_eq!(answers(&sim), [0x84]);
    }

    #[test]
    fn finds_the_nearest_or_the_one_of_a_model() {
        let map = field()
            .npc(Npc::at(300.0, 0.0).model(ModelId(1)))
            .npc(Npc::at(900.0, 0.0).model(ModelId(2)))
            .npc(Npc::at(2_500.0, 0.0).model(ModelId(3)));
        let sim = Scenario::new(map).start();
        let session = play(&sim);
        let found = |filter| {
            let npc = find_npc(&session, &filter).unwrap();
            npc.map(|npc| npc.model.0)
        };
        let model = |model| NpcFilter {
            at: None,
            model: Some(ModelId(model)),
        };
        assert_eq!(found(NpcFilter::default()), Some(1));
        assert_eq!(found(near(1_000.0)), Some(2));
        // Without a model, one far from the point is not meant
        assert_eq!(found(near(-1_000.0)), None);
        assert_eq!(found(model(3)), Some(3));
        assert_eq!(found(model(4)), None);
    }

    #[test]
    fn an_npc_that_is_not_there_is_an_error() {
        // The other one is not taken instead, and nobody walks anywhere
        let sim = Scenario::new(field().npc(Npc::at(-3_000.0, 0.0))).start();
        let error = talk(&play(&sim), &near(1_000.0), &[DialogId(0x84).into()]).unwrap_err();
        assert!(why(error).contains("no such NPC near 1000, 0"));
        assert_eq!(sim.commands(), []);
    }

    #[test]
    fn an_npc_out_of_sight_is_an_error_that_tells_how_far_it_is() {
        let sim = Scenario::new(field().npc(Npc::at(9_000.0, 0.0))).start();
        let error = talk(&play(&sim), &near(9_000.0), &[]).unwrap_err();
        assert!(why(error).contains("9000 away"));
    }

    #[test]
    fn an_obstacle_on_the_way_ends_the_walk() {
        let map = field()
            .npc(Npc::at(2_000.0, 0.0))
            .obstacle(Position::new(1_000.0, 0.0), 200.0);
        let sim = Scenario::new(map).start();
        let error = talk(&play(&sim), &near(2_000.0), &[DialogId(0x84).into()]).unwrap_err();
        assert!(why(error).contains("does not get to the NPC"));
        assert_eq!(answers(&sim), Vec::<u32>::new());
        assert!(play(&sim).now() < ms(60_000));
    }

    #[test]
    fn a_player_that_dies_on_the_way_talks_to_nobody() {
        let sim = Scenario::new(field().npc(Npc::at(2_000.0, 0.0)))
            .at(ms(2_000), |world| world.kill_player())
            .start();
        let error = talk(&play(&sim), &near(2_000.0), &[DialogId(0x84).into()]).unwrap_err();
        assert!(why(error).contains("died"));
    }

    #[test]
    fn a_map_change_on_the_way_is_an_error() {
        let sim = Scenario::new(field().npc(Npc::at(2_000.0, 0.0)))
            .map(Map::outpost(MapId(1), Position::new(0.0, 0.0)))
            .at(ms(2_000), |world| world.change_map(MapId(1)))
            .start();
        let error = talk(&play(&sim), &near(2_000.0), &[]).unwrap_err();
        assert!(why(error).contains("the map changed"));
    }

    #[test]
    fn an_answer_that_changes_the_map_is_the_last() {
        let npc = Npc::at(100.0, 0.0).answer(DialogId(1), |world| world.change_map(MapId(1)));
        let sim = Scenario::new(field().npc(npc))
            .map(Map::outpost(MapId(1), Position::new(0.0, 0.0)))
            .start();
        talk(
            &play(&sim),
            &near(100.0),
            &[DialogId(1).into(), DialogId(2).into()],
        )
        .unwrap();
        assert_eq!(count(&sim, |c| matches!(c, Command::Dialog(_))), 1);
    }

    #[test]
    fn stop_ends_the_wait_for_an_npc() {
        let control = Control::new();
        let button = control.clone();
        let sim = Scenario::new(field())
            .at(ms(3_000), move |_| button.stop())
            .start();
        let session = Session::new(&sim, control, 1, |_| {});
        let result = talk(&session, &near(0.0), &[]);
        assert_eq!(result, Err(Error::Stopped));
        assert!(session.now() < ms(3_200));
    }

    fn at_the_shrine(kurzick: u32, luxon: u32) -> Sim {
        let factions = Factions {
            kurzick,
            luxon,
            ..Factions::default()
        };
        let map = field().npc(Npc::at(1_000.0, 0.0));
        Scenario::new(map).factions(factions).start()
    }

    #[test]
    fn a_priest_of_the_other_side_is_bribed() {
        // Utils.au3: TakeFactionBlessing
        let bribe = vec![0x81, 0x2, 0x84, 0x86];
        let own = vec![0x85, 0x86];
        for (kurzick, luxon, faction, expected) in [
            (100, 200, Faction::Luxon, &own),
            (200, 100, Faction::Luxon, &bribe),
            (200, 100, Faction::Kurzick, &own),
            (100, 200, Faction::Kurzick, &bribe),
            (100, 100, Faction::Luxon, &own),
        ] {
            let sim = at_the_shrine(kurzick, luxon);
            let near = Position::new(900.0, 0.0);
            take_blessing(&play(&sim), near, faction).unwrap();
            assert_eq!(answers(&sim), *expected, "{faction:?}");
        }
    }

    #[test]
    fn unreadable_faction_points_do_not_choose_the_answers() {
        let sim = at_the_shrine(200, 100);
        sim.world(|world| world.unreadable(Value::Factions, ms(60_000)));
        let near = Position::new(1_000.0, 0.0);
        let error = take_blessing(&play(&sim), near, Faction::Luxon).unwrap_err();
        assert!(error.is_passing());
        assert_eq!(answers(&sim), Vec::<u32>::new());
    }
}
