//! The towns where the original trades, and how to get to their merchants.

use std::time::SystemTime;

use gw_api::npc::{NpcFilter, find_npc, go_to_npc};
use gw_api::trade::is_merchant_open;
use gw_api::travel::{Districts, travel_to};
use gw_core::{Completion, Error, MapId, Position, Result, Session};
use gw_data::maps;

use crate::cinematics::wait_loaded;
use crate::{Ended, MoveOptions, move_to};

/// Where to buy and sell.
// Utils.au3: NPCCoordinatesInTown
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TradeTown {
    EmbarkBeach,
    #[default]
    EyeOfTheNorth,
    /// It has no material traders that are known here.
    GreatTempleOfBalthazar,
    WizardsIsle,
    /// The first town with all traders for a character of Cantha. The original does not have it.
    KainengCenter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shop {
    Merchant,
    BasicMaterials,
    RareMaterials,
}

impl TradeTown {
    /// The map it is today, as some towns are another one during festivals.
    pub fn map(self) -> Result<MapId> {
        let name = match self {
            Self::EmbarkBeach => "EMBARK_BEACH",
            Self::EyeOfTheNorth => "EYE_OF_THE_NORTH",
            Self::GreatTempleOfBalthazar => "GREAT_TEMPLE_OF_BALTHAZAR",
            Self::WizardsIsle => "WIZARDS_ISLE",
            Self::KainengCenter => "KAINENG_CENTER_DEFAULT",
        };
        let map = maps::by_name(name, SystemTime::now());
        map.ok_or_else(|| Error::Failed(format!("there is no map {name}")))
    }

    /// The one in which the player is, if it has material traders.
    pub(crate) fn with_traders_here(session: &Session) -> Result<Option<Self>> {
        let map = wait_loaded(session)?.id;
        let mut towns = [Self::EyeOfTheNorth, Self::EmbarkBeach, Self::WizardsIsle].into_iter();
        Ok(towns.find(|town| town.map().is_ok_and(|other| other == map)))
    }

    /// This one, or Kaineng Center if the character can only travel there, as a new one in Cantha.
    pub(crate) fn or_unlocked(self, session: &Session) -> Result<Self> {
        let unlocked = match session.completion(Completion::Unlocked) {
            Ok(unlocked) => unlocked,
            Err(error @ (Error::Stopped | Error::GameClosed)) => return Err(error),
            Err(_) => return Ok(self),
        };
        let has = |town: Self| Ok::<_, Error>(unlocked.contains(town.map()?));
        Ok(match !has(self)? && has(Self::KainengCenter)? {
            true => Self::KainengCenter,
            false => self,
        })
    }

    // Utils.au3: NPCCoordinatesInTown
    fn position(self, shop: Shop) -> Option<Position> {
        use Shop::{BasicMaterials, Merchant, RareMaterials};
        let (x, y) = match (self, shop) {
            (Self::EmbarkBeach, Merchant) => (2_158.0, -2_006.0),
            (Self::EmbarkBeach, BasicMaterials) => (2_997.0, -2_271.0),
            (Self::EmbarkBeach, RareMaterials) => (2_928.0, -2_452.0),
            (Self::EyeOfTheNorth, Merchant) => (-2_700.0, 1_075.0),
            (Self::EyeOfTheNorth, BasicMaterials) => (-1_850.0, 875.0),
            (Self::EyeOfTheNorth, RareMaterials) => (-2_100.0, 1_125.0),
            (Self::GreatTempleOfBalthazar, Merchant) => (-4_800.0, -7_400.0),
            (Self::GreatTempleOfBalthazar, _) => return None,
            (Self::WizardsIsle, Merchant) => (3_550.0, 9_050.0),
            (Self::WizardsIsle, BasicMaterials) => (3_750.0, 10_000.0),
            (Self::WizardsIsle, RareMaterials) => (3_250.0, 9_950.0),
            // Recorded: Natsuko, Yutake and Jiazhen Li, see the table `npc` of world/world.db
            (Self::KainengCenter, Merchant) => (1_448.0, -2_024.0),
            (Self::KainengCenter, BasicMaterials) => (1_592.0, -796.0),
            (Self::KainengCenter, RareMaterials) => (1_495.0, -1_315.0),
        };
        Some(Position::new(x, y))
    }

    pub(crate) fn travel(self, session: &Session, districts: Districts) -> Result<()> {
        travel_to(session, self.map()?, districts)
    }

    /// Travels there and opens the window of a merchant or trader.
    // Utils-Storage.au3: SellItemsToMerchant, SellBasicMaterialsToMerchant, BuyInTown. Without UseCitySpeedBoost
    pub(crate) fn go_to(self, session: &Session, shop: Shop, districts: Districts) -> Result<()> {
        let Some(at) = self.position(shop) else {
            return Err(Error::Failed(format!(
                "it is not known where in {self:?} the trader for {shop:?} is"
            )));
        };
        self.travel(session, districts)?;
        // Not to get stuck on the way
        let before = (self == Self::EmbarkBeach).then(|| Position::new(1_950.0, 0.0));
        for point in before.into_iter().chain([at]) {
            if move_to(session, point, &MoveOptions::default())? != Ended::Done {
                return Err(Error::Failed(format!("the player did not get to {shop:?}")));
            }
        }
        let filter = NpcFilter {
            at: Some(at),
            model: None,
        };
        let npc = find_npc(session, &filter)?;
        let npc =
            npc.ok_or_else(|| Error::Failed(format!("nobody is where {shop:?} should be")))?;
        go_to_npc(session, npc.id)?;
        // Whether a trader is one shows when it is asked for a price
        if shop == Shop::Merchant && !is_merchant_open(session)? {
            return Err(Error::Failed("the merchant shows no wares".to_owned()));
        }
        Ok(())
    }
}
