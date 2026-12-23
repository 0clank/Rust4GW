//! The patterns, in the order and with the offsets of the original.
//!
//! An offset belongs to the rule that a result is the start of the match minus 1, plus the offset: see [`super::pattern`].

/// What to look for in the code of the game.
#[derive(Clone, Copy, Debug)]
pub(super) enum Code {
    /// Bytes in hexadecimal. `00` matches anything.
    Bytes(&'static str),
    /// The place where the game reports a failed check: it loads the addresses of these two texts.
    Assertion {
        file: &'static str,
        message: &'static str,
    },
}

pub(super) struct Pattern {
    pub name: &'static str,
    pub code: Code,
    pub offset: i32,
}

const fn bytes(name: &'static str, hex: &'static str, offset: i32) -> Pattern {
    let code = Code::Bytes(hex);
    Pattern { name, code, offset }
}

const fn assertion(name: &'static str, file: &'static str, message: &'static str) -> Pattern {
    Pattern {
        name,
        code: Code::Assertion { file, message },
        offset: 0,
    }
}

// GWA2_Assembly.au3: RegisterScanPatterns, and GWA2_Assembly_Chatlog.au3: AddChatLogScanPattern.
// The type of the original (`ptr`, `func`, `hook`) is left out: nothing uses it, MapScanResultsToLabels decides.
pub(super) const PATTERNS: &[Pattern] = &[
    bytes("BasePointer", "506A0F6A00FF35", 0x8),
    bytes("Ping", "568B750889165E", -0x3),
    bytes("StatusCode", "8945088D45086A04", -0x10),
    bytes("PacketSend", "C747540000000081E6", -0x4F),
    bytes("PacketLocation", "83C40433C08BE55DC3A1", 0xB),
    bytes("Action", "8B7508578BF983FE09750C6877", -0x3),
    bytes("ActionBase", "8D1C87899DF4", -0x3),
    bytes("Environment", "6BC67C5E05", 0x6),
    assertion("PreGame", r"P:\Code\Gw\Ui\UiPregame.cpp", "!s_scene"),
    assertion("FrameArray", r"P:\Code\Engine\Frame\FrMsg.cpp", "frame"),
    bytes("SceneContext", "D9E0D95DFC8B01", 0),
    bytes("SkillBase", "69C6A40000005E", 0x9),
    bytes("SkillTimer", "FFD68B4DF08BD88B4708", -0x3),
    bytes("UseSkill", "85F6745B83FE1174", -0x127),
    bytes("UseHeroSkill", "BA02000000B954080000", -0x59),
    assertion(
        "FriendList",
        r"P:\Code\Gw\Friend\FriendApi.cpp",
        "friendName && *friendName",
    ),
    bytes("PlayerStatus", "83FE037740FF24B50000000033C0", -0x25),
    bytes("AddFriend", "8B751083FE037465", -0x47),
    bytes("RemoveFriend", "83F803741D83F8047418", 0x0),
    bytes("AttributeInfo", "BA3300000089088d4004", -0x3),
    bytes("IncreaseAttribute", "8B7D088B702C8B1F3B9E00050000", -0x5A),
    bytes("DecreaseAttribute", "8B8AA800000089480C5DC3CC", 0x19),
    bytes("Transaction", "85FF741D8B4D14EB08", -0x7E),
    bytes("BuyItemBase", "D9EED9580CC74004", 0xF),
    bytes("RequestQuote", "8B752083FE107614", -0x34),
    bytes(
        "Salvage",
        "33C58945FC8B45088945F08B450C8945F48B45108945F88D45EC506A10C745EC77",
        -0xA,
    ),
    bytes("SalvageGlobal", "8B4A04538945F48B4208", 0x1),
    bytes("AgentBase", "8B0C9085C97419", -0x3),
    bytes("ChangeTarget", "3BDF0F95", -0x89),
    bytes(
        "CurrentTarget",
        "83C4085F8BE55DC3CCCCCCCCCCCCCCCCCCCCCCCCCCCCCC55",
        -0xE,
    ),
    bytes("MyID", "83EC08568BF13B15", -0x3),
    bytes("Move", "558BEC83EC208D45F0", 0x1),
    bytes("ClickCoords", "8B451C85C0741CD945F8", 0xD),
    bytes("InstanceInfo", "6A2C50E80000000083C408C7", 0xE),
    bytes("WorldConst", "8D0476C1E00405", 0x8),
    bytes("Region", "6A548D46248908", -0x3),
    bytes("AreaInfo", "6BC67C5E05", 0x6),
    bytes("TradeCancel", "C745FC01000000506A04", -0x6),
    bytes("UIMessage", "B900000000E8000000005DC3894508", -0x14),
    bytes("CompassFlag", "8D451050566A5D57", 0x1),
    bytes(
        "PartySearchButtonCallback",
        "8B450883EC08568BF18B480483F90E",
        -0x2,
    ),
    bytes("PartyWindowButtonCallback", "837d0800578bf97411", -0x2),
    bytes("EnterMission", "83C902890A5D", 0x24),
    bytes("SetDifficulty", "83C41C682A010010", 0x8C),
    bytes("OpenChest", "83C901894B24", 0x29),
    bytes("Dialog", "894B248B4B2883E900", 0x16),
    bytes("AiMode", "683A000010FF36", 0x1),
    bytes("HeroCommand", "33D268E0010000", 0x1),
    bytes("HeroSkills", "8B4E04505185FF", 0x1),
    assertion(
        "PlayerAdd",
        r"P:\Code\Gw\Ui\Game\Party\PtInvite.cpp",
        "m_invitePlayerId",
    ),
    assertion(
        "PlayerKick",
        r"P:\Code\Gw\Ui\Game\Party\PtUtil.cpp",
        "playerId == MissionCliGetPlayerId()",
    ),
    bytes("PartyInvitations", "8B7D0C8BF083C4048B4704", 0x1),
    bytes("ActiveQuest", "8B45083B46040F842D010000", 0x1),
    bytes("Engine", "568B3085F67478EB038D4900D9460C", -0x22),
    bytes("Render", "F6C401741C68", -0x68),
    bytes("LoadFinished", "2BD9C1E303", 0xA0),
    bytes("Trader", "8D4DFC51576A5650", -0x3C),
    bytes("TradePartner", "6A008D45F8C745F801000000", -0xC),
    // Not as in the original, which looks for "codedString": three functions check that, and the first one is another
    // function, which crashes the game. Only the right one also checks "resultFunc"
    assertion(
        "ValidateAsyncDecodeStr",
        r"P:\Code\Engine\Text\TextApi.cpp",
        "resultFunc",
    ),
    bytes("ChatLog", "8B4508837D0C07", -0x20),
    // Not in the original. Py4GW_Reforged_Native: offsets/stoc.json, 0x6 before the bytes, and places here are 1 before them
    bytes("ServerMessages", "750433C05DC38B4108A80175", -0x5),
    // The same: offsets/map.json query_altitude_callsite, where the call is 5 before the bytes
    bytes("Height", "D9068D45C883C410", -0x4),
];
