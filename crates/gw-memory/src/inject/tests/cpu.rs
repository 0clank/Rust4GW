//! Runs the few instructions that the hook uses, on made-up memory.

use iced_x86::{Decoder, DecoderOptions, Instruction, Mnemonic, OpKind, Register};

use super::game::{ADDRESSES, FakeGame};
use crate::Memory;

const CARRY: u32 = 1;
const ZERO: u32 = 1 << 6;
/// Carry, parity, sign and overflow: an instruction that sets flags changes them, so that a missing `popfd` is noticed.
const OTHER_FLAGS: u32 = 0x885;

/// A call to a function of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub function: u32,
    /// The top of the stack at the call: arguments first, then whatever lies behind them.
    pub stack: [u32; 9],
    /// What some functions are called on.
    pub ecx: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cpu {
    /// `eax`, `ecx`, `edx`, `ebx`, `esp`, `ebp`, `esi`, `edi`, as `pushad` counts.
    pub registers: [u32; 8],
    pub flags: u32,
    pub ip: u32,
    /// What `fld` has loaded.
    pub loaded: Vec<u32>,
    pub calls: Vec<Call>,
}

pub const ESP: usize = 4;
pub const EBP: usize = 5;

fn number(register: Register) -> usize {
    assert!(register.is_gpr32(), "{register:?}");
    register.number()
}

impl Cpu {
    /// Runs until `end`. A function of the game returns at once, after it has used the registers and the place of its
    /// arguments as the calling convention allows.
    pub fn run(&mut self, game: &FakeGame, end: u32, mut called: impl FnMut(&Call)) {
        for _ in 0..20_000 {
            if self.ip == end {
                return;
            }
            self.step(&game.memory, &mut called);
        }
        panic!("the hook does not end");
    }

    fn step(&mut self, memory: &dyn Memory, called: &mut dyn FnMut(&Call)) {
        let mut bytes = [0; 15];
        let size = memory.read_some(self.ip, &mut bytes).unwrap();
        let ip = u64::from(self.ip);
        let i = Decoder::with_ip(32, &bytes[..size], ip, DecoderOptions::NONE).decode();
        self.ip = i.next_ip32();
        match i.mnemonic() {
            Mnemonic::Pushad => {
                for value in self.registers {
                    self.push(memory, value);
                }
            }
            Mnemonic::Popad => {
                for register in (0..8).rev() {
                    let value = self.pop(memory);
                    if register != ESP {
                        self.registers[register] = value;
                    }
                }
            }
            Mnemonic::Pushfd => self.push(memory, self.flags),
            Mnemonic::Popfd => self.flags = self.pop(memory),
            Mnemonic::Push => {
                let value = self.get(memory, &i, 0);
                self.push(memory, value);
            }
            Mnemonic::Pop => {
                let value = self.pop(memory);
                self.set(memory, &i, value);
            }
            Mnemonic::Mov | Mnemonic::Movzx => {
                let value = self.get(memory, &i, 1);
                self.set(memory, &i, value);
            }
            Mnemonic::Lea => {
                let value = self.address(&i);
                self.set(memory, &i, value);
            }
            Mnemonic::Test => self.calculate(memory, &i, false, |a, b| a & b),
            Mnemonic::Cmp => {
                let is_below = self.get(memory, &i, 0) < self.get(memory, &i, 1);
                self.calculate(memory, &i, false, u32::wrapping_sub);
                self.flags = self.flags & !CARRY | u32::from(is_below);
            }
            Mnemonic::Xor => self.calculate(memory, &i, true, |a, b| a ^ b),
            Mnemonic::Add => self.calculate(memory, &i, true, u32::wrapping_add),
            Mnemonic::Sub => self.calculate(memory, &i, true, u32::wrapping_sub),
            Mnemonic::And => self.calculate(memory, &i, true, |a, b| a & b),
            Mnemonic::Cld => {}
            Mnemonic::Shl => self.calculate(memory, &i, true, |a, b| a << b),
            Mnemonic::Inc => {
                let value = self.get(memory, &i, 0).wrapping_add(1);
                self.set_flags(value);
                self.set(memory, &i, value);
            }
            Mnemonic::Dec => {
                let value = self.get(memory, &i, 0).wrapping_sub(1);
                self.set_flags(value);
                self.set(memory, &i, value);
            }
            Mnemonic::Ret => self.ip = self.pop(memory),
            Mnemonic::Imul => {
                let value = self
                    .get(memory, &i, 1)
                    .wrapping_mul(self.get(memory, &i, 2));
                self.flags ^= OTHER_FLAGS;
                self.set(memory, &i, value);
            }
            Mnemonic::Je if self.flags & ZERO != 0 => self.ip = i.near_branch32(),
            Mnemonic::Jne if self.flags & ZERO == 0 => self.ip = i.near_branch32(),
            Mnemonic::Jae if self.flags & CARRY == 0 => self.ip = i.near_branch32(),
            Mnemonic::Je | Mnemonic::Jne | Mnemonic::Jae => {}
            Mnemonic::Jmp => self.ip = self.get(memory, &i, 0),
            Mnemonic::Fld => {
                let value = memory.read_u32(self.address(&i)).unwrap();
                self.loaded.push(value);
            }
            Mnemonic::Call => {
                let top = self.registers[ESP];
                let stack = std::array::from_fn(|i| memory.read_u32(top + 4 * i as u32).unwrap());
                let function = self.get(memory, &i, 0);
                let ecx = self.registers[1];
                let call = Call {
                    function,
                    stack,
                    ecx,
                };
                called(&call);
                self.calls.push(call);
                // The function has at least one argument, and may use its place
                memory.write_u32(top, 0xDEAD_0000).unwrap();
                for register in [0, 1, 2] {
                    self.registers[register] = 0xDEAD_0001;
                }
                self.flags ^= OTHER_FLAGS | ZERO;
                // The handler takes no arguments off the stack, so this function has to
                if function == ADDRESSES.action {
                    self.registers[ESP] += 12;
                }
            }
            other => panic!("{other:?} is not known here"),
        }
    }

    fn push(&mut self, memory: &dyn Memory, value: u32) {
        self.registers[ESP] -= 4;
        memory.write_u32(self.registers[ESP], value).unwrap();
    }

    fn pop(&mut self, memory: &dyn Memory) -> u32 {
        let value = memory.read_u32(self.registers[ESP]).unwrap();
        self.registers[ESP] += 4;
        value
    }

    fn address(&self, i: &Instruction) -> u32 {
        let value = |register| match register {
            Register::None => 0,
            register => self.registers[number(register)],
        };
        let index = value(i.memory_index()).wrapping_mul(i.memory_index_scale());
        let base = value(i.memory_base()).wrapping_add(index);
        base.wrapping_add(i.memory_displacement32())
    }

    fn get(&self, memory: &dyn Memory, i: &Instruction, operand: u32) -> u32 {
        match i.op_kind(operand) {
            OpKind::Register if i.op_register(operand).is_gpr16() => {
                self.registers[i.op_register(operand).number()] & 0xFFFF
            }
            OpKind::Register => self.registers[number(i.op_register(operand))],
            OpKind::Memory if i.memory_size().size() == 2 => {
                let mut bytes = [0; 2];
                memory.read(self.address(i), &mut bytes).unwrap();
                u32::from(u16::from_le_bytes(bytes))
            }
            OpKind::Memory => memory.read_u32(self.address(i)).unwrap(),
            OpKind::NearBranch32 => i.near_branch32(),
            _ => i.immediate(operand) as u32,
        }
    }

    /// Writes the first operand.
    fn set(&mut self, memory: &dyn Memory, i: &Instruction, value: u32) {
        match i.op0_kind() {
            OpKind::Register => self.registers[number(i.op0_register())] = value,
            OpKind::Memory if i.memory_size().size() == 2 => {
                let bytes = (value as u16).to_le_bytes();
                memory.write(self.address(i), &bytes).unwrap();
            }
            OpKind::Memory => memory.write_u32(self.address(i), value).unwrap(),
            other => panic!("{other:?}"),
        }
    }

    fn calculate(
        &mut self,
        memory: &dyn Memory,
        i: &Instruction,
        keep: bool,
        operation: fn(u32, u32) -> u32,
    ) {
        let value = operation(self.get(memory, i, 0), self.get(memory, i, 1));
        self.set_flags(value);
        if keep {
            self.set(memory, i, value);
        }
    }

    fn set_flags(&mut self, value: u32) {
        self.flags ^= OTHER_FLAGS;
        self.flags = self.flags & !ZERO | if value == 0 { ZERO } else { 0 };
    }
}
