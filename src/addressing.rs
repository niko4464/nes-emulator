use crate::cpu::CPU;

use crate::cpu::Mem;

#[derive(Debug, Clone, Copy)]
#[allow(non_camel_case_types)]
pub enum AddressingMode {
   Immediate,
   ZeroPage,
   ZeroPage_X,
   ZeroPage_Y,
   Absolute,
   Absolute_X,
   Absolute_Y,
   Indirect_X,
   Indirect_Y,
   NoneAddressing,
}

impl AddressingMode {
    pub fn resolve(self, cpu: &mut CPU) -> u16 {
        match self {
            AddressingMode::Immediate => cpu.program_counter,
 
            AddressingMode::ZeroPage  => cpu.mem_read(cpu.program_counter) as u16,
           
            AddressingMode::Absolute => cpu.mem_read_u16(cpu.program_counter),
         
            AddressingMode::ZeroPage_X => {
                let pos = cpu.mem_read(cpu.program_counter);
                let addr = pos.wrapping_add(cpu.register_x) as u16;
                addr
            }
            AddressingMode::ZeroPage_Y => {
                let pos = cpu.mem_read(cpu.program_counter);
                let addr = pos.wrapping_add(cpu.register_y) as u16;
                addr
            }
 
            AddressingMode::Absolute_X => {
                let base = cpu.mem_read_u16(cpu.program_counter);
                let addr = base.wrapping_add(cpu.register_x as u16);
                addr
            }
            AddressingMode::Absolute_Y => {
                let base = cpu.mem_read_u16(cpu.program_counter);
                let addr = base.wrapping_add(cpu.register_y as u16);
                addr
            }
 
            AddressingMode::Indirect_X => {
                let base = cpu.mem_read(cpu.program_counter);
 
                let ptr: u8 = (base as u8).wrapping_add(cpu.register_x);
                let lo = cpu.mem_read(ptr as u16);
                let hi = cpu.mem_read(ptr.wrapping_add(1) as u16);
                (hi as u16) << 8 | (lo as u16)
            }
            AddressingMode::Indirect_Y => {
                let base = cpu.mem_read(cpu.program_counter);
 
                let lo = cpu.mem_read(base as u16);
                let hi = cpu.mem_read((base as u8).wrapping_add(1) as u16);
                let deref_base = (hi as u16) << 8 | (lo as u16);
                let deref = deref_base.wrapping_add(cpu.register_y as u16);
                deref
            }
          
            AddressingMode::NoneAddressing => {
                panic!("mode is not supported");
            }
        }
    }
}