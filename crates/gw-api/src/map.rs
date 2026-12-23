//! Map, travelling, difficulty and the state of a vanquish.

use gw_core::{
    Error, ExactDistrict, Factions, Instance, Language, MapId, MapState, Region, Result, TitleId,
    Vanquish,
};
use gw_memory::{Memory, MemoryError};

use crate::GameClient;
use crate::client::{MemoryResult, unreadable};

/// More than any outpost has.
const MAX_DISTRICT: u32 = 1_000;
// GWA2_ID.au3: ID_RUSSIAN is 10, the highest one there. The game may have some that it does not name
const MAX_LANGUAGE: u32 = 20;

impl<M: Memory> GameClient<M> {
    pub(crate) fn read_map(&self) -> Result<MapState> {
        // GWA2.au3: GetMapID
        let id = self.read_chain(&[0, 0x18, 0x44, 0x198]);
        let id = MapId(id.map_err(unreadable("the map"))?);
        let instance = self.read_instance()?;
        // GWA2.au3: WaitMapLoading and GetMapIsLoaded
        let loaded = match self.loaded_player()? {
            Some(player) => self
                .agent_pointer(player)
                .map_err(unreadable("the player"))?
                .is_some(),
            None => false,
        };
        Ok(MapState {
            id,
            instance,
            loaded,
        })
    }

    // GWA2.au3: GetMapType
    pub(crate) fn read_instance(&self) -> Result<Instance> {
        let address = self.addresses.instance_info.wrapping_add(4);
        let kind = self.memory.read_u32(address);
        match kind.map_err(unreadable("the kind of the map"))? {
            0 => Ok(Instance::Outpost),
            1 => Ok(Instance::Explorable),
            2 => Ok(Instance::Loading),
            other => Err(Error::Unreadable(format!(
                "the kind of the map: {other} is unknown"
            ))),
        }
    }

    // GWA2.au3: GetRegion. Its GetDistrict reads 0x220, and only the recorder uses it. By the public headers of GWToolbox,
    // CharContext, the number is at 0x22C and the language behind it, with the map at 0x198 where the original has it too
    pub(crate) fn read_district(&self) -> Result<ExactDistrict> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            let region = self.memory.read_u32(self.addresses.region)?;
            let number = self.read_chain(&[0, 0x18, 0x44, 0x22C])?;
            let language = self.read_chain(&[0, 0x18, 0x44, 0x230])?;
            Ok((region.cast_signed(), number, language))
        };
        let (region, number, language) = read().map_err(unreadable("the district"))?;
        // Something else is at these places: travelling there would go wrong
        // GWA2_ID.au3: region Districts and Regions
        if !(-2..=4).contains(&region) || number > MAX_DISTRICT || language > MAX_LANGUAGE {
            return Err(Error::Unreadable(format!(
                "the district: region {region}, number {number} and language {language} cannot be right"
            )));
        }
        Ok(ExactDistrict {
            region: Region(region),
            number,
            language: Language(language),
        })
    }

    // GWA2.au3: GetFoesKilled, GetFoesToKill
    pub(crate) fn read_vanquish(&self) -> Result<Vanquish> {
        self.check_loaded()?;
        let read = || -> MemoryResult<_> {
            Ok(Vanquish {
                killed: self.read_chain(&[0, 0x18, 0x2C, 0x84C])?,
                left: self.read_chain(&[0, 0x18, 0x2C, 0x850])?,
            })
        };
        read().map_err(unreadable("the number of foes"))
    }

    // CampaignStory.au3: CampaignStoryIsInCinematic
    pub(crate) fn read_cinematic(&self) -> Result<bool> {
        let read = || -> MemoryResult<_> {
            // Nothing is there if none was played yet
            if self.read_chain(&[0, 0x18, 0x30])? == 0 {
                return Ok(false);
            }
            Ok(self.read_chain(&[0, 0x18, 0x30, 4])? != 0)
        };
        read().map_err(unreadable("the cinematic"))
    }

    // GWA2.au3: GetKurzickFaction, GetMaxKurzickFaction, GetLuxonFaction, GetMaxLuxonFaction, GetFaction
    pub(crate) fn read_factions(&self) -> Result<Factions> {
        let faction = |offset| self.read_chain(&[0, 0x18, 0x2C, offset]);
        let read = || -> MemoryResult<_> {
            Ok(Factions {
                kurzick: faction(0x748)?,
                kurzick_max: faction(0x7B8)?,
                luxon: faction(0x758)?,
                luxon_max: faction(0x7BC)?,
            })
        };
        read().map_err(unreadable("the faction points"))
    }

    // GWA2.au3: GetExperience
    pub(crate) fn read_experience(&self) -> Result<u32> {
        self.read_chain(&[0, 0x18, 0x2C, 0x740])
            .map_err(unreadable("the experience"))
    }

    // GWA2.au3: GetTitleByIndex, GetTitleProgress. The index is the ID of the title: GetNornTitle, GetAsuraTitle and others
    // GWA2_Assembly.au3: TITLE_STRUCT_TEMPLATE, CurrentPoints
    pub(crate) fn read_title_points(&self, title: TitleId) -> Result<u32> {
        self.read_title(title, 0x4)
            .map_err(unreadable(format!("the points of title {title}")))
    }

    /// A value of a title.
    // GWA2.au3: GetTitleProgress
    pub(crate) fn read_title(&self, title: TitleId, offset: u32) -> MemoryResult<u32> {
        const SIZE: u32 = 0x2C;
        let place = title.0.checked_mul(SIZE);
        let place = place.and_then(|at| at.checked_add(offset));
        let place = place.ok_or(MemoryError::Read {
            address: 0,
            size: 4,
        })?;
        self.read_chain(&[0, 0x18, 0x2C, 0x81C, place])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::FakeGame;
    use gw_core::Game;

    #[test]
    fn a_map_is_loaded_when_everything_is_there() {
        let game = FakeGame::new();
        let map = MapState {
            id: MapId(200),
            instance: Instance::Explorable,
            loaded: true,
        };
        assert_eq!(game.client().map(), Ok(map));

        // Each alone means that the map is not there yet
        for (address, value) in [
            (FakeGame::MY_ID, 0),
            (FakeGame::MAX_AGENTS, 0),
            (FakeGame::agent_slot(FakeGame::PLAYER), 0),
        ] {
            let game = FakeGame::new();
            game.set(address, value);
            let map = MapState {
                loaded: false,
                ..map
            };
            assert_eq!(game.client().map(), Ok(map), "{address:#x}");
        }
    }

    #[test]
    fn a_district_that_cannot_be_right_is_not_shown() {
        let game = FakeGame::new();
        for (address, value) in [
            (FakeGame::REGION, 0xFFFF_FFFE),
            (FakeGame::CHARACTER + 0x22C, 3),
            (FakeGame::CHARACTER + 0x230, 9),
        ] {
            game.set(address, value);
        }
        let district = ExactDistrict {
            region: Region(-2),
            number: 3,
            language: Language(9),
        };
        assert_eq!(game.client().district(), Ok(district));
        game.set(FakeGame::CHARACTER + 0x22C, 0x1234_5678);
        assert!(game.client().district().unwrap_err().is_passing());
    }

    #[test]
    fn nothing_of_the_old_map_is_shown_while_loading() {
        let game = FakeGame::new();
        // The values of the old map are still in memory
        game.set(FakeGame::INSTANCE_INFO + 4, 2);
        let client = game.client();

        let map = client.map().unwrap();
        assert_eq!((map.instance, map.loaded), (Instance::Loading, false));
        assert_eq!(client.player_id(), Err(Error::NotLoaded));
        assert_eq!(client.agent(FakeGame::PLAYER), Ok(None));
        assert_eq!(client.agents(), Ok(vec![]));
        assert_eq!(client.target(), Err(Error::NotLoaded));
        assert_eq!(client.party(), Err(Error::NotLoaded));
        assert_eq!(client.vanquish(), Err(Error::NotLoaded));
        let skillbar = client.skillbar(gw_core::Member::Player);
        assert_eq!(skillbar, Err(Error::NotLoaded));
    }

    #[test]
    fn an_unknown_kind_of_map_is_an_error() {
        let game = FakeGame::new();
        game.set(FakeGame::INSTANCE_INFO + 4, 7);
        assert!(game.client().map().unwrap_err().is_passing());
    }

    #[test]
    fn unreadable_counts_of_foes_do_not_look_like_a_finished_vanquish() {
        let game = FakeGame::new();
        assert_eq!(
            game.client().vanquish(),
            Ok(Vanquish {
                killed: 12,
                left: 130
            })
        );
        game.set(FakeGame::GAME_CONTEXT + 0x2C, 0);
        let error = game.client().vanquish().unwrap_err();
        assert!(matches!(error, Error::Unreadable(what) if what.contains("the number of foes")));
    }

    #[test]
    fn faction_points_are_not_mixed_up() {
        let factions = Factions {
            kurzick: 1000,
            kurzick_max: 20000,
            luxon: 3000,
            luxon_max: 40000,
        };
        assert_eq!(FakeGame::new().client().factions(), Ok(factions));
    }

    #[test]
    fn experience_is_that_of_the_character_and_never_made_up() {
        let game = FakeGame::new();
        game.set(FakeGame::WORLD + 0x740, 1_234_567);
        assert_eq!(game.client().experience(), Ok(1_234_567));
        game.set(FakeGame::GAME_CONTEXT + 0x2C, 0);
        let error = game.client().experience().unwrap_err();
        assert!(matches!(error, Error::Unreadable(what) if what.contains("the experience")));
    }

    #[test]
    fn title_points_are_those_of_the_title_and_never_made_up() {
        const TITLES: u32 = 0x9_0000;
        let game = FakeGame::new();
        // GWA2_ID.au3: ID_ASURA_TITLE, ID_NORN_TITLE
        let (asura, norn) = (TitleId(0x26), TitleId(0x29));
        let points = |title| game.client().title_points(title);
        // No list yet
        assert!(matches!(points(norn), Err(Error::Unreadable(what)) if what.contains("title 41")));

        game.add(TITLES, &[0; 48 * 0x2C]);
        game.set(FakeGame::WORLD + 0x81C, TITLES);
        game.set(TITLES + 41 * 0x2C + 4, 159_999);
        game.set(TITLES + 38 * 0x2C + 4, 12);
        assert_eq!((points(norn), points(asura)), (Ok(159_999), Ok(12)));
        assert!(matches!(
            points(TitleId(u32::MAX)),
            Err(Error::Unreadable(_))
        ));
    }

    #[test]
    fn a_cinematic_plays_while_its_number_is_there() {
        let game = FakeGame::new();
        assert_eq!(game.client().cinematic(), Ok(false));
        game.add(0x9_0000, &[0; 8]);
        game.set(FakeGame::GAME_CONTEXT + 0x30, 0x9_0000);
        assert_eq!(game.client().cinematic(), Ok(false));
        game.set(0x9_0004, 3);
        assert_eq!(game.client().cinematic(), Ok(true));
    }
}
