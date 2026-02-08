const NES_TAG: &[u8; 4] = b"NES\x1a";
const PRG_ROM_PAGE_SIZE: usize = 16384;
const CHR_ROM_PAGE_SIZE: usize = 8192;

#[derive(Debug, PartialEq)]
pub enum Mirroring {
    Vertical,
    Horizontal,
    FourScreen,
}

pub struct Rom {
    pub prg_rom: Vec<u8>,
    pub chr_rom: Vec<u8>,
    pub mapper: u8,
    pub screen_mirroring: Mirroring,
}

impl Rom {
    pub fn new(raw: &Vec<u8>) -> Result<Rom, String> {
        if &raw[0..4] != NES_TAG {
            return Err("File is not in iNES file format".to_string());
        }

        let mapper = (raw[7] & 0b1111_0000) | (raw[6] >> 4);

        let ines_ver = (raw[7] >> 2) & 0b11;
        if ines_ver != 0 {
            return Err("NES2.0 format is not supported".to_string());
        }

        let four_screen = raw[6] & 0b1000 != 0;
        let vertical_mirroring = raw[6] & 0b1 != 0;
        let screen_mirroring = match (four_screen, vertical_mirroring) {
            (true, _) => Mirroring::FourScreen,
            (false, true) => Mirroring::Vertical,
            (false, false) => Mirroring::Horizontal,
        };

        let prg_rom_size = raw[4] as usize * PRG_ROM_PAGE_SIZE;
        let chr_rom_size = raw[5] as usize * CHR_ROM_PAGE_SIZE;

        let skip_trainer = raw[6] & 0b100 != 0;

        let prg_rom_start = 16 + if skip_trainer { 512 } else { 0 };
        let chr_rom_start = prg_rom_start + prg_rom_size;

        Ok(Rom {
            prg_rom: raw[prg_rom_start..(prg_rom_start + prg_rom_size)].to_vec(),
            chr_rom: raw[chr_rom_start..(chr_rom_start + chr_rom_size)].to_vec(),
            mapper: mapper,
            screen_mirroring: screen_mirroring,
        })
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_nes_tag() {
        let test_rom = create_rom(vec![1, 2, 3, 4, 5, 6]);
        let rom = Rom::new(&test_rom).unwrap();
        // Check first 6 bytes match the program data
        assert_eq!(&rom.prg_rom[0..6], &[1, 2, 3, 4, 5, 6]);
        // Check total size is one PRG ROM page
        assert_eq!(rom.prg_rom.len(), PRG_ROM_PAGE_SIZE);
    }

    #[test]
    fn test_invalid_tag() {
        let mut test_rom = create_rom(vec![]);
        test_rom[0] = b'X';
        assert!(Rom::new(&test_rom).is_err());
    }

    #[test]
    fn test_ines2_rejected() {
        let mut test_rom = create_rom(vec![]);
        test_rom[7] = 0b00001000; // iNES 2.0 indicator
        assert!(Rom::new(&test_rom).is_err());
    }

    #[test]
    fn test_horizontal_mirroring() {
        let test_rom = create_rom_with_flags(vec![1], 0b0000_0000);
        let rom = Rom::new(&test_rom).unwrap();
        assert_eq!(rom.screen_mirroring, Mirroring::Horizontal);
    }

    #[test]
    fn test_vertical_mirroring() {
        let test_rom = create_rom_with_flags(vec![1], 0b0000_0001);
        let rom = Rom::new(&test_rom).unwrap();
        assert_eq!(rom.screen_mirroring, Mirroring::Vertical);
    }

    #[test]
    fn test_four_screen_mirroring() {
        let test_rom = create_rom_with_flags(vec![1], 0b0000_1000);
        let rom = Rom::new(&test_rom).unwrap();
        assert_eq!(rom.screen_mirroring, Mirroring::FourScreen);
    }

    #[test]
    fn test_mapper_extraction() {
        let mut test_rom = create_rom(vec![1, 2, 3]);
        test_rom[6] = 0b1111_0000; // lower nibble
        test_rom[7] = 0b1111_0000; // upper nibble (bits 4-7)
        let rom = Rom::new(&test_rom).unwrap();
        // Mapper = (byte7 & 0xF0) | (byte6 >> 4) = 0xF0 | 0x0F = 0xFF
        assert_eq!(rom.mapper, 0xFF);
    }

    #[test]
    fn test_trainer_skipping() {
        let mut test_rom = Vec::with_capacity(16 + 512 + PRG_ROM_PAGE_SIZE);
        // Header
        test_rom.extend_from_slice(b"NES\x1a");
        test_rom.push(1); // 1 PRG ROM page
        test_rom.push(0); // 0 CHR ROM pages
        test_rom.push(0b0000_0100); // trainer present
        test_rom.extend(vec![0; 9]); // rest of header
        // Trainer
        test_rom.extend(vec![0xFF; 512]);
        // PRG ROM
        test_rom.extend(vec![42; PRG_ROM_PAGE_SIZE]);

        let rom = Rom::new(&test_rom).unwrap();
        assert_eq!(rom.prg_rom[0], 42);
    }

    #[test]
    fn test_chr_rom_loading() {
        let mut test_rom = Vec::with_capacity(16 + PRG_ROM_PAGE_SIZE + CHR_ROM_PAGE_SIZE);
        // Header
        test_rom.extend_from_slice(b"NES\x1a");
        test_rom.push(1); // 1 PRG ROM page
        test_rom.push(1); // 1 CHR ROM page
        test_rom.extend(vec![0; 10]); // rest of header
        // PRG ROM
        test_rom.extend(vec![0; PRG_ROM_PAGE_SIZE]);
        // CHR ROM
        test_rom.extend(vec![99; CHR_ROM_PAGE_SIZE]);

        let rom = Rom::new(&test_rom).unwrap();
        assert_eq!(rom.chr_rom.len(), CHR_ROM_PAGE_SIZE);
        assert_eq!(rom.chr_rom[0], 99);
    }

    // Helper functions
    fn create_rom(prg_data: Vec<u8>) -> Vec<u8> {
        create_rom_with_flags(prg_data, 0)
    }

    fn create_rom_with_flags(prg_data: Vec<u8>, flags6: u8) -> Vec<u8> {
        let mut rom = Vec::with_capacity(16 + prg_data.len());
        rom.extend_from_slice(b"NES\x1a");
        rom.push(1); // 1 PRG ROM page
        rom.push(0); // 0 CHR ROM pages
        rom.push(flags6);
        rom.extend(vec![0; 9]); // rest of header

        // Pad PRG data to full page
        rom.extend(&prg_data);
        rom.resize(16 + PRG_ROM_PAGE_SIZE, 0);

        rom
    }
}
