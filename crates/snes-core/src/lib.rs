pub mod bus;
pub mod cartridge;
pub mod cpu;
pub mod dma;
pub mod ppu;
pub mod snes;

use core::cell::UnsafeCell;
use core_traits::EmulatorCore;
use snes::Snes;

struct SyncSnes(UnsafeCell<Option<Snes>>);
unsafe impl Sync for SyncSnes {}

static SNES: SyncSnes = SyncSnes(UnsafeCell::new(None));

#[inline(always)]
fn with_snes_mut<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&mut Snes) -> R,
{
    unsafe {
        let ptr = SNES.0.get();
        (*ptr).as_mut().map(f)
    }
}

#[inline(always)]
fn with_snes<F, R>(f: F) -> Option<R>
where
    F: FnOnce(&Snes) -> R,
{
    unsafe {
        let ptr = SNES.0.get();
        (*ptr).as_ref().map(f)
    }
}

// ============================================================================
// WebAssembly C ABI Export Layer
// ============================================================================

#[no_mangle]
pub extern "C" fn snes_init() {
    unsafe {
        let ptr = SNES.0.get();
        *ptr = Some(Snes::new());
    }
}

#[no_mangle]
pub extern "C" fn snes_alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    core::mem::forget(buf);
    ptr
}

#[no_mangle]
pub extern "C" fn snes_dealloc(ptr: *mut u8, len: usize) {
    unsafe {
        let _ = Vec::from_raw_parts(ptr, 0, len);
    }
}

#[no_mangle]
pub extern "C" fn snes_load_rom(ptr: *const u8, len: usize) -> u32 {
    if ptr.is_null() || len == 0 {
        return 1;
    }
    let slice = unsafe { core::slice::from_raw_parts(ptr, len) };
    with_snes_mut(|s| match s.load_rom(slice) {
        Ok(_) => 0,
        Err(_) => 1,
    })
    .unwrap_or(1)
}

#[no_mangle]
pub extern "C" fn snes_step_frame() {
    with_snes_mut(|s| s.step_frame());
}

#[no_mangle]
pub extern "C" fn snes_reset() {
    with_snes_mut(|s| s.reset());
}

#[no_mangle]
pub extern "C" fn snes_get_fb_ptr() -> *const u8 {
    with_snes(|s| s.video_buffer_ptr()).unwrap_or(core::ptr::null())
}

#[no_mangle]
pub extern "C" fn snes_get_fb_len() -> usize {
    with_snes(|s| s.video_buffer_len()).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_width() -> u32 {
    with_snes(|s| s.video_info().width).unwrap_or(256)
}

#[no_mangle]
pub extern "C" fn snes_get_height() -> u32 {
    with_snes(|s| s.video_info().height).unwrap_or(224)
}

#[no_mangle]
pub extern "C" fn snes_get_audio_ptr() -> *const f32 {
    with_snes(|s| s.audio_buffer_ptr()).unwrap_or(core::ptr::null())
}

#[no_mangle]
pub extern "C" fn snes_get_audio_samples_available() -> usize {
    with_snes(|s| s.audio_samples_available()).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_consume_audio_samples(count: usize) {
    with_snes_mut(|s| s.consume_audio_samples(count));
}

#[no_mangle]
pub extern "C" fn snes_set_input(port: u8, mask: u16) {
    with_snes_mut(|s| s.set_input_state(port, mask));
}

#[no_mangle]
pub extern "C" fn snes_get_rom_type() -> u32 {
    with_snes(|s| {
        s.rom_header()
            .map(|h| match h.rom_type {
                cartridge::RomType::LoRom => 0,
                cartridge::RomType::HiRom => 1,
            })
            .unwrap_or(0)
    })
    .unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_rom_reset_vector() -> u16 {
    with_snes(|s| s.rom_header().map(|h| h.reset_vector).unwrap_or(0)).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_pc() -> u16 {
    with_snes(|s| s.cpu.regs.pc).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_pbr() -> u8 {
    with_snes(|s| s.cpu.regs.pbr).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_dbr() -> u8 {
    with_snes(|s| s.cpu.regs.dbr).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_a() -> u16 {
    with_snes(|s| s.cpu.regs.a).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_x() -> u16 {
    with_snes(|s| s.cpu.regs.x).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_y() -> u16 {
    with_snes(|s| s.cpu.regs.y).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_sp() -> u16 {
    with_snes(|s| s.cpu.regs.sp).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_p() -> u8 {
    with_snes(|s| s.cpu.regs.p).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_inidisp() -> u8 {
    with_snes(|s| s.bus.ppu.inidisp).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_last_opcode() -> u8 {
    with_snes(|s| s.cpu.last_opcode).unwrap_or(0)
}

/// Preenche o framebuffer com um padrão colorido de teste (sem necessidade de ROM).
/// Útil para validar que o pipeline WebGL está funcionando corretamente.
#[no_mangle]
pub extern "C" fn snes_render_test_pattern() {
    with_snes_mut(|s| {
        let w = ppu::SCREEN_WIDTH;
        let h = ppu::SCREEN_HEIGHT;
        for y in 0..h {
            for x in 0..w {
                let r = ((x * 255) / w) as u32;
                let g = ((y * 255) / h) as u32;
                let b = 128u32;
                // RGBA8888 little-endian: bytes na memória = [R, G, B, 0xFF]
                // Mas framebuffer armazena como u32 = 0xFF_BB_GG_RR (little-endian)
                // Então: bytes = [RR, GG, BB, FF] = [R, G, B, 255]
                // bgr555_to_rgba retorna: 0xFF000000 | (B<<16) | (G<<8) | R
                // Que em memória LE fica: [R, G, B, 0xFF] → correto para WebGL RGBA
                s.bus.ppu.framebuffer[y * w + x] = 0xFF000000 | (b << 16) | (g << 8) | r;
            }
        }
    });
}

/// Retorna 1 se a ROM estiver carregada, 0 caso contrário.
#[no_mangle]
pub extern "C" fn snes_is_rom_loaded() -> u32 {
    with_snes(|s| s.bus.cartridge.is_some() as u32).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_read_mem(bank: u8, addr: u16) -> u8 {
    with_snes_mut(|s| s.bus.read_u8(bank, addr)).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn snes_get_sram_ptr() -> *mut u8 {
    with_snes_mut(|s| {
        s.bus
            .cartridge
            .as_mut()
            .filter(|c| !c.ram.is_empty())
            .map(|c| c.ram.as_mut_ptr())
            .unwrap_or(core::ptr::null_mut())
    })
    .unwrap_or(core::ptr::null_mut())
}

#[no_mangle]
pub extern "C" fn snes_get_sram_len() -> usize {
    with_snes(|s| s.bus.cartridge.as_ref().map(|c| c.ram.len()).unwrap_or(0)).unwrap_or(0)
}
