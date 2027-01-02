//! Compares the code with the original, instruction by instruction.

use iced_x86::{
    CC_e, CC_ne, Decoder, DecoderOptions, Formatter, IntelFormatter, MemorySizeOptions, OpKind,
};

use super::game::{
    ADDRESSES, BLOCK, COUNTER, DRAWING_START, FakeGame, QUEUE, QUOTE_ITEM, QUOTE_NUMBER,
    QUOTE_PRICE, SAVED_INDEX, STOP_DRAWING, addresses,
};
use crate::inject::Hook;
use crate::inject::code::{Places, assemble};

/// The lines of GWA2_Assembly.au3 in AssemblerCreateMain, without `_('` and `')`.
const MAIN: &str = "
MainProc:
pushad
pushfd
mov eax,dword[BasePointer]
test eax,eax
jz RegularFlow
mov eax,dword[eax]
test eax,eax
jz RegularFlow
mov eax,dword[eax+18]
test eax,eax
jz RegularFlow
mov eax,dword[eax+44]
test eax,eax
jz RegularFlow
mov ebx,dword[eax+19C]
test ebx,ebx
jz RegularFlow
mov eax,dword[eax+198]
cmp eax,0
je HandleCase
mov ebx,eax
imul ebx,ebx,7C
add ebx,dword[Environment]
test ebx,ebx
jz RegularFlow
mov ebx,dword[ebx+10]
test ebx,40001
jz RegularFlow
HandleCase:
mov eax,dword[QueueCounter]
mov ecx,eax
shl eax,8
add eax,QueueBase
mov ebx,dword[eax]
test ebx,ebx
jz MainExit
mov dword[eax],0
mov eax,ecx
inc eax
cmp eax,QueueSize
jnz SubSkipReset
xor eax,eax
SubSkipReset:
mov dword[QueueCounter],eax
jmp MainExit
RegularFlow:
mov eax,dword[QueueCounter]
mov ecx,eax
shl eax,8
add eax,QueueBase
mov ebx,dword[eax]
test ebx,ebx
jz MainExit
mov dword[SavedIndex],ecx
mov dword[eax],0
jmp ebx
CommandReturn:
mov ecx,dword[SavedIndex]
mov edx,dword[QueueCounter]
cmp edx,ecx
jnz MainExit
mov eax,ecx
inc eax
cmp eax,QueueSize
jnz MainSkipReset
xor eax,eax
MainSkipReset:
mov dword[QueueCounter],eax
MainExit:
popfd
popad
mov ebp,esp
fld st(0),dword[ebp+8]
ljmp MainReturn
";

/// From AssemblerCreateCommands, AssemblerCreateSkillCommands, AssemblerCreateAgentCommands, AssemblerCreateMapCommands,
/// AssemblerCreateAttributeCommands, AssemblerCreateFriendCommands and AssemblerCreateUICommands.
const HANDLERS: &str = "
CommandPacketSend:
lea edx,dword[eax+8]
push edx
mov ebx,dword[eax+4]
push ebx
mov eax,dword[PacketLocation]
push eax
call PacketSend
pop eax
pop ebx
pop edx
ljmp CommandReturn
CommandSendChat:
lea edx,dword[eax+4]
push edx
mov ebx,11c
push ebx
mov eax,dword[PacketLocation]
push eax
call PacketSend
pop eax
pop ebx
pop edx
ljmp CommandReturn
CommandUseSkill:
mov ecx,dword[eax+10]
push ecx
mov ebx,dword[eax+C]
push ebx
mov edx,dword[eax+8]
push edx
mov ecx,dword[eax+4]
push ecx
call UseSkill
add esp,10
ljmp CommandReturn
CommandUseHeroSkill:
mov ecx,dword[eax+8]
push ecx
mov ecx,dword[eax+C]
push ecx
mov ecx,dword[eax+4]
push ecx
call UseHeroSkill
add esp,C
ljmp CommandReturn
CommandChangeTarget:
mov eax,dword[eax+4]
test eax,eax
jz ChooseTarget
cmp eax,dword[MaxAgents]
jae CommandReturn
mov edx,dword[AgentBase]
test edx,edx
jz CommandReturn
cmp dword[edx+eax*4],0
jz CommandReturn
ChooseTarget:
xor edx,edx
push edx
push eax
call ChangeTarget
add esp,8
ljmp CommandReturn
CommandMove:
lea eax,dword[eax+4]
push eax
call Move
pop eax
ljmp CommandReturn
CommandAction:
mov ecx,dword[ActionBase]
cmp dword[eax+C],0
jnz ActionType2
ActionType1:
mov ecx,dword[ecx+C]
jmp ActionCommon
ActionType2:
mov ecx,dword[ecx+4]
ActionCommon:
add ecx,A8
push 0
add eax,4
push eax
push dword[eax+4]
mov edx,0
call Action
ljmp CommandReturn
CommandIncreaseAttribute:
mov edx,dword[eax+4]
push edx
mov ecx,dword[eax+8]
push ecx
call IncreaseAttribute
add esp,8
ljmp CommandReturn
CommandDecreaseAttribute:
mov edx,dword[eax+4]
push edx
mov ecx,dword[eax+8]
push ecx
call DecreaseAttribute
add esp,8
ljmp CommandReturn
CommandEnterMission:
push dword[eax+4]
call EnterMission
add esp,4
ljmp CommandReturn
CommandPlayerStatus:
mov eax,dword[eax+4]
push eax
call PlayerStatus
pop eax
ljmp CommandReturn
CommandUIMsg:
push 0
mov edx,eax
add edx,8
push edx
push dword[eax+4]
call UIMessage
add esp,C
ljmp CommandReturn
";

/// From AssemblerCreateSellItemCommand, AssemblerCreateBuyItemCommand, AssemblerCreateRequestQuoteCommand,
/// AssemblerCreateRequestQuoteSellCommand, AssemblerCreateTraderBuyCommand, AssemblerCreateTraderSellCommand,
/// AssemblerCreateSalvageCommand and AssemblerCreateTrader. Where the original gives only `[eax]`, here is `dword[eax]`,
/// and all digits are capital letters. Only CommandCraftItem is not as it is there: see `craft`.
const TRADE: &str = "
CommandSellItem:
push 0
push 0
push 0
push dword[eax+C]
add eax,4
mov ecx,dword[eax]
test ecx,ecx
jz SellItemAll
push eax
jmp SellItemContinue
SellItemAll:
push 0
SellItemContinue:
add eax,4
push eax
push 1
push 0
push B
call Transaction
add esp,24
ljmp CommandReturn
CommandBuyItem:
mov esi,eax
add esi,10
mov ecx,eax
add ecx,4
push ecx
mov edx,eax
add edx,8
push edx
push 1
push 0
push 0
push 0
push 0
mov eax,dword[eax+C]
push eax
push 1
call Transaction
add esp,24
ljmp CommandReturn
CommandRequestQuote:
mov dword[TraderCostID],0
mov dword[TraderCostValue],0
mov esi,eax
add esi,4
push esi
push 1
push 0
push 0
push 0
push 0
push 0
push C
mov ecx,0
mov edx,2
call RequestQuote
add esp,20
ljmp CommandReturn
CommandRequestQuoteSell:
mov dword[TraderCostID],0
mov dword[TraderCostValue],0
push 0
push 0
push 0
add eax,4
push eax
push 1
push 0
push 0
push D
xor edx,edx
call RequestQuote
add esp,20
ljmp CommandReturn
CommandTraderBuy:
push 0
push TraderCostID
push 1
push 0
push 0
push 0
push 0
mov edx,dword[TraderCostValue]
push edx
push C
mov ecx,C
call Transaction
add esp,24
mov dword[TraderCostID],0
mov dword[TraderCostValue],0
ljmp CommandReturn
CommandTraderSell:
push 0
push 0
push 0
push dword[TraderCostValue]
push 0
push TraderCostID
push 1
push 0
push D
mov ecx,D
xor edx,edx
call Transaction
add esp,24
mov dword[TraderCostID],0
mov dword[TraderCostValue],0
ljmp CommandReturn
CommandSalvage:
mov ebx,SalvageGlobal
mov ecx,dword[eax+4]
mov dword[ebx],ecx
add ebx,4
mov ecx,dword[eax+8]
mov dword[ebx],ecx
mov ebx,dword[eax+4]
push ebx
mov ebx,dword[eax+8]
push ebx
mov ebx,dword[eax+C]
push ebx
call Salvage
add esp,C
ljmp CommandReturn
CommandCraftItem:
push 0
lea ecx,dword[eax+8]
push ecx
push 1
push 0
mov edx,dword[eax+C]
lea ecx,dword[eax+edx*4+10]
push ecx
lea ecx,dword[eax+10]
push ecx
push edx
push dword[eax+4]
push 3
call Transaction
add esp,24
ljmp CommandReturn
TraderProc:
push eax
mov eax,dword[ebx+28]
mov eax,dword[eax]
mov dword[TraderCostID],eax
mov eax,dword[ebx+28]
mov eax,dword[eax+4]
mov dword[TraderCostValue],eax
pop eax
mov ebx,dword[ebp+C]
mov esi,eax
push eax
mov eax,dword[TraderQuoteID]
inc eax
cmp eax,200
jnz TraderSkipReset
xor eax,eax
TraderSkipReset:
mov dword[TraderQuoteID],eax
pop eax
ljmp TraderReturn
";

// GWA2_Assembly.au3: AssemblerCreateRenderingMod
const DRAWING: &str = "
RenderingModProc:
add esp,4
cmp dword[DisableRendering],1
ljmp RenderingModReturn
";

/// Address and text of each instruction, in the notation of the original with all names as numbers.
fn disassemble(code: &[u8], address: u32) -> Vec<(u32, String)> {
    let mut formatter = IntelFormatter::new();
    let options = formatter.options_mut();
    options.set_hex_suffix("");
    options.set_uppercase_hex(true);
    options.set_small_hex_numbers_in_decimal(false);
    options.set_add_leading_zero_to_hex_numbers(false);
    options.set_branch_leading_zeros(false);
    options.set_show_branch_size(false);
    options.set_memory_size_options(MemorySizeOptions::Always);
    options.set_cc_e(CC_e::z);
    options.set_cc_ne(CC_ne::nz);
    Decoder::with_ip(32, code, u64::from(address), DecoderOptions::NONE)
        .iter()
        .map(|instruction| {
            let mut text = String::new();
            formatter.format(&instruction, &mut text);
            let text = text
                .replace(" ptr ", "")
                .replace("ds:", "")
                .replace("fld st,", "fld ")
                .replace("imul ebx,7C", "imul ebx,ebx,7C");
            (instruction.ip32(), text)
        })
        .collect()
}

/// The lines of the original with every name as a number. Labels get the addresses of the instructions at the same places.
fn original(listing: &str, code: &[(u32, String)], hook: &Hook) -> Vec<String> {
    let mut names = vec![
        ("BasePointer", ADDRESSES.base_pointer),
        ("AgentBase", ADDRESSES.agent_base),
        ("MaxAgents", ADDRESSES.max_agents),
        ("Environment", ADDRESSES.environment),
        ("PacketLocation", ADDRESSES.packet_location),
        ("PacketSend", ADDRESSES.packet_send),
        ("UseSkill", ADDRESSES.use_skill),
        ("UseHeroSkill", ADDRESSES.use_hero_skill),
        ("ChangeTarget", ADDRESSES.change_target),
        ("Move", ADDRESSES.move_to),
        ("Action", ADDRESSES.action),
        ("ActionBase", ADDRESSES.action_base),
        ("IncreaseAttribute", ADDRESSES.increase_attribute),
        ("DecreaseAttribute", ADDRESSES.decrease_attribute),
        ("EnterMission", ADDRESSES.enter_mission),
        ("PlayerStatus", ADDRESSES.player_status),
        ("UIMessage", ADDRESSES.ui_message),
        ("MainReturn", ADDRESSES.main_return),
        ("SavedIndex", SAVED_INDEX),
        ("QueueCounter", COUNTER),
        ("QueueBase", QUEUE),
        ("QueueSize", 0x40),
        ("Transaction", ADDRESSES.transaction),
        ("RequestQuote", ADDRESSES.request_quote),
        ("Salvage", ADDRESSES.salvage),
        ("SalvageGlobal", ADDRESSES.salvage_global),
        ("TraderReturn", ADDRESSES.trader_return),
        ("TraderQuoteID", QUOTE_NUMBER),
        ("TraderCostID", QUOTE_ITEM),
        ("TraderCostValue", QUOTE_PRICE),
        ("DisableRendering", STOP_DRAWING),
        ("RenderingModReturn", DRAWING_START + 0xA),
    ];
    let mut lines = Vec::new();
    for line in listing.lines().filter(|line| !line.is_empty()) {
        match line.strip_suffix(':') {
            Some(label) => names.push((label, code[lines.len()].0)),
            None => lines.push(line),
        }
    }
    let address = |label| names.iter().find(|(name, _)| *name == label).unwrap().1;
    assert_eq!(address("MainProc"), BLOCK + 0x20);
    assert_eq!(address("CommandPacketSend"), hook.handlers.packet_send);
    assert_eq!(address("CommandSendChat"), hook.handlers.send_chat);
    assert_eq!(address("CommandUseSkill"), hook.handlers.use_skill);
    let of_hero = hook.handlers.use_hero_skill;
    assert_eq!(address("CommandUseHeroSkill"), of_hero);
    assert_eq!(address("CommandChangeTarget"), hook.handlers.change_target);
    assert_eq!(address("CommandMove"), hook.handlers.move_to);
    assert_eq!(address("CommandAction"), hook.handlers.action);
    let raise = hook.handlers.increase_attribute;
    assert_eq!(address("CommandIncreaseAttribute"), raise);
    let lower = hook.handlers.decrease_attribute;
    assert_eq!(address("CommandDecreaseAttribute"), lower);
    let enter = hook.handlers.enter_mission;
    assert_eq!(address("CommandEnterMission"), enter);
    let status = hook.handlers.player_status;
    assert_eq!(address("CommandPlayerStatus"), status);
    assert_eq!(address("CommandUIMsg"), hook.handlers.ui_message);
    let trade = &hook.handlers.trade;
    assert_eq!(address("CommandSellItem"), trade.sell);
    assert_eq!(address("CommandBuyItem"), trade.buy);
    assert_eq!(address("CommandRequestQuote"), trade.ask_to_buy);
    assert_eq!(address("CommandRequestQuoteSell"), trade.ask_to_sell);
    assert_eq!(address("CommandTraderBuy"), trade.buy_from_trader);
    assert_eq!(address("CommandTraderSell"), trade.sell_to_trader);
    assert_eq!(address("CommandSalvage"), trade.salvage);
    assert_eq!(address("CommandCraftItem"), trade.craft);
    assert_eq!(address("TraderProc"), trade.trader);
    assert_eq!(address("RenderingModProc"), hook.handlers.drawing);

    lines
        .into_iter()
        .map(|line| {
            let line = line
                .replace("st(0),", "")
                .replace("ljmp ", "jmp ")
                .replace("je ", "jz ")
                .replace("11c", "11C");
            let line = if line.starts_with("lea") {
                line.replace("dword[", "[")
            } else {
                line
            };
            // Whole words only
            let mut text = String::new();
            for part in line.split_inclusive([' ', ',', '[', ']', '+']) {
                let word = part.trim_end_matches([' ', ',', '[', ']', '+']);
                match names.iter().find(|(name, _)| *name == word) {
                    Some((_, number)) => {
                        text += &format!("{number:X}{}", &part[word.len()..]);
                    }
                    None => text += part,
                }
            }
            text
        })
        .collect()
}

#[test]
fn the_code_is_that_of_the_original() {
    let game = FakeGame::new();
    let hook = game.install().unwrap();
    // Up to the first 0 bytes after the last jump
    let bytes = game.bytes(BLOCK + 0x20, 0xFE0);
    let size = bytes.iter().rposition(|byte| *byte != 0).unwrap() + 1;
    // The last jump goes back, so its highest byte is FF and not cut off
    let code = disassemble(&bytes[..size], BLOCK + 0x20);
    let expected = original(&format!("{MAIN}{HANDLERS}{TRADE}{DRAWING}"), &code, &hook);

    let code: Vec<_> = code.into_iter().map(|(_, text)| text).collect();
    assert_eq!(code, expected);
}

#[test]
fn the_bytes_at_both_ends_of_the_hook() {
    let game = FakeGame::new();
    game.install().unwrap();
    // 0A000020 - (00456700 + 5) = 09BA991B
    assert_eq!(game.main_start(), [0xE9, 0x1B, 0x99, 0xBA, 0x09]);

    let code = game.bytes(BLOCK + 0x20, 0x200);
    assert_eq!(code[..2], [0x60, 0x9C]);
    // popfd, popad and what the game had there before
    let end = [0x9D, 0x61, 0x8B, 0xEC, 0xD9, 0x45, 0x08, 0xE9];
    let place = code.windows(8).position(|bytes| bytes == end).unwrap();
    let after = BLOCK + 0x20 + place as u32 + 12;
    let distance = u32::from_le_bytes(code[place + 8..place + 12].try_into().unwrap());
    assert_eq!(after.wrapping_add(distance), 0x0045_6705);
}

#[test]
fn calls_and_jumps_reach_the_game_from_the_upper_half_of_memory() {
    let places = Places::of(0xE000_0000);
    let (code, _) = assemble(&places, &addresses()).unwrap();
    let mut targets: Vec<u32> =
        Decoder::with_ip(32, &code, u64::from(places.code), DecoderOptions::NONE)
            .iter()
            .filter(|instruction| instruction.op0_kind() == OpKind::NearBranch32)
            .map(|instruction| instruction.near_branch32())
            .filter(|target| *target < places.code)
            .collect();
    targets.sort_unstable();
    // The end of the hooks, two handlers for packets, the six others, then merchants, crafters, traders and salvage, hero skills,
    // missions, the status and messages to the windows
    let expected = [
        0x0045_6705,
        0x0046_0005,
        0x0047_000A,
        0x0050_1000,
        0x0050_1000,
        0x0050_2000,
        0x0050_3000,
        0x0050_4000,
        0x0050_5000,
        0x0050_6000,
        0x0050_7000,
        0x0050_8000,
        0x0050_8000,
        0x0050_8000,
        0x0050_8000,
        0x0050_8000,
        0x0050_9000,
        0x0050_9000,
        0x0050_A000,
        0x0050_B000,
        0x0050_D000,
        0x0050_E000,
        0x0050_F000,
    ];
    assert_eq!(targets, expected);
}
