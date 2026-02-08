use crate::addressing::AddressingMode;
use crate::instruction::INSTRUCTION_SET;
use crate::bus::Bus;
use crate::rom::Rom;

pub struct CPU {
    pub register_a: u8,
    pub register_x: u8,
    pub register_y: u8,
    pub status: u8,
    pub program_counter: u16,
    pub stack_pointer: u8,
    pub bus: Bus,
}


pub trait Mem {

    fn mem_read(&self, addr: u16) -> u8;
    fn mem_write(&mut self, addr: u16, data: u8);

    fn mem_read_u16(&mut self, pos: u16) -> u16 {
        (self.mem_read(pos + 1) as u16) << 8 | (self.mem_read(pos) as u16)
    }
    fn mem_write_u16(&mut self, pos: u16, data: u16) {
        self.mem_write(pos, (data as u8) & 0xFF);
        self.mem_write(pos + 1, (data >> 8) as u8);
    }

}

impl Mem for CPU {
    fn mem_read(&self, addr: u16) -> u8 {
        self.bus.mem_read(addr)
    }

    fn mem_write(&mut self, addr: u16, data: u8) {
        self.bus.mem_write(addr, data);
    }
}

const STACK: u16 = 0x0100;
const STACK_RESET: u8 = 0xfd;
pub const PROGRAM_START: u16 = 0x0000;

impl CPU {
    pub fn new(rom: Rom) -> Self {
        CPU {
            register_a: 0,
            register_x: 0,
            register_y: 0,
            status: 0,
            program_counter: 0,
            stack_pointer: STACK_RESET,
            bus: Bus::new(rom),
        }
    }

    pub fn reset(&mut self) {
        self.register_a = 0;
        self.register_x = 0;
        self.register_y = 0;
        self.stack_pointer = STACK_RESET;
        self.status = 0b100100;
        self.program_counter = self.mem_read_u16(0xFFFC);
    }

    pub fn load(&mut self, program: Vec<u8>) {
        for i in 0..(program.len() as u16) {
            self.mem_write(PROGRAM_START + i, program[i as usize]);
        }
        self.mem_write_u16(0xFFFC, PROGRAM_START);
    }

    pub fn load_and_run(&mut self, program: Vec<u8>) {
        self.load(program);
        self.reset();
        self.run();
    }

    fn branch(&mut self, offset: i8) {
        let next_pc = self.program_counter.wrapping_add(1).wrapping_add(offset as u16);
        self.program_counter = next_pc;
    }

    fn push_stack(&mut self, value: u8) {
        self.mem_write(STACK + (self.stack_pointer as u16), value);
        self.stack_pointer = self.stack_pointer.wrapping_sub(1);
    }

    fn pop_stack(&mut self) -> u8 {
        self.stack_pointer = self.stack_pointer.wrapping_add(1);
        self.mem_read(STACK + (self.stack_pointer as u16))
    }

    fn push_stack_u16(&mut self, value: u16) {
        self.push_stack((value >> 8) as u8);
        self.push_stack(value as u8);
    }

    fn pop_stack_u16(&mut self) -> u16 {
        let lo = self.pop_stack();
        let hi = self.pop_stack();
        (hi as u16) << 8 | (lo as u16)
    }

    pub fn adc(&mut self, mode: &AddressingMode) {
        let a = self.register_a;
        let address = mode.resolve(self);
        let m = self.mem_read(address);
        let c_in = if self.status & 0b0000_0001 != 0 { 1 } else { 0 };
    
        let sum = (a as u16) + (m as u16) + (c_in as u16);
        let result = sum as u8;
    
        if sum > 0xFF {
            self.status |= 0b0000_0001; 
        } else {
            self.status &= 0b1111_1110;
        }

        if ((a ^ result) & (m ^ result) & 0x80) != 0 {
            self.status |= 0b0100_0000;
        } else {
            self.status &= 0b1011_1111;
        }
    
        self.register_a = result;
        self.update_zero_and_negative_flags(result);
    }

    pub fn and(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        self.register_a &= value;
        self.update_zero_and_negative_flags(self.register_a);
    }

    pub fn asl(&mut self, mode: &AddressingMode) {
        let (old, write_addr) = match mode {
            AddressingMode::NoneAddressing => {
                (self.register_a, None)
            }
            _ => {
                let addr = mode.resolve(self);
                (self.mem_read(addr), Some(addr))
            }
        };

        let carry = (old & 0x80) != 0;
        let result = old << 1;

        if let Some(addr) = write_addr {
            self.mem_write(addr, result);
        } else {
            self.register_a = result;
        }

        if carry {
            self.status |= 0b0000_0001;
        } else {
            self.status &= 0b1111_1110;
        }

        self.update_zero_and_negative_flags(result);
    }

    pub fn bcc(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;
        if self.status & 0b0000_0001 == 0 {
            self.branch(offset);
        }
    }

    pub fn bcs(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;
        if self.status & 0b0000_0001 != 0 {
            self.branch(offset);
        }
    }

    pub fn beq(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;
        if self.status & 0b0000_0010 != 0 {
            self.branch(offset);
        }
    }

    pub fn bit(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        let result = self.register_a & value;

        if result == 0 {
            self.status |= 0b0000_0010;
        } else {
            self.status &= 0b1111_1101;
        }

        if value & 0b1000_0000 != 0 {
            self.status |= 0b1000_0000;
        } else {
            self.status &= 0b0111_1111;
        }

        if value & 0b0100_0000 != 0 {
            self.status |= 0b0100_0000;
        } else {
            self.status &= 0b1011_1111;
        }
    }

    pub fn bmi(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;

        if self.status & 0b1000_0000 != 0 {
            self.branch(offset);
        }
    }

    pub fn bne(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;

        if self.status & 0b0000_0010 == 0 {
            self.branch(offset);
        }
    }

    pub fn bpl(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;

        if self.status & 0b1000_0000 == 0 {
            self.branch(offset);
        }
    }

    pub fn bvc(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;

        if self.status & 0b0100_0000 == 0 {
            self.branch(offset);
        }
    }

    pub fn bvs(&mut self, _mode: &AddressingMode) {
        let offset = self.mem_read(self.program_counter) as i8;

        if self.status & 0b0100_0000 != 0 {
            self.branch(offset);
        }
    }

    pub fn clc(&mut self) {
        self.status &= 0b1111_1110;
    }

    pub fn cld(&mut self) {
        self.status &= 0b1111_0111;
    }

    pub fn cli(&mut self) {
        self.status &= 0b1111_1011;
    }

    pub fn clv(&mut self) {
        self.status &= 0b1011_1111;
    }

    pub fn cmp(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        let result = self.register_a.wrapping_sub(value);

        if result == 0 {
            self.status |= 0b0000_0010;
        } else {
            self.status &= 0b1111_1101;
        }

        if self.register_a >= value {
            self.status |= 0b0000_0001;
        } else {
            self.status &= 0b1111_1110;
        }

        if result & 0b1000_0000 != 0 {
            self.status |= 0b1000_0000;
        } else {
            self.status &= 0b0111_1111;
        }
    }

    pub fn cpx(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        let result = self.register_x.wrapping_sub(value);

        if result == 0 {
            self.status |= 0b0000_0010;
        } else {
            self.status &= 0b1111_1101;
        }

        if self.register_x >= value {
            self.status |= 0b0000_0001;
        } else {
            self.status &= 0b1111_1110;
        }

        if result & 0b1000_0000 != 0 {
            self.status |= 0b1000_0000;
        } else {
            self.status &= 0b0111_1111;
        }
    }

    pub fn cpy(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        let result = self.register_y.wrapping_sub(value);

        if result == 0 {
            self.status |= 0b0000_0010;
        } else {
            self.status &= 0b1111_1101;
        }

        if self.register_y >= value {
            self.status |= 0b0000_0001;
        } else {
            self.status &= 0b1111_1110;
        }

        if result & 0b1000_0000 != 0 {
            self.status |= 0b1000_0000;
        } else {
            self.status &= 0b0111_1111;
        }
    }

    pub fn dec(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address).wrapping_sub(1);
        self.mem_write(address, value);
        self.update_zero_and_negative_flags(value);
    }

    pub fn dex(&mut self) {
        self.register_x = self.register_x.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_x);
    }

    pub fn dey(&mut self) {
        self.register_y = self.register_y.wrapping_sub(1);
        self.update_zero_and_negative_flags(self.register_y);
    }

    pub fn eor(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        self.register_a ^= value;
        self.update_zero_and_negative_flags(self.register_a);
    }

    pub fn inc(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address).wrapping_add(1);
        self.mem_write(address, value);
        self.update_zero_and_negative_flags(value);
    }

    pub fn inx(&mut self) {
        self.register_x = self.register_x.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_x);
    }

    pub fn iny(&mut self) {
        self.register_y = self.register_y.wrapping_add(1);
        self.update_zero_and_negative_flags(self.register_y);
    }

    pub fn jmp_absolute(&mut self) {
        let address = self.mem_read_u16(self.program_counter);
        self.program_counter = address;
    }

    pub fn jmp_indirect(&mut self) {
        let mem_address = self.mem_read_u16(self.program_counter);
        //6502 bug mode with with page boundary:
        //  if address $3000 contains $40, $30FF contains $80, and $3100 contains $50,
        // the result of JMP ($30FF) will be a transfer of control to $4080 rather than $5080 as you intended
        // i.e. the 6502 took the low byte of the address from $30FF and the high byte from $3000

        let indirect_ref = if mem_address & 0x00FF == 0x00FF {
            let lo = self.mem_read(mem_address);
            let hi = self.mem_read(mem_address & 0xFF00);
            (hi as u16) << 8 | (lo as u16)
        } else {
            self.mem_read_u16(mem_address)
        };

        self.program_counter = indirect_ref;
    }

    pub fn jsr(&mut self) {
        let address = self.mem_read_u16(self.program_counter);
        self.push_stack_u16(self.program_counter + 1);
        self.program_counter = address;
    }

    pub fn lda(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        self.register_a = value;
        self.update_zero_and_negative_flags(self.register_a);
    }

    pub fn ldx(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        self.register_x = value;
        self.update_zero_and_negative_flags(self.register_x);
    }

    pub fn ldy(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        self.register_y = value;
        self.update_zero_and_negative_flags(self.register_y);
    }

    pub fn lsr(&mut self, mode: &AddressingMode) {
        let (old, write_addr) = match mode {
            AddressingMode::NoneAddressing => {
                (self.register_a, None)
            }
            _ => {
                let addr = mode.resolve(self);
                (self.mem_read(addr), Some(addr))
            }
        };

        let carry = old & 0x01 != 0;
        let result = old >> 1;

        if let Some(addr) = write_addr {
            self.mem_write(addr, result);
        } else {
            self.register_a = result;
        }

        if carry {
            self.status |= 0b0000_0001;
        } else {
            self.status &= 0b1111_1110;
        }

        self.update_zero_and_negative_flags(result);
    }

    pub fn ora(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let value = self.mem_read(address);
        self.register_a |= value;
        self.update_zero_and_negative_flags(self.register_a);
    }


    pub fn pha(&mut self) {
        self.push_stack(self.register_a);
    }

    pub fn php(&mut self) {
        let status = self.status | 0b0011_0000;
        self.push_stack(status);
    }

    pub fn pla(&mut self) {
        self.register_a = self.pop_stack();
        self.update_zero_and_negative_flags(self.register_a);
    }

    pub fn plp(&mut self) {
        self.status = self.pop_stack();
    }

    pub fn rol(&mut self, mode: &AddressingMode) {
        let (old, target) = match mode {
            AddressingMode::NoneAddressing => (self.register_a, None),
            _ => {
                let addr = mode.resolve(self);
                (self.mem_read(addr), Some(addr))
            }
        };
    
        let carry_in  = self.status & 0b0000_0001;        // save old C
        let carry_out = (old >> 7) & 1;                   // new C = old bit7
        let result    = (old << 1) | carry_in;            // rotate
    
        self.status = (self.status & !0b0000_0001) | carry_out;
    
        if let Some(addr) = target { self.mem_write(addr, result); }
        else { self.register_a = result; }
    
        self.update_zero_and_negative_flags(result);
    }

    pub fn ror(&mut self, mode: &AddressingMode) {
        let (old, target) = match mode {
            AddressingMode::NoneAddressing => (self.register_a, None),
            _ => {
                let addr = mode.resolve(self);
                (self.mem_read(addr), Some(addr))
            }
        };
    
        let carry_in  = (self.status & 0b0000_0001) << 7; // old C into bit7
        let carry_out = old & 1;                          // new C = old bit0
        let result    = (old >> 1) | carry_in;            // rotate
    
        self.status = (self.status & !0b0000_0001) | carry_out;
    
        if let Some(addr) = target { self.mem_write(addr, result); }
        else { self.register_a = result; }
    
        self.update_zero_and_negative_flags(result);
    }

    pub fn rti(&mut self) {
        self.status = self.pop_stack();
        let pc = self.pop_stack_u16();
        self.program_counter = pc;
    }

    pub fn rts(&mut self) {
        let pc = self.pop_stack_u16();
        self.program_counter = pc + 1;
    }

    pub fn sbc(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        let m      = self.mem_read(address);
        let a      = self.register_a;
        let c_in   = if self.status & 1 != 0 { 1 } else { 0 };
        let diff   = (a as u16).wrapping_sub(m as u16).wrapping_sub(1 - c_in);
        let result = diff as u8;
    
        // Carry is set on *no* borrow (i.e. diff ≥ 0)
        if diff < 0x100 { self.status |= 1 } else { self.status &= !1 }
    
        // Overflow: sign(a) ≠ sign(m) and sign(a) ≠ sign(result)
        if ((a ^ m) & 0x80 != 0) && ((a ^ result) & 0x80 != 0) {
            self.status |= 0x40
        } else {
            self.status &= !0x40
        }
    
        self.register_a = result;
        self.update_zero_and_negative_flags(result);
    }

    pub fn sec(&mut self) {
        self.status |= 0b0000_0001;
    }

    pub fn sed(&mut self) {
        self.status |= 0b0000_1000;
    }

    pub fn sei(&mut self) {
        self.status |= 0b0000_0100;
    }

    pub fn sta(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        self.mem_write(address, self.register_a);
    }

    pub fn stx(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        self.mem_write(address, self.register_x);
    }

    pub fn sty(&mut self, mode: &AddressingMode) {
        let address = mode.resolve(self);
        self.mem_write(address, self.register_y);
    }

    pub fn tax(&mut self) {
        self.register_x = self.register_a;
        self.update_zero_and_negative_flags(self.register_x);
    }

    pub fn tay(&mut self) {
        self.register_y = self.register_a;
        self.update_zero_and_negative_flags(self.register_y);
    }

    pub fn tsx(&mut self) {
        self.register_x = self.stack_pointer;
        self.update_zero_and_negative_flags(self.register_x);
    }

    pub fn txa(&mut self) {
        self.register_a = self.register_x;
        self.update_zero_and_negative_flags(self.register_a);
    }

    pub fn txs(&mut self) {
        self.stack_pointer = self.register_x;
    }

    pub fn tya(&mut self) {
        self.register_a = self.register_y;
        self.update_zero_and_negative_flags(self.register_a);
    }

    pub fn update_zero_and_negative_flags(&mut self, value: u8) {
        if value == 0 {
            self.status |= 0b0000_0010;
        } else {
            self.status &= 0b1111_1101;
        }

        if value & 0b1000_0000 != 0 {
            self.status |= 0b1000_0000;
        } else {
            self.status &= 0b0111_1111;
        }
    }

    pub fn run(&mut self) {
        self.run_with_callback(|_| {});
    }

    pub fn run_with_callback<F>(&mut self, mut callback: F) where F : FnMut(&mut CPU) {

        loop {
            callback(self);

            let opcode = self.mem_read(self.program_counter);
            self.program_counter += 1;
    
            if opcode == 0x00 {
                return;
            }
    
            let instr = INSTRUCTION_SET[opcode as usize]
                .as_ref()
                .unwrap_or_else(|| panic!("Unknown opcode {:#X}", opcode));

            let pc_before = self.program_counter;
    
            (instr.handler)(self, &instr.mode);

            if pc_before == self.program_counter {
                // if the handler didn't change the program counter, we need to increment it
                // to skip the instruction bytes
                self.program_counter += (instr.bytes - 1) as u16;
            }
        
        }
    }
}

#[cfg(test)]
mod test {
   use super::*;

   fn test_rom_with_program(program: Vec<u8>) -> Rom {
       let mut prg_rom = vec![0; 0x8000]; // 32KB
       // Place program at beginning
       for (i, &byte) in program.iter().enumerate() {
           prg_rom[i] = byte;
       }
       // Set reset vector to point to 0x8000 (start of ROM in CPU address space)
       prg_rom[0x7FFC] = 0x00; // Low byte of 0x8000
       prg_rom[0x7FFD] = 0x80; // High byte of 0x8000

       Rom {
           prg_rom,
           chr_rom: vec![0; 0x2000],
           mapper: 0,
           screen_mirroring: crate::rom::Mirroring::Horizontal,
       }
   }

   fn test_rom() -> Rom {
       test_rom_with_program(vec![])
   }

   #[test]
   fn test_0xa9_lda_immediate_load_data() {
       let rom = test_rom_with_program(vec![0xa9, 0x05, 0x00]);
       let mut cpu = CPU::new(rom);
       cpu.reset();
       cpu.run();
       assert_eq!(cpu.register_a, 0x05);
       assert!(cpu.status & 0b0000_0010 == 0b00);
       assert!(cpu.status & 0b1000_0000 == 0);
   }

    #[test]
    fn test_0xa9_lda_zero_flag() {
        let rom = test_rom_with_program(vec![0xa9, 0x00, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.run();
        assert!(cpu.status & 0b0000_0010 == 0b10);
    }

    #[test]
    fn test_0xaa_tax_move_a_to_x() {
        let rom = test_rom_with_program(vec![0xAA, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 10;
        cpu.run();

        assert_eq!(cpu.register_x, 10)
    }

    #[test]
    fn test_5_ops_working_together() {
        let rom = test_rom_with_program(vec![0xa9, 0xc0, 0xaa, 0xe8, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.run();

        assert_eq!(cpu.register_x, 0xc1)
    }
 
     #[test]
     fn test_inx_overflow() {
         let rom = test_rom_with_program(vec![0xe8, 0xe8, 0x00]);
         let mut cpu = CPU::new(rom);
         cpu.reset();
         cpu.register_x = 0xff;
         cpu.run();

         assert_eq!(cpu.register_x, 1)
    }

    const CARRY: u8 = 0b0000_0001;
    const ZERO:  u8 = 0b0000_0010;
    const OVERFLOW: u8 = 0b0100_0000;
    const NEGATIVE: u8 = 0b1000_0000;

    #[test]
    fn test_adc_immediate_simple() {
        let rom = test_rom_with_program(vec![0x69, 0x03, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0x05;
        cpu.status &= !CARRY;      // clear carry-in
        cpu.run();

        assert_eq!(cpu.register_a, 0x08);
        assert_eq!(cpu.status & CARRY, 0);        // no carry out
        assert_eq!(cpu.status & OVERFLOW, 0);     // no signed overflow
        assert_eq!(cpu.status & ZERO, 0);         // result ≠ 0
        assert_eq!(cpu.status & NEGATIVE, 0);     // bit7 = 0
    }

    #[test]
    fn test_adc_immediate_with_carry_in_and_out() {
        let rom = test_rom_with_program(vec![0x69, 0x01, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0xFF;
        cpu.status |= CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x01);
        assert_eq!(cpu.status & CARRY, CARRY);
        assert_eq!(cpu.status & ZERO, 0);         // result ≠ 0
    }

    #[test]
    fn test_adc_immediate_overflow_and_negative() {
        let rom = test_rom_with_program(vec![0x69, 0x01, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0x7F;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x80);
        assert_eq!(cpu.status & CARRY, 0);
        assert_eq!(cpu.status & OVERFLOW, OVERFLOW);
        assert_eq!(cpu.status & NEGATIVE, NEGATIVE);
    }

    #[test]
    fn test_adc_immediate_zero_flag() {
        let rom = test_rom_with_program(vec![0x69, 0x00, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0x00;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x00);
        assert_eq!(cpu.status & ZERO, ZERO);
    }

    #[test]
    fn test_adc_zero_page() {
        let rom = test_rom_with_program(vec![0x65, 0x80, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // place 0x10 in ZP $80
        cpu.mem_write(0x0080, 0x10);
        cpu.register_a = 0x05;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x15);
        assert_eq!(cpu.status & CARRY, 0);
    }

    #[test]
    fn test_adc_zero_page_x() {
        let rom = test_rom_with_program(vec![0x75, 0x80, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // ZP[$80 + X] = 0x20 at 0x84
        cpu.mem_write(0x0084, 0x20);
        cpu.register_x = 0x04;
        cpu.register_a = 0x10;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x30);
    }

    #[test]
    fn test_adc_absolute() {
        let rom = test_rom_with_program(vec![0x6D, 0x34, 0x12, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // store 0x02 at $1234
        cpu.mem_write(0x1234, 0x02);
        cpu.register_a = 0x01;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x03);
    }

    #[test]
    fn test_adc_absolute_x() {
        let rom = test_rom_with_program(vec![0x7D, 0x00, 0x12, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // place 0x05 at $1201 (base $1200 + X=1)
        cpu.mem_write(0x1201, 0x05);
        cpu.register_x = 0x01;
        cpu.register_a = 0x03;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x08);
    }

    #[test]
    fn test_adc_indirect_y() {
        let rom = test_rom_with_program(vec![0x71, 0x30, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // Pointer at ZP[0x30]=0x00, ZP[0x31]=0x02 → base=0x0200
        cpu.mem_write(0x0030, 0x00);
        cpu.mem_write(0x0031, 0x02);
        cpu.mem_write(0x0205, 0x07);  // base + Y=5
        cpu.register_y = 0x05;
        cpu.register_a = 0x01;
        cpu.status &= !CARRY;
        cpu.run();

        assert_eq!(cpu.register_a, 0x08);
    }

    #[test]
    fn test_and_immediate_basic() {
        let rom = test_rom_with_program(vec![0x29, 0b1010_0101, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0b1100_1100;
        cpu.run();
        assert_eq!(cpu.register_a, 0b1000_0100);
        // result ≠ 0, bit7 = 1
        assert_eq!(cpu.status & ZERO, 0);
        assert_eq!(cpu.status & NEGATIVE, NEGATIVE);
    }

    #[test]
    fn test_and_immediate_sets_zero_flag() {
        let rom = test_rom_with_program(vec![0x29, 0b1111_0000, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0b0000_1111;
        cpu.run();
        assert_eq!(cpu.register_a, 0);
        assert_eq!(cpu.status & ZERO, ZERO);
    }

    #[test]
    fn test_and_zero_page_x_addressing() {
        let rom = test_rom_with_program(vec![0x35, 0x20, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // place 0b0101_0101 at ZP[0x20 + X]
        cpu.mem_write(0x0024, 0b0101_0101);
        cpu.register_x = 4;
        cpu.register_a = 0b1111_0000;
        cpu.run();
        // 0b1111_0000 & 0b0101_0101 = 0b0101_0000
        assert_eq!(cpu.register_a, 0b0101_0000);
        assert_eq!(cpu.status & NEGATIVE, 0); // bit7 = 0
    }

    // ----- ASL tests -----

    #[test]
    fn test_asl_accumulator_shifts_and_sets_negative() {
        let rom = test_rom_with_program(vec![0x0A, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0b0101_0011;
        cpu.run();
        assert_eq!(cpu.register_a, 0b1010_0110);
        // result ≠ 0, bit7 = 1
        assert_eq!(cpu.status & ZERO,     0);
        assert_eq!(cpu.status & NEGATIVE, NEGATIVE);
    }

    #[test]
    fn test_asl_accumulator_propagates_bit7_to_carry_and_zero() {
        const CARRY: u8 = 0b0000_0001;

        let rom = test_rom_with_program(vec![0x0A, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        cpu.register_a = 0b1000_0001;
        cpu.run();
        assert_eq!(cpu.register_a, 0b0000_0010);
        assert_eq!(cpu.status & CARRY, CARRY);
        assert_eq!(cpu.status & ZERO, 0); // result not zero
    }

    #[test]
    fn test_asl_zero_page_memory_shift() {
        let rom = test_rom_with_program(vec![0x06, 0x40, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // store 0b0011_0101 at ZP 0x40
        cpu.mem_write(0x0040, 0b0011_0101);
        cpu.run();
        // memory at 0x40 should now be 0b0110_1010
        assert_eq!(cpu.mem_read(0x0040), 0b0110_1010);
        assert_eq!(cpu.status & NEGATIVE, 0); // bit7 = 0
        assert_eq!(cpu.status & ZERO,     0);
    }

    #[test]
    fn test_asl_zero_page_x_memory_shift_and_carry() {
        const CARRY: u8 = 0b0000_0001;

        let rom = test_rom_with_program(vec![0x16, 0x30, 0x00]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // X=2, target address = 0x30 + 2 = 0x32
        cpu.mem_write(0x0032, 0b1001_0000);
        cpu.register_x = 2;
        cpu.run();
        // 0b1001_0000 << 1 = 0b0010_0000, carry=1
        assert_eq!(cpu.mem_read(0x0032), 0b0010_0000);
        assert_eq!(cpu.status & CARRY, CARRY);
    }

    /// BCC should *not* branch when Carry = 1.
    #[test]
    fn test_bcc_not_taken() {
        let rom = test_rom_with_program(vec![
            0x90, // BCC
            0x02, // offset = +2
            0x00, // BRK
        ]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // set Carry → branch *not* taken
        cpu.status |= CARRY;
        cpu.run();
        // PC should have advanced past BCC (2 bytes) then BRK (1 byte)
        assert_eq!(cpu.program_counter, 0x8003);
    }

    /// BCC should branch forward when Carry = 0.
    #[test]
    fn test_bcc_branch_forward() {
        let rom = test_rom_with_program(vec![
            0x90, // BCC
            0x02, // offset = +2
            0x00, // this BRK would be skipped
            0x00, // padding
        ]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // clear Carry → branch taken
        cpu.status &= !CARRY;
        cpu.run();
        // BCC+2 skips over the BRK at +2, lands on 0x00 at +4 which is also BRK
        assert_eq!(cpu.program_counter, 0x8005);
    }

    /// BCC should branch backward when Carry = 0 and offset is negative.
    #[test]
    fn test_bcc_branch_backward() {
        let rom = test_rom_with_program(vec![
            0x90, // BCC
            0xFF, // offset = -1
            0x00, // BRK
            0x00, // filler
        ]);
        let mut cpu = CPU::new(rom);
        cpu.reset();
        // clear Carry → branch taken
        cpu.status &= !CARRY;
        cpu.run();
        // Lands on BRK at offset +2, exits with PC at +3
        assert_eq!(cpu.program_counter, 0x8003);
    }
}
