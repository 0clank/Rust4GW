//! Kits, salvage, merchants, traders and the storage chest of the simulated game.

#![allow(clippy::unwrap_used)]

use gw_core::*;
use gw_sim::*;

const KIT: ModelId = ModelId(2992);
const SWORD: ModelId = ModelId(399);
const IRON: ModelId = ModelId(948);
const ECTO: ModelId = ModelId(930);

fn town(npc: Npc) -> Scenario {
    Scenario::new(Map::outpost(MapId(642), Position::default()).npc(npc)).gold(Gold {
        carried: 1_000,
        stored: 0,
    })
}

fn session(sim: &Sim) -> Session<'_> {
    Session::new(sim, Control::new(), 1, |_| {})
}

fn send(session: &Session, command: Command) {
    session.send(command).unwrap();
    session.sleep(ms(200)).unwrap();
}

fn talk(session: &Session) {
    let agents = session.agents().unwrap();
    let npc = agents.iter().find(|a| a.allegiance == Allegiance::Npc);
    send(session, Command::TalkTo(npc.unwrap().id));
}

fn item(session: &Session, bag: u8, slot: u8) -> Item {
    let bag = session.bag(BagIndex::new(bag).unwrap()).unwrap().unwrap();
    let mut items = bag.items.into_iter();
    items.find(|(place, _)| *place == slot).unwrap().1
}

fn refused(sim: &Sim) -> Vec<&'static str> {
    let log = sim.log().into_iter();
    log.filter_map(|entry| match entry.what {
        Happened::Refused { reason, .. } => Some(reason),
        _ => None,
    })
    .collect()
}

#[test]
fn salvage_takes_a_piece_and_a_use_of_the_kit() {
    let swords = Stuff::new(SWORD).stack(2).salvages_into(IRON, 3);
    let sim = town(Npc::at(0.0, 0.0))
        .carries(Stuff::kit(KIT, 1, 2))
        .carries(swords)
        .start();
    let session = session(&sim);
    let (kit, item) = (item(&session, 1, 1).id, item(&session, 1, 2).id);
    send(&session, Command::SalvageMaterials);
    send(&session, Command::StartSalvage { item, kit });
    send(&session, Command::SalvageMaterials);
    let count = |model| sim.world(|world| world.carried(model));
    assert_eq!((count(SWORD), count(IRON), count(KIT)), (1, 3, 0));
    assert_eq!(refused(&sim), ["no salvage has begun"]);
}

#[test]
fn a_merchant_trades_only_while_someone_is_there_and_at_the_right_price() {
    let sim = town(Npc::at(100.0, 0.0).merchant([Stuff::kit(KIT, 25, 2)]))
        .carries(Stuff::new(SWORD).stack(3).value(40))
        .start();
    let session = session(&sim);
    let item = item(&session, 1, 1).id;
    let sell = |count, price| Command::SellItem { item, count, price };
    assert_eq!(session.wares(), Ok(vec![]));
    send(&session, sell(3, 120));
    talk(&session);
    let ware = session.wares().unwrap()[0].id;
    let buy = |count, price| Command::BuyItem { ware, count, price };
    send(&session, sell(2, 81));
    send(&session, sell(2, 80));
    send(&session, buy(1, 100));
    send(&session, buy(10, 1_000));
    assert_eq!(session.gold().unwrap().carried, 980);
    let count = |model| sim.world(|world| world.carried(model));
    assert_eq!((count(SWORD), count(KIT)), (1, 1));
    let refused = refused(&sim);
    let no = "the price is not right";
    assert_eq!(
        refused,
        ["no merchant is there", no, "there is not enough gold"]
    );
}

#[test]
fn a_trader_deals_once_for_each_price_it_names() {
    let iron = Stuff::new(IRON).stack(25).interaction(Item::BASIC_MATERIAL);
    let sim = town(Npc::at(100.0, 0.0).trader([(IRON, 60), (ECTO, 700)]))
        .carries(iron)
        .start();
    let session = session(&sim);
    let item = item(&session, 1, 1).id;
    talk(&session);
    let deal = Deal::Sell;
    send(&session, Command::AskPrice { item, deal });
    assert_eq!(session.quote().unwrap().unwrap().price, 60);
    send(&session, Command::AcceptPrice(deal));
    send(&session, Command::AcceptPrice(deal));
    let item = session.trader_ware(ECTO).unwrap().unwrap().id;
    let deal = Deal::Buy;
    send(&session, Command::AskPrice { item, deal });
    send(&session, Command::AcceptPrice(deal));
    let count = |model| sim.world(|world| world.carried(model));
    assert_eq!((count(IRON), count(ECTO)), (15, 1));
    assert_eq!(session.gold().unwrap().carried, 1_000 + 60 - 700);
    assert_eq!(refused(&sim), ["the trader has named no price"]);
}

#[test]
fn moving_fills_up_stacks_and_swaps_all_else() {
    let sim = town(Npc::at(0.0, 0.0))
        .bag(BagIndex::MATERIALS, 38)
        .carries(Stuff::new(IRON).stack(100))
        .carries(Stuff::new(SWORD))
        .stores(Stuff::new(IRON).stack(200))
        .start();
    let session = session(&sim);
    let place = |bag, slot| {
        session
            .bag(BagIndex::new(bag).unwrap())
            .unwrap()
            .map(|bag| bag.id)
            .map(|bag| (bag, slot))
    };
    let to = |item: Item, bag, slot| {
        let (bag, slot) = place(bag, slot).unwrap();
        send(
            &session,
            Command::MoveItem {
                item: item.id,
                bag,
                slot,
            },
        );
    };
    to(item(&session, 1, 1), 8, 1);
    assert_eq!(item(&session, 8, 1).quantity, 250);
    assert_eq!(item(&session, 1, 1).quantity, 50);
    to(item(&session, 1, 2), 8, 1);
    assert_eq!(item(&session, 8, 1).model, SWORD);
    assert_eq!(item(&session, 1, 2).quantity, 250);
    // A place for materials takes nothing else
    to(item(&session, 1, 1), 6, 3);
    to(item(&session, 8, 1), 6, 3);
    assert_eq!(item(&session, 6, 3).quantity, 50);
    assert_eq!(item(&session, 8, 1).model, SWORD);
    assert_eq!(sim.world(|world| world.stored(IRON)), 50);
}
