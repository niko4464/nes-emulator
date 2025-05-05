use nes_emulator::CPU;

fn main() {
    let mut cpu = CPU::new();
    let program = vec![0xA9, 0xFF, 0x00];
    cpu.load_and_run(program);
}
