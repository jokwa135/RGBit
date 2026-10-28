//! SMBus/I2C access, modelled on Linux i2c_smbus_xfer (as OpenRGB does).

pub mod nvapi;
pub mod pawnio;

use anyhow::{bail, Result};

pub const READ: u8 = 1;
pub const WRITE: u8 = 0;

pub const BYTE: u8 = 1;
pub const BYTE_DATA: u8 = 2;
pub const WORD_DATA: u8 = 3;
pub const BLOCK_DATA: u8 = 5;

/// Same layout as the C `union i2c_smbus_data`: byte / word / block[34] (block[0] = length).
pub type SmbusData = [u8; 34];

pub trait SmBus: Send {
    fn name(&self) -> String;
    fn xfer(&mut self, addr: u8, rw: u8, cmd: u8, size: u8, data: &mut SmbusData) -> Result<()>;

    fn read_byte(&mut self, addr: u8) -> Result<u8> {
        let mut d = [0u8; 34];
        self.xfer(addr, READ, 0, BYTE, &mut d)?;
        Ok(d[0])
    }
    fn read_byte_data(&mut self, addr: u8, cmd: u8) -> Result<u8> {
        let mut d = [0u8; 34];
        self.xfer(addr, READ, cmd, BYTE_DATA, &mut d)?;
        Ok(d[0])
    }
    fn write_byte_data(&mut self, addr: u8, cmd: u8, val: u8) -> Result<()> {
        let mut d = [0u8; 34];
        d[0] = val;
        self.xfer(addr, WRITE, cmd, BYTE_DATA, &mut d)
    }
    fn write_word_data(&mut self, addr: u8, cmd: u8, val: u16) -> Result<()> {
        let mut d = [0u8; 34];
        d[..2].copy_from_slice(&val.to_le_bytes());
        self.xfer(addr, WRITE, cmd, WORD_DATA, &mut d)
    }
    fn write_block_data(&mut self, addr: u8, cmd: u8, vals: &[u8]) -> Result<()> {
        if vals.len() > 32 {
            bail!("block too long");
        }
        let mut d = [0u8; 34];
        d[0] = vals.len() as u8;
        d[1..1 + vals.len()].copy_from_slice(vals);
        self.xfer(addr, WRITE, cmd, BLOCK_DATA, &mut d)
    }
}
