pub const SCREEN_WIDTH: usize = 256;
pub const SCREEN_HEIGHT: usize = 224;
pub const TOTAL_PIXELS: usize = SCREEN_WIDTH * SCREEN_HEIGHT;

pub struct Ppu {
    pub framebuffer: [u32; TOTAL_PIXELS], // RGBA8888
    pub vram: [u8; 0x10000],              // 64 KB VRAM
    pub cgram: [u16; 256],                // 256 cores BGR555 (15-bit)
    pub cgram_rgba: [u32; 256],           // Cache RGBA8888 pré-calculado com brilho
    pub palette_dirty: bool,
    pub oam: [u8; 544],                   // 512 bytes tabela principal + 32 bytes tabela alta

    // Registradores
    pub inidisp: u8,                      // $2100: Brilho (0-15) e Force Blank (bit 7)
    pub obsel: u8,                        // $2101: Configuração de Sprites (tamanho e base VRAM)
    pub oam_addr: u16,                    // $2102-$2103: Endereço do OAM
    pub oam_latch: u8,                    // Latch para escrita no OAM
    pub bg_mode: u8,                      // $2105: Modo BG (0-7)
    pub bg_sc: [u8; 4],                   // $2107-$210A: Base e tamanho de tela para BG1-4
    pub bg_nba: [u8; 2],                  // $210B-$210C: Base de tiles/caracteres para BG1-4
    pub bg_hofs: [u16; 4],                // Scroll horizontal BG1-4
    pub bg_vofs: [u16; 4],                // Scroll vertical BG1-4
    pub bg_prev_write: u8,                // Toggle para scroll 16-bit
    pub bg_hofs_prev: u8,                 // Latch de 3 bits para scroll horizontal (BGnHOFS)
    pub vmain: u8,                        // $2115: Incremento e controle do VRAM
    pub vmadd: u16,                       // $2116-$2117: Ponteiro de endereço VRAM (word)
    pub vram_read_buffer: u16,            // Prefetch buffer para leitura do VRAM
    pub cgadd: u8,                        // $2121: Endereço CGRAM (0-255)
    pub cgdata_latch: Option<u8>,         // Latch do primeiro byte de CGDATA
    pub cgread_latch: bool,               // Toggle para leitura CGRAM ($213B)
    pub tm: u8,                           // $212C: Main screen layer enable (BG1-4, OBJ)
    pub ts: u8,                           // $212D: Sub screen layer enable
    pub cgwsel: u8,                       // $2130: Color math control
    pub cgadsub: u8,                      // $2131: Color math designation
    pub coldata_r: u8,                    // $2132: Fixed color R (0..31)
    pub coldata_g: u8,                    // $2132: Fixed color G (0..31)
    pub coldata_b: u8,                    // $2132: Fixed color B (0..31)
    pub main_layer: [u8; SCREEN_WIDTH],   // Camada vencedora por pixel na scanline

    // Mode 7 / PPU Hardware Multiplier ($211A-$2120 -> $2134-$2136)
    pub m7sel: u8,
    pub m7a: i16,
    pub m7b: i8,
    pub m7b_full: i16,
    pub m7c: i16,
    pub m7d: i16,
    pub m7x: i16,
    pub m7y: i16,
    pub m7hofs: i16,
    pub m7vofs: i16,
    pub m7_prev: u8,
    pub mpy_result: i32,
}

impl Ppu {
    pub fn new() -> Self {
        Self {
            framebuffer: [0xFF000000; TOTAL_PIXELS],
            vram: [0; 0x10000],
            cgram: [0; 256],
            cgram_rgba: [0xFF000000; 256],
            palette_dirty: true,
            oam: [0; 544],

            inidisp: 0x0F, // Brilho total por padrão
            obsel: 0,
            oam_addr: 0,
            oam_latch: 0,
            bg_mode: 0,
            bg_sc: [0; 4],
            bg_nba: [0; 2],
            bg_hofs: [0; 4],
            bg_vofs: [0; 4],
            bg_prev_write: 0,
            bg_hofs_prev: 0,
            vmain: 0,
            vmadd: 0,
            vram_read_buffer: 0,
            cgadd: 0,
            cgdata_latch: None,
            cgread_latch: false,
            tm: 0x1F, // Todas as camadas ligadas na Main Screen
            ts: 0,
            cgwsel: 0,
            cgadsub: 0,
            coldata_r: 0,
            coldata_g: 0,
            coldata_b: 0,
            main_layer: [5; SCREEN_WIDTH],
            m7sel: 0,
            m7a: 0,
            m7b: 0,
            m7b_full: 0,
            m7c: 0,
            m7d: 0,
            m7x: 0,
            m7y: 0,
            m7hofs: 0,
            m7vofs: 0,
            m7_prev: 0,
            mpy_result: 0,
        }
    }

    pub fn reset(&mut self) {
        self.framebuffer.fill(0xFF000000);
        self.vram.fill(0);
        self.cgram.fill(0);
        self.cgram_rgba.fill(0xFF000000);
        self.palette_dirty = true;
        self.oam.fill(0);
        self.inidisp = 0x80; // Force Blank ON no reset (comportamento real do SNES)
        self.obsel = 0;
        self.oam_addr = 0;
        self.oam_latch = 0;
        self.bg_mode = 0;
        self.bg_sc = [0; 4];
        self.bg_nba = [0; 2];
        self.bg_hofs = [0; 4];
        self.bg_vofs = [0; 4];
        self.bg_prev_write = 0;
        self.bg_hofs_prev = 0;
        self.vmain = 0;
        self.vmadd = 0;
        self.vram_read_buffer = 0;
        self.cgadd = 0;
        self.cgdata_latch = None;
        self.cgread_latch = false;
        self.tm = 0;
        self.ts = 0;
        self.cgwsel = 0;
        self.cgadsub = 0;
        self.coldata_r = 0;
        self.coldata_g = 0;
        self.coldata_b = 0;
        self.main_layer.fill(5);
        self.m7sel = 0;
        self.m7a = 0;
        self.m7b = 0;
        self.m7b_full = 0;
        self.m7c = 0;
        self.m7d = 0;
        self.m7x = 0;
        self.m7y = 0;
        self.m7hofs = 0;
        self.m7vofs = 0;
        self.m7_prev = 0;
        self.mpy_result = 0;
    }

    // =========================================================================
    // Leitura e Escrita de Registradores PPU ($2100 - $213F)
    // =========================================================================
    pub fn read_reg(&mut self, addr: u16) -> u8 {
        match addr {
            0x2134 => (self.mpy_result & 0xFF) as u8,
            0x2135 => ((self.mpy_result >> 8) & 0xFF) as u8,
            0x2136 => ((self.mpy_result >> 16) & 0xFF) as u8,
            0x2137 => {
                // Latch de software H/V counter
                0
            }
            0x2138 => {
                // Leitura OAM
                let val = self.oam[self.oam_addr as usize % 544];
                self.oam_addr = (self.oam_addr + 1) & 0x03FF;
                val
            }
            0x2139 => {
                // VMDATALREAD (com prefetch buffer)
                let val = (self.vram_read_buffer & 0xFF) as u8;
                if (self.vmain & 0x80) == 0 {
                    self.increment_vmadd();
                    self.update_vram_prefetch();
                }
                val
            }
            0x213A => {
                // VMDATAHREAD (com prefetch buffer)
                let val = ((self.vram_read_buffer >> 8) & 0xFF) as u8;
                if (self.vmain & 0x80) != 0 {
                    self.increment_vmadd();
                    self.update_vram_prefetch();
                }
                val
            }
            0x213B => {
                // CGDATAREAD
                let color = self.cgram[self.cgadd as usize];
                let val = if !self.cgread_latch {
                    self.cgread_latch = true;
                    (color & 0xFF) as u8
                } else {
                    self.cgread_latch = false;
                    self.cgadd = self.cgadd.wrapping_add(1);
                    ((color >> 8) & 0x7F) as u8
                };
                val
            }
            0x213E => {
                // STAT77: PPU1 Status
                0x01
            }
            0x213F => {
                // STAT78: PPU2 Status (NTSC = 0, PAL = 0x10)
                0x00
            }
            _ => 0,
        }
    }

    pub fn write_reg(&mut self, addr: u16, val: u8) {
        match addr {
            0x2100 => {
                if self.inidisp != val {
                    self.inidisp = val;
                    self.palette_dirty = true;
                }
            }
            0x2101 => {
                self.obsel = val;
            }
            0x2102 => {
                self.oam_addr = (self.oam_addr & 0x0200) | ((val as u16) << 1);
            }
            0x2103 => {
                self.oam_addr = ((val as u16 & 0x01) << 9) | (self.oam_addr & 0x01FE);
            }
            0x2104 => {
                // Escrita OAM (16-bit com latch)
                if (self.oam_addr & 1) == 0 {
                    self.oam_latch = val;
                } else {
                    let word_addr = (self.oam_addr >> 1) as usize;
                    if word_addr < 272 {
                        let byte_offset = word_addr * 2;
                        if byte_offset < 544 {
                            self.oam[byte_offset] = self.oam_latch;
                            if byte_offset + 1 < 544 {
                                self.oam[byte_offset + 1] = val;
                            }
                        }
                    }
                }
                self.oam_addr = (self.oam_addr + 1) & 0x03FF;
            }
            0x2105 => {
                self.bg_mode = val;
            }
            0x2107..=0x210A => {
                let bg = (addr - 0x2107) as usize;
                self.bg_sc[bg] = val;
            }
            0x210B => {
                self.bg_nba[0] = val; // BG1 e BG2
            }
            0x210C => {
                self.bg_nba[1] = val; // BG3 e BG4
            }
            0x210D..=0x2114 => {
                let bg = ((addr - 0x210D) >> 1) as usize;
                let is_v = ((addr - 0x210D) & 1) == 1;
                if is_v {
                    let val16 = (((val as u16) << 8) | (self.bg_prev_write as u16)) & 0x03FF;
                    self.bg_vofs[bg] = val16;
                    if addr == 0x210E {
                        let raw = ((val as u16) << 8) | (self.m7_prev as u16);
                        self.m7vofs = ((raw as i16) << 3) >> 3;
                        self.m7_prev = val;
                    }
                } else {
                    let val16 = (((val as u16) << 8)
                        | ((self.bg_prev_write as u16) & 0xF8)
                        | ((self.bg_hofs_prev as u16) & 0x07))
                        & 0x03FF;
                    self.bg_hofs[bg] = val16;
                    self.bg_hofs_prev = val & 0x07;
                    if addr == 0x210D {
                        let raw = ((val as u16) << 8) | (self.m7_prev as u16);
                        self.m7hofs = ((raw as i16) << 3) >> 3;
                        self.m7_prev = val;
                    }
                }
                self.bg_prev_write = val;
            }
            0x2115 => {
                self.vmain = val;
            }
            0x2116 => {
                self.vmadd = (self.vmadd & 0xFF00) | (val as u16);
                self.update_vram_prefetch();
            }
            0x2117 => {
                self.vmadd = (self.vmadd & 0x00FF) | ((val as u16) << 8);
                self.update_vram_prefetch();
            }
            0x2118 => {
                // VMDATAL: Escreve byte baixo no VRAM
                let byte_addr = self.translated_vram_word_addr() * 2;
                self.vram[byte_addr] = val;
                if (self.vmain & 0x80) == 0 {
                    self.increment_vmadd();
                }
            }
            0x2119 => {
                // VMDATAH: Escreve byte alto no VRAM
                let byte_addr = self.translated_vram_word_addr() * 2 + 1;
                self.vram[byte_addr] = val;
                if (self.vmain & 0x80) != 0 {
                    self.increment_vmadd();
                }
            }
            0x211A => {
                self.m7sel = val;
            }
            0x211B => {
                // M7A (também usado para multiplicação de hardware 16x8)
                self.m7a = (((val as u16) << 8) | (self.m7_prev as u16)) as i16;
                self.m7_prev = val;
                self.mpy_result = (self.m7a as i32) * (self.m7b as i32);
            }
            0x211C => {
                // M7B (8-bit signed multiplier + 16-bit matrix B)
                self.m7b = val as i8;
                self.m7b_full = (((val as u16) << 8) | (self.m7_prev as u16)) as i16;
                self.m7_prev = val;
                self.mpy_result = (self.m7a as i32) * (self.m7b as i32);
            }
            0x211D => {
                self.m7c = (((val as u16) << 8) | (self.m7_prev as u16)) as i16;
                self.m7_prev = val;
            }
            0x211E => {
                self.m7d = (((val as u16) << 8) | (self.m7_prev as u16)) as i16;
                self.m7_prev = val;
            }
            0x211F => {
                let raw = ((val as u16) << 8) | (self.m7_prev as u16);
                self.m7x = ((raw as i16) << 3) >> 3;
                self.m7_prev = val;
            }
            0x2120 => {
                let raw = ((val as u16) << 8) | (self.m7_prev as u16);
                self.m7y = ((raw as i16) << 3) >> 3;
                self.m7_prev = val;
            }
            0x2121 => {
                self.cgadd = val;
                self.cgdata_latch = None;
                self.cgread_latch = false;
            }
            0x2122 => {
                // CGDATA: Escrita 15-bit BGR555 em 2 bytes
                match self.cgdata_latch {
                    None => {
                        self.cgdata_latch = Some(val);
                    }
                    Some(low_byte) => {
                        let color15 = ((val as u16 & 0x7F) << 8) | (low_byte as u16);
                        self.cgram[self.cgadd as usize] = color15;
                        self.palette_dirty = true;
                        self.cgadd = self.cgadd.wrapping_add(1);
                        self.cgdata_latch = None;
                    }
                }
            }
            0x212C => {
                self.tm = val;
            }
            0x212D => {
                self.ts = val;
            }
            0x2130 => {
                self.cgwsel = val;
            }
            0x2131 => {
                self.cgadsub = val;
            }
            0x2132 => {
                let intensity = val & 0x1F;
                if (val & 0x20) != 0 { self.coldata_r = intensity; }
                if (val & 0x40) != 0 { self.coldata_g = intensity; }
                if (val & 0x80) != 0 { self.coldata_b = intensity; }
            }
            _ => {}
        }
    }

    #[inline(always)]
    fn translated_vram_word_addr(&self) -> usize {
        let addr = self.vmadd & 0x7FFF;
        let remapped = match (self.vmain >> 2) & 0x03 {
            1 => (addr & 0xFF00) | ((addr & 0x00E0) >> 5) | ((addr & 0x001F) << 3),
            2 => (addr & 0xFE00) | ((addr & 0x01C0) >> 6) | ((addr & 0x003F) << 3),
            3 => (addr & 0xFC00) | ((addr & 0x0380) >> 7) | ((addr & 0x007F) << 3),
            _ => addr,
        };
        (remapped & 0x7FFF) as usize
    }

    fn increment_vmadd(&mut self) {
        let step = match self.vmain & 0x03 {
            0 => 1,
            1 => 32,
            _ => 128,
        };
        self.vmadd = self.vmadd.wrapping_add(step);
    }

    fn update_vram_prefetch(&mut self) {
        let byte_addr = self.translated_vram_word_addr() * 2;
        let low = self.vram[byte_addr] as u16;
        let high = self.vram[byte_addr + 1] as u16;
        self.vram_read_buffer = (high << 8) | low;
    }

    // =========================================================================
    // Conversão de Cor BGR555 para RGBA8888 com Escala de Brilho
    // =========================================================================
    #[inline(always)]
    pub fn bgr555_to_rgba(&self, bgr: u16) -> u32 {
        let brightness = (self.inidisp & 0x0F) as u32;
        if brightness == 0 || (self.inidisp & 0x80) != 0 {
            return 0xFF000000; // Black / Blank
        }

        let r5 = (bgr & 0x001F) as u32;
        let g5 = ((bgr >> 5) & 0x001F) as u32;
        let b5 = ((bgr >> 10) & 0x001F) as u32;

        // Converte 5-bit (0..31) para 8-bit (0..255) aplicando multiplicador de brilho (0..15)
        let r = ((r5 * 255 / 31) * brightness) / 15;
        let g = ((g5 * 255 / 31) * brightness) / 15;
        let b = ((b5 * 255 / 31) * brightness) / 15;

        0xFF000000 | (b << 16) | (g << 8) | r
    }

    #[inline(always)]
    fn rebuild_palette(&mut self) {
        if !self.palette_dirty {
            return;
        }
        let brightness = (self.inidisp & 0x0F) as u32;
        if brightness == 0 || (self.inidisp & 0x80) != 0 {
            self.cgram_rgba.fill(0xFF000000);
        } else {
            for i in 0..256 {
                let bgr = self.cgram[i];
                let r5 = (bgr & 0x001F) as u32;
                let g5 = ((bgr >> 5) & 0x001F) as u32;
                let b5 = ((bgr >> 10) & 0x001F) as u32;
                let r = ((r5 * 255 / 31) * brightness) / 15;
                let g = ((g5 * 255 / 31) * brightness) / 15;
                let b = ((b5 * 255 / 31) * brightness) / 15;
                self.cgram_rgba[i] = 0xFF000000 | (b << 16) | (g << 8) | r;
            }
        }
        self.palette_dirty = false;
    }

    // =========================================================================
    // Rasterizador de Scanline (Renderiza 1 Linha Horizontal a cada H-Blank)
    // =========================================================================
    pub fn render_scanline(&mut self, y: usize) {
        if y >= SCREEN_HEIGHT {
            return;
        }

        let fb_offset = y * SCREEN_WIDTH;

        // Se Force Blank estiver ativo, preenche a linha com preto
        if (self.inidisp & 0x80) != 0 {
            self.framebuffer[fb_offset..fb_offset + SCREEN_WIDTH].fill(0xFF000000);
            return;
        }

        self.rebuild_palette();

        // 1. Linha base com a cor de fundo (Backdrop Color = CGRAM[0])
        let backdrop_color = self.cgram_rgba[0];
        self.framebuffer[fb_offset..fb_offset + SCREEN_WIDTH].fill(backdrop_color);
        self.main_layer.fill(5); // 5 = Backdrop

        // 2. Renderizar camadas BG e Sprites com suporte a prioridade
        let mode = self.bg_mode & 0x07;
        let bg3_top = (self.bg_mode & 0x08) != 0;

        if mode == 7 {
            if (self.tm & 0x01) != 0 {
                self.render_mode7_scanline(y, fb_offset);
            }
            if (self.tm & 0x10) != 0 {
                self.render_sprites_scanline(y, fb_offset, 0, 3);
            }
        } else if mode == 0 {
            if (self.tm & 0x08) != 0 { self.render_bg_scanline(3, y, fb_offset, 0); }
            if (self.tm & 0x04) != 0 { self.render_bg_scanline(2, y, fb_offset, 0); }
            if (self.tm & 0x10) != 0 { self.render_sprites_scanline(y, fb_offset, 0, 0); }
            if (self.tm & 0x08) != 0 { self.render_bg_scanline(3, y, fb_offset, 1); }
            if (self.tm & 0x04) != 0 { self.render_bg_scanline(2, y, fb_offset, 1); }
            if (self.tm & 0x10) != 0 { self.render_sprites_scanline(y, fb_offset, 1, 1); }
            if (self.tm & 0x02) != 0 { self.render_bg_scanline(1, y, fb_offset, 0); }
            if (self.tm & 0x01) != 0 { self.render_bg_scanline(0, y, fb_offset, 0); }
            if (self.tm & 0x10) != 0 { self.render_sprites_scanline(y, fb_offset, 2, 2); }
            if (self.tm & 0x02) != 0 { self.render_bg_scanline(1, y, fb_offset, 1); }
            if (self.tm & 0x01) != 0 { self.render_bg_scanline(0, y, fb_offset, 1); }
            if (self.tm & 0x10) != 0 { self.render_sprites_scanline(y, fb_offset, 3, 3); }
        } else {
            // Mode 1 e demais modos: BG3 prio 0 -> OBJ prio 0 -> BG3 prio 1 (se !bg3_top) -> BG2/BG1 prio 0 -> OBJ prio 1 -> BG2/BG1 prio 1 -> OBJ prio 2..3 -> BG3 prio 1 (se bg3_top)
            if mode <= 1 && (self.tm & 0x04) != 0 {
                self.render_bg_scanline(2, y, fb_offset, 0);
            }
            if (self.tm & 0x10) != 0 {
                self.render_sprites_scanline(y, fb_offset, 0, 0);
            }
            if mode <= 1 && !bg3_top && (self.tm & 0x04) != 0 {
                self.render_bg_scanline(2, y, fb_offset, 1);
            }
            if (self.tm & 0x02) != 0 { self.render_bg_scanline(1, y, fb_offset, 0); }
            if (self.tm & 0x01) != 0 { self.render_bg_scanline(0, y, fb_offset, 0); }
            if (self.tm & 0x10) != 0 {
                self.render_sprites_scanline(y, fb_offset, 1, 1);
            }
            if (self.tm & 0x02) != 0 { self.render_bg_scanline(1, y, fb_offset, 1); }
            if (self.tm & 0x01) != 0 { self.render_bg_scanline(0, y, fb_offset, 1); }
            if (self.tm & 0x10) != 0 {
                self.render_sprites_scanline(y, fb_offset, 2, 3);
            }
            if mode <= 1 && bg3_top && (self.tm & 0x04) != 0 {
                self.render_bg_scanline(2, y, fb_offset, 1);
            }
        }

        // 3. Color Math (COLDATA / CGADSUB)
        if (self.cgadsub & 0x3F) != 0 && (self.cgwsel & 0x30) != 0x30 {
            self.apply_color_math(fb_offset);
        }
    }

    fn apply_color_math(&mut self, fb_offset: usize) {
        let brightness = (self.inidisp & 0x0F) as u32;
        if brightness == 0 {
            return;
        }
        let sub_r = (((self.coldata_r as u32) * 255 / 31) * brightness) / 15;
        let sub_g = (((self.coldata_g as u32) * 255 / 31) * brightness) / 15;
        let sub_b = (((self.coldata_b as u32) * 255 / 31) * brightness) / 15;
        let is_sub = (self.cgadsub & 0x80) != 0;
        let is_half = (self.cgadsub & 0x40) != 0;
        let mask = self.cgadsub & 0x3F;

        for x in 0..SCREEN_WIDTH {
            let layer = self.main_layer[x];
            if layer > 5 || (mask & (1 << layer)) == 0 {
                continue;
            }
            let px = self.framebuffer[fb_offset + x];
            let mr = px & 0xFF;
            let mg = (px >> 8) & 0xFF;
            let mb = (px >> 16) & 0xFF;

            let (mut r, mut g, mut b) = if is_sub {
                (mr.saturating_sub(sub_r), mg.saturating_sub(sub_g), mb.saturating_sub(sub_b))
            } else {
                ((mr + sub_r).min(255), (mg + sub_g).min(255), (mb + sub_b).min(255))
            };

            if is_half {
                r >>= 1;
                g >>= 1;
                b >>= 1;
            }

            self.framebuffer[fb_offset + x] = 0xFF000000 | (b << 16) | (g << 8) | r;
        }
    }

    fn render_mode7_scanline(&mut self, y: usize, fb_offset: usize) {
        let a = self.m7a as i32;
        let b = self.m7b_full as i32;
        let c = self.m7c as i32;
        let d = self.m7d as i32;

        let cx = self.m7x as i32;
        let cy = self.m7y as i32;
        let hofs = self.m7hofs as i32;
        let vofs = self.m7vofs as i32;

        let clip_mode = (self.m7sel >> 6) & 0x03;
        let v_flip = (self.m7sel & 0x02) != 0;
        let h_flip = (self.m7sel & 0x01) != 0;

        let sy = if v_flip { 255 - (y as i32) } else { y as i32 };
        let org_x = (((hofs - cx) << 8) >> 8) + cx; // 13-bit signed already
        let _ = org_x;

        // Fórmula padrão SNES Mode 7 (13-bit signed wrap)
        let clip_13 = |v: i32| -> i32 {
            if (v & 0x2000) != 0 { v | !0x1FFF } else { v & 0x1FFF }
        };
        let dx_ofs = clip_13(hofs - cx);
        let dy_ofs = clip_13(vofs - cy);

        let base_x = (cx << 8) + ((a * dx_ofs) & !0x3F) + ((b * dy_ofs) & !0x3F) + ((b * sy) & !0x3F);
        let base_y = (cy << 8) + ((c * dx_ofs) & !0x3F) + ((d * dy_ofs) & !0x3F) + ((d * sy) & !0x3F);

        for x in 0..SCREEN_WIDTH {
            let sx = if h_flip { 255 - (x as i32) } else { x as i32 };
            let px = (base_x + a * sx) >> 8;
            let py = (base_y + c * sx) >> 8;

            let out_of_bounds = px < 0 || px >= 1024 || py < 0 || py >= 1024;
            if out_of_bounds && clip_mode == 2 {
                continue;
            }

            let tile_idx = if out_of_bounds && clip_mode == 3 {
                0usize
            } else {
                let wx = (px as usize) & 0x3FF;
                let wy = (py as usize) & 0x3FF;
                let map_x = wx >> 3;
                let map_y = wy >> 3;
                self.vram[((map_y * 128 + map_x) * 2) & 0xFFFF] as usize
            };

            let tx = (px as usize) & 7;
            let ty = (py as usize) & 7;
            let color_idx = self.vram[((tile_idx * 64 + ty * 8 + tx) * 2 + 1) & 0xFFFF] as usize;
            if color_idx > 0 {
                self.framebuffer[fb_offset + x] = self.cgram_rgba[color_idx];
                self.main_layer[x] = 0;
            }
        }
    }

    fn render_bg_scanline(&mut self, bg_idx: usize, y: usize, fb_offset: usize, target_prio: u8) {
        let sc = self.bg_sc[bg_idx];
        let tilemap_base_words = ((sc & 0xFC) as usize) << 8;
        let map_w_screens = if (sc & 0x01) != 0 { 2 } else { 1 };
        let map_h_screens = if (sc & 0x02) != 0 { 2 } else { 1 };

        let nba = self.bg_nba[bg_idx / 2];
        let char_base_bytes = if (bg_idx % 2) == 0 {
            ((nba & 0x0F) as usize) << 13
        } else {
            (((nba >> 4) & 0x0F) as usize) << 13
        };

        let tile_size_16 = (self.bg_mode & (0x10 << bg_idx)) != 0;
        let h_scroll = self.bg_hofs[bg_idx] as usize;
        let v_scroll = self.bg_vofs[bg_idx] as usize;
        let map_pixel_w = map_w_screens * if tile_size_16 { 512 } else { 256 };
        let map_pixel_h = map_h_screens * if tile_size_16 { 512 } else { 256 };
        let screen_y = (y + v_scroll) % map_pixel_h;
        let tile_shift = if tile_size_16 { 4 } else { 3 };
        let tile_y_total = screen_y >> tile_shift;
        let tile_y = tile_y_total & 31;
        let screen_y_idx = tile_y_total >> 5;
        let in_tile_y_full = screen_y & ((1 << tile_shift) - 1);

        let bpp = match self.bg_mode & 0x07 {
            0 => 2,
            1 => if bg_idx < 2 { 4 } else { 2 },
            3 => if bg_idx == 0 { 8 } else { 4 },
            4 => if bg_idx == 0 { 8 } else { 2 },
            _ => 4,
        };

        let mut x = 0usize;
        while x < SCREEN_WIDTH {
            let screen_x = (x + h_scroll) % map_pixel_w;
            let tile_x_total = screen_x >> 3;
            let in_tile_x_start = screen_x & 7;
            let count = (8 - in_tile_x_start).min(SCREEN_WIDTH - x);

            let map_tile_x = (screen_x >> tile_shift) & 31;
            let screen_x_idx = (screen_x >> tile_shift) >> 5;
            let screen_offset = (screen_y_idx * map_w_screens + screen_x_idx) * 0x0400;

            let tile_entry_addr = ((tilemap_base_words + screen_offset + (tile_y * 32 + map_tile_x)) & 0x7FFF) * 2;
            let tile_data = (self.vram[tile_entry_addr + 1] as u16) << 8 | (self.vram[tile_entry_addr] as u16);

            let prio = ((tile_data >> 13) & 1) as u8;
            if prio != target_prio {
                x += count;
                continue;
            }

            let mut tile_num = (tile_data & 0x03FF) as usize;
            let palette_idx = ((tile_data >> 10) & 0x07) as usize;
            let v_flip = (tile_data & 0x8000) != 0;
            let h_flip = (tile_data & 0x4000) != 0;

            let in_tile_y = if tile_size_16 {
                let sub_y = if v_flip { 1 - (in_tile_y_full >> 3) } else { in_tile_y_full >> 3 };
                let sub_x = if h_flip { 1 - ((tile_x_total) & 1) } else { (tile_x_total) & 1 };
                tile_num = (tile_num + sub_y * 16 + sub_x) & 0x03FF;
                in_tile_y_full & 7
            } else {
                in_tile_y_full
            };

            let actual_tile_y = if v_flip { 7 - in_tile_y } else { in_tile_y };
            let line_offset = actual_tile_y * 2;

            if bpp == 8 {
                let tile_byte_offset = (char_base_bytes + tile_num * 64) & 0xFFFF;
                if tile_byte_offset + line_offset + 49 < self.vram.len() {
                    let p0 = self.vram[tile_byte_offset + line_offset];
                    let p1 = self.vram[tile_byte_offset + line_offset + 1];
                    let p2 = self.vram[tile_byte_offset + line_offset + 16];
                    let p3 = self.vram[tile_byte_offset + line_offset + 17];
                    let p4 = self.vram[tile_byte_offset + line_offset + 32];
                    let p5 = self.vram[tile_byte_offset + line_offset + 33];
                    let p6 = self.vram[tile_byte_offset + line_offset + 48];
                    let p7 = self.vram[tile_byte_offset + line_offset + 49];

                    for dx in 0..count {
                        let tx = in_tile_x_start + dx;
                        let bit_shift = if h_flip { tx } else { 7 - tx };
                        let color_idx = (((p7 >> bit_shift) & 1) << 7)
                            | (((p6 >> bit_shift) & 1) << 6)
                            | (((p5 >> bit_shift) & 1) << 5)
                            | (((p4 >> bit_shift) & 1) << 4)
                            | (((p3 >> bit_shift) & 1) << 3)
                            | (((p2 >> bit_shift) & 1) << 2)
                            | (((p1 >> bit_shift) & 1) << 1)
                            | ((p0 >> bit_shift) & 1);
                        if color_idx > 0 {
                            self.framebuffer[fb_offset + x + dx] = self.cgram_rgba[color_idx as usize];
                            self.main_layer[x + dx] = bg_idx as u8;
                        }
                    }
                }
            } else if bpp == 4 {
                let tile_byte_offset = (char_base_bytes + tile_num * 32) & 0xFFFF;
                if tile_byte_offset + line_offset + 17 < self.vram.len() {
                    let p0 = self.vram[tile_byte_offset + line_offset];
                    let p1 = self.vram[tile_byte_offset + line_offset + 1];
                    let p2 = self.vram[tile_byte_offset + line_offset + 16];
                    let p3 = self.vram[tile_byte_offset + line_offset + 17];
                    let pal_base = (palette_idx * 16) & 0xFF;

                    for dx in 0..count {
                        let tx = in_tile_x_start + dx;
                        let bit_shift = if h_flip { tx } else { 7 - tx };
                        let color_idx = (((p3 >> bit_shift) & 1) << 3)
                            | (((p2 >> bit_shift) & 1) << 2)
                            | (((p1 >> bit_shift) & 1) << 1)
                            | ((p0 >> bit_shift) & 1);
                        if color_idx > 0 {
                            self.framebuffer[fb_offset + x + dx] = self.cgram_rgba[(pal_base + color_idx as usize) & 0xFF];
                            self.main_layer[x + dx] = bg_idx as u8;
                        }
                    }
                }
            } else {
                let tile_byte_offset = (char_base_bytes + tile_num * 16) & 0xFFFF;
                if tile_byte_offset + line_offset + 1 < self.vram.len() {
                    let p0 = self.vram[tile_byte_offset + line_offset];
                    let p1 = self.vram[tile_byte_offset + line_offset + 1];
                    let pal_base = (palette_idx * 4) & 0xFF;

                    for dx in 0..count {
                        let tx = in_tile_x_start + dx;
                        let bit_shift = if h_flip { tx } else { 7 - tx };
                        let color_idx = (((p1 >> bit_shift) & 1) << 1) | ((p0 >> bit_shift) & 1);
                        if color_idx > 0 {
                            self.framebuffer[fb_offset + x + dx] = self.cgram_rgba[(pal_base + color_idx as usize) & 0xFF];
                            self.main_layer[x + dx] = bg_idx as u8;
                        }
                    }
                }
            }

            x += count;
        }
    }

    fn render_sprites_scanline(&mut self, y: usize, fb_offset: usize, min_prio: u8, max_prio: u8) {
        let sprite_base_bytes = ((self.obsel & 0x07) as usize) << 14;
        let name_gap_bytes = (((self.obsel >> 3) & 0x03) as usize) << 13;
        let (small_sz, large_sz) = match (self.obsel >> 5) & 0x07 {
            0 => (8, 16),
            1 => (8, 32),
            2 => (8, 64),
            3 => (16, 32),
            4 => (16, 64),
            5 => (32, 64),
            _ => (16, 32),
        };

        for i in (0..128).rev() {
            let oam_idx = i * 4;
            let attr = self.oam[oam_idx + 3];
            let prio = (attr >> 4) & 0x03;
            if prio < min_prio || prio > max_prio {
                continue;
            }

            let hi_byte = self.oam[512 + (i >> 2)];
            let hi_shift = (i & 3) * 2;
            let x_msb = ((hi_byte >> hi_shift) & 1) as i32;
            let is_large = ((hi_byte >> (hi_shift + 1)) & 1) != 0;
            let spr_size = if is_large { large_sz } else { small_sz };

            let mut spr_x = (self.oam[oam_idx] as i32) | (x_msb << 8);
            if spr_x >= 256 {
                spr_x -= 512;
            }
            let spr_y = ((self.oam[oam_idx + 1] as usize) + 1) & 0xFF;

            let dy = (y.wrapping_sub(spr_y)) & 0xFF;
            if dy >= spr_size {
                continue;
            }

            let tile_base = (self.oam[oam_idx + 2] as usize) | (((attr & 0x01) as usize) << 8);
            let palette = ((attr >> 1) & 0x07) as usize + 8;
            let h_flip = (attr & 0x40) != 0;
            let v_flip = (attr & 0x80) != 0;

            let actual_dy = if v_flip { spr_size - 1 - dy } else { dy };
            let sub_tile_y = actual_dy / 8;
            let in_spr_y = actual_dy % 8;
            let line_offset = in_spr_y * 2;

            for dx in 0..spr_size {
                let actual_x = spr_x + (dx as i32);
                if actual_x >= 0 && actual_x < SCREEN_WIDTH as i32 {
                    let actual_dx = if h_flip { spr_size - 1 - dx } else { dx };
                    let sub_tile_x = actual_dx / 8;
                    let in_spr_x = actual_dx % 8;

                    let tile_num = (tile_base & 0x100)
                        | (((tile_base & 0xFF) + sub_tile_y * 16 + sub_tile_x) & 0xFF);
                    let name_table_offset = if (tile_num & 0x100) != 0 { name_gap_bytes } else { 0 };
                    let tile_offset = (sprite_base_bytes + name_table_offset + (tile_num & 0xFF) * 32) & 0xFFFF;

                    if tile_offset + line_offset + 17 < self.vram.len() {
                        let p0 = self.vram[tile_offset + line_offset];
                        let p1 = self.vram[tile_offset + line_offset + 1];
                        let p2 = self.vram[tile_offset + line_offset + 16];
                        let p3 = self.vram[tile_offset + line_offset + 17];

                        let bit_shift = 7 - in_spr_x;
                        let color_idx = (((p3 >> bit_shift) & 1) << 3)
                            | (((p2 >> bit_shift) & 1) << 2)
                            | (((p1 >> bit_shift) & 1) << 1)
                            | ((p0 >> bit_shift) & 1);

                        if color_idx > 0 {
                            let cgram_idx = (palette * 16 + color_idx as usize) & 0xFF;
                            self.framebuffer[fb_offset + actual_x as usize] = self.cgram_rgba[cgram_idx];
                            self.main_layer[actual_x as usize] = if palette >= 12 { 4 } else { 6 };
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode7_identity_renders_tile_pixel() {
        let mut ppu = Ppu::new();
        ppu.write_reg(0x2100, 0x0F); // Brilho máximo, Force Blank OFF
        ppu.write_reg(0x2105, 0x07); // Mode 7
        ppu.write_reg(0x212C, 0x01); // BG1 ativo

        // Matriz identidade: A = 1.0 (0x0100), D = 1.0 (0x0100)
        ppu.write_reg(0x211B, 0x00);
        ppu.write_reg(0x211B, 0x01);
        ppu.write_reg(0x211E, 0x00);
        ppu.write_reg(0x211E, 0x01);

        // CGRAM[1] = vermelho puro (BGR555 = 0x001F)
        ppu.write_reg(0x2121, 1);
        ppu.write_reg(0x2122, 0x1F);
        ppu.write_reg(0x2122, 0x00);

        // Tilemap[0] = tile 2 (low byte)
        ppu.vram[0] = 2;
        // Tile 2 pixel (0, 0) = cor 1 (high byte)
        ppu.vram[(2 * 64) * 2 + 1] = 1;

        ppu.render_scanline(0);
        assert_eq!(ppu.framebuffer[0], 0xFF0000FF); // R=255, G=0, B=0, A=255
    }

    #[test]
    fn vmain_address_remapping_8bit() {
        let mut ppu = Ppu::new();
        ppu.write_reg(0x2115, 0x04); // Remap 8-bit, increment 1 on $2118
        ppu.write_reg(0x2116, 0x01); // vmadd = 0x0001 -> remapped = 0x0008
        ppu.write_reg(0x2117, 0x00);
        ppu.write_reg(0x2118, 0xAB);
        assert_eq!(ppu.vram[0x0008 * 2], 0xAB);
    }

    #[test]
    fn mode3_8bpp_renders_tile_pixel() {
        let mut ppu = Ppu::new();
        ppu.write_reg(0x2100, 0x0F); // Brilho máximo
        ppu.write_reg(0x2105, 0x03); // Mode 3 (BG1 8bpp)
        ppu.write_reg(0x212C, 0x01); // BG1 ativo

        // CGRAM[0x85] = verde puro (BGR555 = 0x03E0)
        ppu.write_reg(0x2121, 0x85);
        ppu.write_reg(0x2122, 0xE0);
        ppu.write_reg(0x2122, 0x03);

        // Tilemap[0] = tile 1
        ppu.vram[0] = 1;
        // Tile 1 (8bpp = 64 bytes/tile, offset 64) pixel (0,0) = 0x85 (bits 7, 2, 0 -> bitplanes 7, 2, 0)
        ppu.vram[64] = 0x80;      // plane 0
        ppu.vram[64 + 16] = 0x80; // plane 2
        ppu.vram[64 + 48] = 0x80; // plane 6? Wait: bit 7 is plane 7 (offset 49)!
        ppu.vram[64 + 48] = 0x00;
        ppu.vram[64 + 49] = 0x80; // plane 7

        ppu.render_scanline(0);
        assert_eq!(ppu.framebuffer[0], 0xFF00FF00); // R=0, G=255, B=0, A=255
    }

    #[test]
    fn color_math_half_add_blends_fixed_color() {
        let mut ppu = Ppu::new();
        ppu.write_reg(0x2100, 0x0F); // Brilho máximo
        ppu.write_reg(0x212C, 0x00); // Apenas Backdrop
        // Backdrop CGRAM[0] = vermelho puro (R=255, G=0, B=0)
        ppu.write_reg(0x2121, 0);
        ppu.write_reg(0x2122, 0x1F);
        ppu.write_reg(0x2122, 0x00);

        // COLDATA = azul puro (B=31 -> 255)
        ppu.write_reg(0x2132, 0x80 | 31);
        // CGADSUB = half add (0x40) no Backdrop (0x20)
        ppu.write_reg(0x2131, 0x60);

        ppu.render_scanline(0);
        // (255 + 0)/2 = 127 (0x7F), G = 0, B = (0 + 255)/2 = 127 (0x7F)
        assert_eq!(ppu.framebuffer[0], 0xFF7F007F);
    }

    #[test]
    fn bg_scroll_preserves_fine_low_bits() {
        let mut ppu = Ppu::new();

        // BG1HOFS = $0125 (bits baixos = 5)
        ppu.write_reg(0x210D, 0x25);
        ppu.write_reg(0x210D, 0x01);
        assert_eq!(ppu.bg_hofs[0], 0x0125);

        // BG1VOFS = $0003 (bits baixos = 3, não devem ser zerados)
        ppu.write_reg(0x210E, 0x03);
        ppu.write_reg(0x210E, 0x00);
        assert_eq!(ppu.bg_vofs[0], 0x0003);

        // Bits acima de 10-bit são ignorados (0x03FF)
        ppu.write_reg(0x210D, 0xFF);
        ppu.write_reg(0x210D, 0xFF);
        assert_eq!(ppu.bg_hofs[0], 0x03FF);
        ppu.write_reg(0x210E, 0xFF);
        ppu.write_reg(0x210E, 0xFF);
        assert_eq!(ppu.bg_vofs[0], 0x03FF);
    }
}
