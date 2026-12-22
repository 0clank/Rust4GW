//! The code that runs in the game: the hook in its main loop, and one handler for each way to give a command.
//!
//! The original has more handlers. These are the ones that the variants of [`gw_core::Command`] need: in the original most
//! commands are packets that go through `CommandPacketSend`.

use iced_x86::code_asm::{CodeAssembler, CodeLabel, dword_ptr, eax, ebx, ecx, edx, esp, ptr};
use iced_x86::{BlockEncoderOptions, IcedError};

use super::{HookAddresses, ORIGINAL, SLOTS};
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
}

/// The address of each handler, the first value of a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Handlers {
    pub packet_send: u32,
    pub send_chat: u32,
    pub use_skill: u32,
    pub change_target: u32,
    pub move_to: u32,
}

/// Makes the code for exactly these places. The hook begins with its first byte.
pub(super) fn assemble(
    places: &Places,
    game: &HookAddresses,
) -> Result<(Vec<u8>, Handlers), MemoryError> {
    build(places, game)
        .map_err(|error| MemoryError::Other(format!("could not make the code: {error}")))
}

fn build(places: &Places, game: &HookAddresses) -> Result<(Vec<u8>, Handlers), IcedError> {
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
    let mut change_target = a.create_label();
    a.set_label(&mut change_target)?;
    call_change_target(&mut a, game, command_return)?;
    let mut move_to = a.create_label();
    a.set_label(&mut move_to)?;
    call_move(&mut a, game, command_return)?;

    let code = a.assemble_options(
        u64::from(places.code),
        BlockEncoderOptions::RETURN_NEW_INSTRUCTION_OFFSETS,
    )?;
    let handlers = Handlers {
        packet_send: code.label_ip(&packet_send)? as u32,
        send_chat: code.label_ip(&send_chat)? as u32,
        use_skill: code.label_ip(&use_skill)? as u32,
        change_target: code.label_ip(&change_target)? as u32,
        move_to: code.label_ip(&move_to)? as u32,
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
    game: &HookAddresses,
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
// game leave their arguments on it, so each handler takes them off again.

/// Slot: `+4` size, `+8` the packet.
// GWA2_Assembly.au3: AssemblerCreateCommands, CommandPacketSend
fn send_packet(
    a: &mut CodeAssembler,
    game: &HookAddresses,
    end: CodeLabel,
) -> Result<(), IcedError> {
    a.lea(edx, ptr(eax + 8))?;
    a.push(edx)?;
    a.mov(ebx, dword_ptr(eax + 4))?;
    a.push(ebx)?;
    push_connection_and_send(a, game, end)
}

/// Slot: `+4` the packet, which reaches 32 bytes into the next slot.
// GWA2_Assembly.au3: AssemblerCreateCommands, CommandSendChat
fn send_chat_packet(
    a: &mut CodeAssembler,
    game: &HookAddresses,
    end: CodeLabel,
) -> Result<(), IcedError> {
    a.lea(edx, ptr(eax + 4))?;
    a.push(edx)?;
    a.mov(ebx, CHAT_PACKET_SIZE)?;
    a.push(ebx)?;
    push_connection_and_send(a, game, end)
}

fn push_connection_and_send(
    a: &mut CodeAssembler,
    game: &HookAddresses,
    end: CodeLabel,
) -> Result<(), IcedError> {
    a.mov(eax, dword_ptr(game.packet_location))?;
    a.push(eax)?;
    a.call(u64::from(game.packet_send))?;
    a.pop(eax)?;
    a.pop(ebx)?;
    a.pop(edx)?;
    a.jmp(end)
}

/// Slot: `+4` agent of the player, `+8` slot of the skill from 0, `+0xC` target, `+0x10` whether to call the target.
// GWA2_Assembly.au3: AssemblerCreateSkillCommands, CommandUseSkill
fn call_use_skill(
    a: &mut CodeAssembler,
    game: &HookAddresses,
    end: CodeLabel,
) -> Result<(), IcedError> {
    a.mov(ecx, dword_ptr(eax + 0x10))?;
    a.push(ecx)?;
    a.mov(ebx, dword_ptr(eax + 0xC))?;
    a.push(ebx)?;
    a.mov(edx, dword_ptr(eax + 8))?;
    a.push(edx)?;
    a.mov(ecx, dword_ptr(eax + 4))?;
    a.push(ecx)?;
    a.call(u64::from(game.use_skill))?;
    a.add(esp, 0x10)?;
    a.jmp(end)
}

/// Slot: `+4` target.
// GWA2_Assembly.au3: AssemblerCreateAgentCommands, CommandChangeTarget
fn call_change_target(
    a: &mut CodeAssembler,
    game: &HookAddresses,
    end: CodeLabel,
) -> Result<(), IcedError> {
    a.xor(edx, edx)?;
    a.push(edx)?;
    a.mov(eax, dword_ptr(eax + 4))?;
    a.push(eax)?;
    a.call(u64::from(game.change_target))?;
    a.add(esp, 8)?;
    a.jmp(end)
}

/// Slot: `+4` x, `+8` y, `+0xC` 0. The function gets the address of these three.
// GWA2_Assembly.au3: AssemblerCreateMapCommands, CommandMove
fn call_move(a: &mut CodeAssembler, game: &HookAddresses, end: CodeLabel) -> Result<(), IcedError> {
    a.lea(eax, ptr(eax + 4))?;
    a.push(eax)?;
    a.call(u64::from(game.move_to))?;
    a.pop(eax)?;
    a.jmp(end)
}
