//! The code that runs in the game: the hook in its main loop, and one handler for each way to give a command.
//!
//! The original has more handlers. These are the ones that the variants of [`gw_core::Command`] need: in the original most
//! commands are packets that go through `CommandPacketSend`.

use iced_x86::code_asm::{CodeAssembler, CodeLabel, dword_ptr, eax, ebx, ecx, edx, esp, ptr};
use iced_x86::{BlockEncoderOptions, IcedError};

use super::{
    CODE, HookAddresses, ORIGINAL, QUEUE, QUEUE_COUNTER, QUOTE_ITEM, QUOTE_NUMBER, QUOTE_PRICE,
    SAVED_INDEX, SLOTS, STOP_DRAWING, TradeAddresses, drawing, trade,
};
use crate::MemoryError;

// GWA2.au3: SendChat with GWA2_Assembly.au3: CommandSendChat
const CHAT_PACKET_SIZE: u32 = 0x11C;

/// Where the hook keeps its values. Fixed places in the block of the caller.
#[derive(Clone, Copy, Debug)]
pub(super) struct Places {
    /// Where the code will lie. The hook is at its begin.
    pub code: u32,
    /// Number of the slot whose command runs.
    pub saved_index: u32,
    /// Number of the slot that the game looks at next.
    pub queue_counter: u32,
    pub queue: u32,
    /// The last answer of a trader, see [`gw_core::Quote`].
    pub quote_number: u32,
    pub quote_item: u32,
    pub quote_price: u32,
    /// 1: the game does not draw.
    pub stop_drawing: u32,
}

impl Places {
    pub fn of(block: u32) -> Self {
        Self {
            code: block + CODE,
            saved_index: block + SAVED_INDEX,
            queue_counter: block + QUEUE_COUNTER,
            queue: block + QUEUE,
            quote_number: block + QUOTE_NUMBER,
            quote_item: block + QUOTE_ITEM,
            quote_price: block + QUOTE_PRICE,
            stop_drawing: block + STOP_DRAWING,
        }
    }
}

/// The address of each handler, the first value of a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Handlers {
    pub packet_send: u32,
    pub send_chat: u32,
    pub use_skill: u32,
    pub use_hero_skill: u32,
    pub change_target: u32,
    pub move_to: u32,
    pub action: u32,
    pub increase_attribute: u32,
    pub decrease_attribute: u32,
    pub enter_mission: u32,
    pub player_status: u32,
    pub ui_message: u32,
    pub trade: trade::Handlers,
    /// Not a handler: the hook of the drawing leads here.
    pub drawing: u32,
    /// Not a handler: each one ends by a jump to this.
    pub end: u32,
}

/// What the code needs of the game. Without the address of its function, a handler does nothing: no command goes there, see
/// [`HookAddresses::check`].
struct Game<'a> {
    base_pointer: u32,
    agent_base: u32,
    max_agents: u32,
    environment: u32,
    main_return: u32,
    packets: Option<Packets>,
    use_skill: Option<u32>,
    use_hero_skill: Option<u32>,
    change_target: Option<u32>,
    move_to: Option<u32>,
    action: Option<Action>,
    increase_attribute: Option<u32>,
    decrease_attribute: Option<u32>,
    enter_mission: Option<u32>,
    player_status: Option<u32>,
    ui_message: Option<u32>,
    trade: &'a TradeAddresses,
    drawing_return: Option<u32>,
}

#[derive(Clone, Copy)]
struct Packets {
    send: u32,
    location: u32,
}

#[derive(Clone, Copy)]
struct Action {
    function: u32,
    base: u32,
}

/// Makes the code for exactly these places. The hook begins with its first byte.
pub(super) fn assemble(
    places: &Places,
    addresses: &HookAddresses,
) -> Result<(Vec<u8>, Handlers), MemoryError> {
    let packets = || {
        Some(Packets {
            send: addresses.packet_send.get().ok()?,
            location: addresses.packet_location.get().ok()?,
        })
    };
    let action = || {
        Some(Action {
            function: addresses.action.get().ok()?,
            base: addresses.action_base.get().ok()?,
        })
    };
    let game = Game {
        base_pointer: addresses.base_pointer,
        agent_base: addresses.agent_base,
        max_agents: addresses.max_agents,
        environment: addresses.environment.get()?,
        main_return: addresses.main_return.get()?,
        packets: packets(),
        use_skill: addresses.use_skill.get().ok(),
        use_hero_skill: addresses.use_hero_skill.get().ok(),
        change_target: addresses.change_target.get().ok(),
        move_to: addresses.move_to.get().ok(),
        action: action(),
        increase_attribute: addresses.increase_attribute.get().ok(),
        decrease_attribute: addresses.decrease_attribute.get().ok(),
        enter_mission: addresses.enter_mission.get().ok(),
        player_status: addresses.player_status.get().ok(),
        ui_message: addresses.dialogs.ui_message.get().ok(),
        trade: &addresses.trade,
        drawing_return: addresses.drawing_return.get().ok(),
    };
    build(places, &game)
        .map_err(|error| MemoryError::Other(format!("could not make the code: {error}")))
}

fn build(places: &Places, game: &Game) -> Result<(Vec<u8>, Handlers), IcedError> {
    let mut a = CodeAssembler::new(32)?;
    let mut command_return = a.create_label();
    main_loop(&mut a, places, game, &mut command_return)?;

    let mut packet_send = a.create_label();
    a.set_label(&mut packet_send)?;
    send_packet(&mut a, game, command_return)?;
    let mut send_chat = a.create_label();
    a.set_label(&mut send_chat)?;
    send_chat_packet(&mut a, game, command_return)?;
    let mut use_skill = a.create_label();
    a.set_label(&mut use_skill)?;
    call_use_skill(&mut a, game, command_return)?;
    let mut use_hero_skill = a.create_label();
    a.set_label(&mut use_hero_skill)?;
    call_use_hero_skill(&mut a, game, command_return)?;
    let mut change_target = a.create_label();
    a.set_label(&mut change_target)?;
    call_change_target(&mut a, game, command_return)?;
    let mut move_to = a.create_label();
    a.set_label(&mut move_to)?;
    call_move(&mut a, game, command_return)?;
    let mut action = a.create_label();
    a.set_label(&mut action)?;
    call_action(&mut a, game, command_return)?;
    let mut increase_attribute = a.create_label();
    a.set_label(&mut increase_attribute)?;
    call_change_attribute(&mut a, game.increase_attribute, command_return)?;
    let mut decrease_attribute = a.create_label();
    a.set_label(&mut decrease_attribute)?;
    call_change_attribute(&mut a, game.decrease_attribute, command_return)?;
    let mut enter_mission = a.create_label();
    a.set_label(&mut enter_mission)?;
    call_enter_mission(&mut a, game, command_return)?;
    let mut player_status = a.create_label();
    a.set_label(&mut player_status)?;
    call_player_status(&mut a, game, command_return)?;
    let mut ui_message = a.create_label();
    a.set_label(&mut ui_message)?;
    call_ui_message(&mut a, game, command_return)?;
    let trade = trade::assemble(&mut a, places, game.trade, command_return)?;
    let mut drawing = a.create_label();
    a.set_label(&mut drawing)?;
    drawing::assemble(&mut a, places, game.drawing_return, command_return)?;

    let code = a.assemble_options(
        u64::from(places.code),
        BlockEncoderOptions::RETURN_NEW_INSTRUCTION_OFFSETS,
    )?;
    let [
        sell,
        buy,
        ask_to_buy,
        ask_to_sell,
        buy_from_trader,
        sell_to_trader,
        salvage,
        craft,
        trader,
    ] = trade;
    let trade = trade::Handlers {
        sell: code.label_ip(&sell)? as u32,
        buy: code.label_ip(&buy)? as u32,
        ask_to_buy: code.label_ip(&ask_to_buy)? as u32,
        ask_to_sell: code.label_ip(&ask_to_sell)? as u32,
        buy_from_trader: code.label_ip(&buy_from_trader)? as u32,
        sell_to_trader: code.label_ip(&sell_to_trader)? as u32,
        salvage: code.label_ip(&salvage)? as u32,
        craft: code.label_ip(&craft)? as u32,
        trader: code.label_ip(&trader)? as u32,
    };
    let handlers = Handlers {
        packet_send: code.label_ip(&packet_send)? as u32,
        send_chat: code.label_ip(&send_chat)? as u32,
        use_skill: code.label_ip(&use_skill)? as u32,
        use_hero_skill: code.label_ip(&use_hero_skill)? as u32,
        change_target: code.label_ip(&change_target)? as u32,
        move_to: code.label_ip(&move_to)? as u32,
        action: code.label_ip(&action)? as u32,
        increase_attribute: code.label_ip(&increase_attribute)? as u32,
        decrease_attribute: code.label_ip(&decrease_attribute)? as u32,
        enter_mission: code.label_ip(&enter_mission)? as u32,
        player_status: code.label_ip(&player_status)? as u32,
        ui_message: code.label_ip(&ui_message)? as u32,
        trade,
        drawing: code.label_ip(&drawing)? as u32,
        end: code.label_ip(&command_return)? as u32,
    };
    Ok((code.inner.code_buffer, handlers))
}

/// Runs one command in each round of the main loop of the game, if there is one.
///
/// At `handle_case` a command is thrown away without running it: when the map ID is 0, or when the map has one of the
/// flags `0x40001`.
// GWA2_Assembly.au3: AssemblerCreateMain
fn main_loop(
    a: &mut CodeAssembler,
    places: &Places,
    game: &Game,
    command_return: &mut CodeLabel,
) -> Result<(), IcedError> {
    let mut handle_case = a.create_label();
    let mut skip_reset = a.create_label();
    let mut regular_flow = a.create_label();
    let mut main_skip_reset = a.create_label();
    let mut main_exit = a.create_label();

    a.pushad()?;
    a.pushfd()?;

    a.mov(eax, dword_ptr(game.base_pointer))?;
    a.test(eax, eax)?;
    a.jz(regular_flow)?;
    a.mov(eax, dword_ptr(eax))?;
    a.test(eax, eax)?;
    a.jz(regular_flow)?;
    a.mov(eax, dword_ptr(eax + 0x18))?;
    a.test(eax, eax)?;
    a.jz(regular_flow)?;
    a.mov(eax, dword_ptr(eax + 0x44))?;
    a.test(eax, eax)?;
    a.jz(regular_flow)?;
    a.mov(ebx, dword_ptr(eax + 0x19C))?;
    a.test(ebx, ebx)?;
    a.jz(regular_flow)?;
    a.mov(eax, dword_ptr(eax + 0x198))?;
    a.cmp(eax, 0)?;
    a.je(handle_case)?;
    a.mov(ebx, eax)?;
    a.imul_3(ebx, ebx, 0x7C)?;
    a.add(ebx, dword_ptr(game.environment))?;
    a.test(ebx, ebx)?;
    a.jz(regular_flow)?;
    a.mov(ebx, dword_ptr(ebx + 0x10))?;
    a.test(ebx, 0x40001)?;
    a.jz(regular_flow)?;

    a.set_label(&mut handle_case)?;
    a.mov(eax, dword_ptr(places.queue_counter))?;
    a.mov(ecx, eax)?;
    a.shl(eax, 8)?;
    a.add(eax, places.queue)?;
    a.mov(ebx, dword_ptr(eax))?;
    a.test(ebx, ebx)?;
    a.jz(main_exit)?;
    a.mov(dword_ptr(eax), 0)?;
    a.mov(eax, ecx)?;
    a.inc(eax)?;
    a.cmp(eax, SLOTS)?;
    a.jnz(skip_reset)?;
    a.xor(eax, eax)?;
    a.set_label(&mut skip_reset)?;
    a.mov(dword_ptr(places.queue_counter), eax)?;
    a.jmp(main_exit)?;

    a.set_label(&mut regular_flow)?;
    a.mov(eax, dword_ptr(places.queue_counter))?;
    a.mov(ecx, eax)?;
    a.shl(eax, 8)?;
    a.add(eax, places.queue)?;
    a.mov(ebx, dword_ptr(eax))?;
    a.test(ebx, ebx)?;
    a.jz(main_exit)?;
    a.mov(dword_ptr(places.saved_index), ecx)?;
    a.mov(dword_ptr(eax), 0)?;
    a.jmp(ebx)?;

    a.set_label(command_return)?;
    a.mov(ecx, dword_ptr(places.saved_index))?;
    a.mov(edx, dword_ptr(places.queue_counter))?;
    a.cmp(edx, ecx)?;
    a.jnz(main_exit)?;
    a.mov(eax, ecx)?;
    a.inc(eax)?;
    a.cmp(eax, SLOTS)?;
    a.jnz(main_skip_reset)?;
    a.xor(eax, eax)?;
    a.set_label(&mut main_skip_reset)?;
    a.mov(dword_ptr(places.queue_counter), eax)?;

    a.set_label(&mut main_exit)?;
    a.popfd()?;
    a.popad()?;
    // `mov ebp,esp` and `fld dword[ebp+8]`, which the jump to the hook has replaced
    a.db(&ORIGINAL)?;
    a.jmp(u64::from(game.main_return))
}

// In the handlers `eax` is the address of the slot. They may change every register, but not the stack: the functions of the
// game leave their arguments on it, so each handler takes them off again. Only `call_action` calls one that does it itself.

/// Slot: `+4` size, `+8` the packet.
// GWA2_Assembly.au3: AssemblerCreateCommands, CommandPacketSend
fn send_packet(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(packets) = game.packets else {
        return a.jmp(end);
    };
    a.lea(edx, ptr(eax + 8))?;
    a.push(edx)?;
    a.mov(ebx, dword_ptr(eax + 4))?;
    a.push(ebx)?;
    push_connection_and_send(a, packets, end)
}

/// Slot: `+4` the packet, which reaches 32 bytes into the next slot.
// GWA2_Assembly.au3: AssemblerCreateCommands, CommandSendChat
fn send_chat_packet(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(packets) = game.packets else {
        return a.jmp(end);
    };
    a.lea(edx, ptr(eax + 4))?;
    a.push(edx)?;
    a.mov(ebx, CHAT_PACKET_SIZE)?;
    a.push(ebx)?;
    push_connection_and_send(a, packets, end)
}

fn push_connection_and_send(
    a: &mut CodeAssembler,
    packets: Packets,
    end: CodeLabel,
) -> Result<(), IcedError> {
    a.mov(eax, dword_ptr(packets.location))?;
    a.push(eax)?;
    a.call(u64::from(packets.send))?;
    a.pop(eax)?;
    a.pop(ebx)?;
    a.pop(edx)?;
    a.jmp(end)
}

/// Slot: `+4` agent of the player, `+8` slot of the skill from 0, `+0xC` target, `+0x10` whether to call the target.
// GWA2_Assembly.au3: AssemblerCreateSkillCommands, CommandUseSkill
fn call_use_skill(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(use_skill) = game.use_skill else {
        return a.jmp(end);
    };
    a.mov(ecx, dword_ptr(eax + 0x10))?;
    a.push(ecx)?;
    a.mov(ebx, dword_ptr(eax + 0xC))?;
    a.push(ebx)?;
    a.mov(edx, dword_ptr(eax + 8))?;
    a.push(edx)?;
    a.mov(ecx, dword_ptr(eax + 4))?;
    a.push(ecx)?;
    a.call(u64::from(use_skill))?;
    a.add(esp, 0x10)?;
    a.jmp(end)
}

/// Slot: `+4` agent of the hero, `+8` target, `+0xC` slot of the skill from 0.
// GWA2_Assembly.au3: AssemblerCreateSkillCommands, CommandUseHeroSkill
fn call_use_hero_skill(
    a: &mut CodeAssembler,
    game: &Game,
    end: CodeLabel,
) -> Result<(), IcedError> {
    let Some(use_hero_skill) = game.use_hero_skill else {
        return a.jmp(end);
    };
    for offset in [8, 0xC, 4] {
        a.mov(ecx, dword_ptr(eax + offset))?;
        a.push(ecx)?;
    }
    a.call(u64::from(use_hero_skill))?;
    a.add(esp, 0xC)?;
    a.jmp(end)
}

/// Slot: `+4` target. The game closes itself if there is no such agent. Only here nobody can go between looking and choosing,
/// so without an agent nothing is called. The original does not look.
// GWA2_Assembly.au3: AssemblerCreateAgentCommands, CommandChangeTarget. GWA2.au3: GetAgentPtr, GetMaxAgents
fn call_change_target(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(change_target) = game.change_target else {
        return a.jmp(end);
    };
    let mut choose = a.create_label();
    a.mov(eax, dword_ptr(eax + 4))?;
    // No target at all is fine
    a.test(eax, eax)?;
    a.jz(choose)?;
    a.cmp(eax, dword_ptr(game.max_agents))?;
    a.jae(end)?;
    a.mov(edx, dword_ptr(game.agent_base))?;
    a.test(edx, edx)?;
    a.jz(end)?;
    a.cmp(dword_ptr(edx + eax * 4), 0)?;
    a.jz(end)?;
    a.set_label(&mut choose)?;
    a.xor(edx, edx)?;
    a.push(edx)?;
    a.push(eax)?;
    a.call(u64::from(change_target))?;
    a.add(esp, 8)?;
    a.jmp(end)
}

/// Slot: `+4` x, `+8` y, `+0xC` 0. The function gets the address of these three.
// GWA2_Assembly.au3: AssemblerCreateMapCommands, CommandMove
fn call_move(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(move_to) = game.move_to else {
        return a.jmp(end);
    };
    a.lea(eax, ptr(eax + 4))?;
    a.push(eax)?;
    a.call(u64::from(move_to))?;
    a.pop(eax)?;
    a.jmp(end)
}

/// Slot: `+4` action, `+8` whether it begins or ends, `+0xC` type. The function takes its three arguments off the stack itself.
// GWA2_Assembly.au3: AssemblerCreateCommands, CommandAction
fn call_action(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(action) = game.action else {
        return a.jmp(end);
    };
    let mut type_2 = a.create_label();
    let mut common = a.create_label();
    a.mov(ecx, dword_ptr(action.base))?;
    a.cmp(dword_ptr(eax + 0xC), 0)?;
    a.jnz(type_2)?;
    a.mov(ecx, dword_ptr(ecx + 0xC))?;
    a.jmp(common)?;
    a.set_label(&mut type_2)?;
    a.mov(ecx, dword_ptr(ecx + 4))?;
    a.set_label(&mut common)?;
    a.add(ecx, 0xA8)?;
    a.push(0)?;
    a.add(eax, 4)?;
    a.push(eax)?;
    a.push(dword_ptr(eax + 4))?;
    a.mov(edx, 0)?;
    a.call(u64::from(action.function))?;
    a.jmp(end)
}

/// Slot: `+4` attribute, `+8` agent.
// GWA2_Assembly.au3: AssemblerCreateAttributeCommands
fn call_change_attribute(
    a: &mut CodeAssembler,
    function: Option<u32>,
    end: CodeLabel,
) -> Result<(), IcedError> {
    let Some(function) = function else {
        return a.jmp(end);
    };
    a.mov(edx, dword_ptr(eax + 4))?;
    a.push(edx)?;
    a.mov(ecx, dword_ptr(eax + 8))?;
    a.push(ecx)?;
    a.call(u64::from(function))?;
    a.add(esp, 8)?;
    a.jmp(end)
}

/// Slot: `+4` a number that is always 0, see [`super::Entry::new`].
// GWA2_Assembly.au3: AssemblerCreateUICommands, CommandEnterMission
fn call_enter_mission(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(enter_mission) = game.enter_mission else {
        return a.jmp(end);
    };
    a.push(dword_ptr(eax + 4))?;
    a.call(u64::from(enter_mission))?;
    a.add(esp, 4)?;
    a.jmp(end)
}

/// Slot: `+4` the status.
// GWA2_Assembly.au3: AssemblerCreateFriendCommands, CommandPlayerStatus
fn call_player_status(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(player_status) = game.player_status else {
        return a.jmp(end);
    };
    a.mov(eax, dword_ptr(eax + 4))?;
    a.push(eax)?;
    a.call(u64::from(player_status))?;
    a.pop(eax)?;
    a.jmp(end)
}

/// Slot: `+4` the message, `+8` what belongs to it. The function gets the address of that.
// GWA2_Assembly.au3: AssemblerCreateUICommands, CommandUIMsg
fn call_ui_message(a: &mut CodeAssembler, game: &Game, end: CodeLabel) -> Result<(), IcedError> {
    let Some(ui_message) = game.ui_message else {
        return a.jmp(end);
    };
    a.push(0)?;
    a.mov(edx, eax)?;
    a.add(edx, 8)?;
    a.push(edx)?;
    a.push(dword_ptr(eax + 4))?;
    a.call(u64::from(ui_message))?;
    a.add(esp, 0xC)?;
    a.jmp(end)
}
