//! The game runs only on Windows. Elsewhere there are no clients, so that everything else can be built and tested.

use std::convert::Infallible;
use std::ops::Range;
use std::path::Path;

use gw_core::Login;

use super::Regions;
use crate::inject::{CodeMemory, Paused};
use crate::{Memory, MemoryError};

/// Only means something next to a game client, and there is none here.
pub fn tick_count() -> u32 {
    0
}

pub fn list() -> Result<Vec<u32>, MemoryError> {
    Ok(Vec::new())
}

pub fn start(_program: &Path, _login: Login) -> Result<u32, MemoryError> {
    Err(MemoryError::Other(
        "the game can only be started on Windows".to_owned(),
    ))
}

pub fn flash(_process: u32) -> Result<(), MemoryError> {
    Err(MemoryError::ProcessClosed)
}

/// An open game client. There is never one on this system.
#[derive(Debug)]
pub struct Process {
    never: Infallible,
}

impl Process {
    pub fn open(_id: u32) -> Result<Self, MemoryError> {
        Err(MemoryError::Other(
            "game clients can only be opened on Windows".to_owned(),
        ))
    }

    pub fn id(&self) -> u32 {
        match self.never {}
    }

    pub fn module_base(&self) -> u32 {
        match self.never {}
    }

    pub fn is_running(&self) -> bool {
        match self.never {}
    }
}

impl Memory for Process {
    fn read_some(&self, _address: u32, _buffer: &mut [u8]) -> Result<usize, MemoryError> {
        match self.never {}
    }

    fn write(&self, _address: u32, _data: &[u8]) -> Result<(), MemoryError> {
        match self.never {}
    }
}

impl Regions for Process {
    fn regions(&self) -> Result<Vec<Range<u32>>, MemoryError> {
        match self.never {}
    }
}

impl CodeMemory for Process {
    fn allocate_code(&self, _size: u32) -> Result<u32, MemoryError> {
        match self.never {}
    }

    fn pause(&self) -> Result<Box<dyn Paused + '_>, MemoryError> {
        match self.never {}
    }

    fn let_run(&self) {
        match self.never {}
    }

    fn flush_code(&self, _address: u32, _size: u32) -> Result<(), MemoryError> {
        match self.never {}
    }
}
