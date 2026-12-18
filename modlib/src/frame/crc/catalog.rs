//! Common public checksum models. Parameter and check data from the
//! [RevEng catalogue](https://reveng.sourceforge.io/crc-catalogue/all.htm).
//!
//! ```
//! use modlib::frame::{Crc,crc::catalog::CRC16_X25};
//! assert_eq!(Crc::new(CRC16_X25).checksum(b"123456789"),0x906e);
//! ```

use super::Algorithm;

const fn model(
    width: u8,
    poly: u64,
    init: u64,
    refin: bool,
    refout: bool,
    xorout: u64,
) -> Algorithm {
    Algorithm {
        width,
        poly,
        init,
        refin,
        refout,
        xorout,
    }
}
/// CRC-8/BLUETOOTH.
pub const CRC8_BLUETOOTH: Algorithm = model(8, 0xa7, 0x00, true, true, 0x00);
/// CRC-8/DARC.
pub const CRC8_DARC: Algorithm = model(8, 0x39, 0x00, true, true, 0x00);
/// CRC-8/DVB-S2.
pub const CRC8_DVBS2: Algorithm = model(8, 0xd5, 0x00, false, false, 0x00);
/// CRC-8/MAXIM-DOW.
pub const CRC8_MAXIMDOW: Algorithm = model(8, 0x31, 0x00, true, true, 0x00);
/// CRC-8/ROHC.
pub const CRC8_ROHC: Algorithm = model(8, 0x07, 0xff, true, true, 0x00);
/// CRC-8/SAE-J1850.
pub const CRC8_SAEJ1850: Algorithm = model(8, 0x1d, 0xff, false, false, 0xff);
/// CRC-8/SMBUS.
pub const CRC8_SMBUS: Algorithm = model(8, 0x07, 0x00, false, false, 0x00);
/// CRC-12/DECT.
pub const CRC12_DECT: Algorithm = model(12, 0x80f, 0x000, false, false, 0x000);
/// CRC-16/ARC.
pub const CRC16_ARC: Algorithm = model(16, 0x8005, 0x0000, true, true, 0x0000);
/// CRC-16/DECT-R.
pub const CRC16_DECTR: Algorithm = model(16, 0x0589, 0x0000, false, false, 0x0001);
/// CRC-16/DECT-X.
pub const CRC16_DECTX: Algorithm = model(16, 0x0589, 0x0000, false, false, 0x0000);
/// CRC-16/GENIBUS.
pub const CRC16_GENIBUS: Algorithm = model(16, 0x1021, 0xffff, false, false, 0xffff);
/// CRC-16/IBM-3740.
pub const CRC16_IBM3740: Algorithm = model(16, 0x1021, 0xffff, false, false, 0x0000);
/// CRC-16/IBM-SDLC.
pub const CRC16_IBMSDLC: Algorithm = model(16, 0x1021, 0xffff, true, true, 0xffff);
/// CRC-16/KERMIT.
pub const CRC16_KERMIT: Algorithm = model(16, 0x1021, 0x0000, true, true, 0x0000);
/// CRC-16/M17.
pub const CRC16_M17: Algorithm = model(16, 0x5935, 0xffff, false, false, 0x0000);
/// CRC-16/MODBUS.
pub const CRC16_MODBUS: Algorithm = model(16, 0x8005, 0xffff, true, true, 0x0000);
/// CRC-16/USB.
pub const CRC16_USB: Algorithm = model(16, 0x8005, 0xffff, true, true, 0xffff);
/// CRC-16/XMODEM.
pub const CRC16_XMODEM: Algorithm = model(16, 0x1021, 0x0000, false, false, 0x0000);
/// CRC-24/BLE.
pub const CRC24_BLE: Algorithm = model(24, 0x00065b, 0x555555, true, true, 0x000000);
/// CRC-24/OPENPGP.
pub const CRC24_OPENPGP: Algorithm = model(24, 0x864cfb, 0xb704ce, false, false, 0x000000);
/// CRC-32/ISCSI.
pub const CRC32_ISCSI: Algorithm = model(32, 0x1edc6f41, 0xffffffff, true, true, 0xffffffff);
/// CRC-32/ISO-HDLC.
pub const CRC32_ISOHDLC: Algorithm = model(32, 0x04c11db7, 0xffffffff, true, true, 0xffffffff);
/// CRC-32/MPEG-2.
pub const CRC32_MPEG2: Algorithm = model(32, 0x04c11db7, 0xffffffff, false, false, 0x00000000);
/// CRC-64/ECMA-182.
pub const CRC64_ECMA182: Algorithm = model(
    64,
    0x42f0e1eba9ea3693,
    0x0000000000000000,
    false,
    false,
    0x0000000000000000,
);
/// CRC-64/XZ.
pub const CRC64_XZ: Algorithm = model(
    64,
    0x42f0e1eba9ea3693,
    0xffffffffffffffff,
    true,
    true,
    0xffffffffffffffff,
);

/// HDLC FCS-16.
pub const CRC16_X25: Algorithm = CRC16_IBMSDLC;
/// CCITT-FALSE.
pub const CRC16_CCITT_FALSE: Algorithm = CRC16_IBM3740;
/// Mode S plain parity. Does not remove any address overlay.
pub const CRC24_MODE_S: Algorithm = model(24, 0xfff409, 0, false, false, 0);
/// Standard reflected CRC-32.
pub const CRC32: Algorithm = CRC32_ISOHDLC;
/// Castagnoli CRC-32.
pub const CRC32C: Algorithm = CRC32_ISCSI;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Crc;
    #[test]
    fn named_models() {
        assert_eq!(Crc::new(CRC8_BLUETOOTH).checksum(b"123456789"), 0x26);
        assert_eq!(Crc::new(CRC8_DARC).checksum(b"123456789"), 0x15);
        assert_eq!(Crc::new(CRC8_DVBS2).checksum(b"123456789"), 0xbc);
        assert_eq!(Crc::new(CRC8_MAXIMDOW).checksum(b"123456789"), 0xa1);
        assert_eq!(Crc::new(CRC8_ROHC).checksum(b"123456789"), 0xd0);
        assert_eq!(Crc::new(CRC8_SAEJ1850).checksum(b"123456789"), 0x4b);
        assert_eq!(Crc::new(CRC8_SMBUS).checksum(b"123456789"), 0xf4);
        assert_eq!(Crc::new(CRC12_DECT).checksum(b"123456789"), 0xf5b);
        assert_eq!(Crc::new(CRC16_ARC).checksum(b"123456789"), 0xbb3d);
        assert_eq!(Crc::new(CRC16_DECTR).checksum(b"123456789"), 0x007e);
        assert_eq!(Crc::new(CRC16_DECTX).checksum(b"123456789"), 0x007f);
        assert_eq!(Crc::new(CRC16_GENIBUS).checksum(b"123456789"), 0xd64e);
        assert_eq!(Crc::new(CRC16_IBM3740).checksum(b"123456789"), 0x29b1);
        assert_eq!(Crc::new(CRC16_IBMSDLC).checksum(b"123456789"), 0x906e);
        assert_eq!(Crc::new(CRC16_KERMIT).checksum(b"123456789"), 0x2189);
        assert_eq!(Crc::new(CRC16_M17).checksum(b"123456789"), 0x772b);
        assert_eq!(Crc::new(CRC16_MODBUS).checksum(b"123456789"), 0x4b37);
        assert_eq!(Crc::new(CRC16_USB).checksum(b"123456789"), 0xb4c8);
        assert_eq!(Crc::new(CRC16_XMODEM).checksum(b"123456789"), 0x31c3);
        assert_eq!(Crc::new(CRC24_BLE).checksum(b"123456789"), 0xc25a56);
        assert_eq!(Crc::new(CRC24_OPENPGP).checksum(b"123456789"), 0x21cf02);
        assert_eq!(Crc::new(CRC32_ISCSI).checksum(b"123456789"), 0xe3069283);
        assert_eq!(Crc::new(CRC32_ISOHDLC).checksum(b"123456789"), 0xcbf43926);
        assert_eq!(Crc::new(CRC32_MPEG2).checksum(b"123456789"), 0x0376e6e7);
        assert_eq!(
            Crc::new(CRC64_ECMA182).checksum(b"123456789"),
            0x6c40df5f0b497347
        );
        assert_eq!(
            Crc::new(CRC64_XZ).checksum(b"123456789"),
            0x995dc9bbdf1939fa
        );
    }
}
