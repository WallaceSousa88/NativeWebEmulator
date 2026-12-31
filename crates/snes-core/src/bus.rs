use crate::cartridge::Cartridge;
use crate::dma::DmaChannel;
use crate::ppu::Ppu;

pub struct Bus {
    pub wram: [u8; 0x20000], // 128 KB WRAM principal
    pub cartridge: Option<Cartridge>,
    pub ppu: Ppu,
    pub dma: [DmaChannel; 8],

    // Registradores de CPU e Interrupções
    pub nmitimen: u8,
    pub nmi_flag: bool,
    pub vblank_flag: bool,
    pub hblank_flag: bool,
    pub timeup_flag: bool,
    pub htime: u16,
    pub vtime: u16,
    pub hdmaen: u8,
    pub joy1_state: u16,
    pub joy_strobe: bool,
    pub joy_shift: u16,

    // WRAM Data Port ($2180-$2183)
    pub wmadd: u32,

    // APU I/O Ports ($2140-$2143)
    // Inicializado com $AA e $BB (SPC700 Boot Handshake obrigatório para jogos comerciais)
    pub apu_ports: [u8; 4],
    pub apu_ipl_state: u8, // 0 = Waiting $CC ($AA/$BB ready), 1 = Uploading ($CC received), 2 = Running
    pub apu_read_count: u8,

    // Hardware Math (Ricoh 5A22 Multiplier / Divider)
    pub wrmpya: u8,
    pub wrmpyb: u8,
    pub wrdiv_dividend: u16,
    pub wrdiv_divisor: u8,
    pub rddiv_quotient: u16,
    pub rdmpy_product_or_remainder: u16,

    pub open_bus: u8,
}

impl Bus {
    pub fn new() -> Self {
        Self {
            wram: [0; 0x20000],
            cartridge: None,
            ppu: Ppu::new(),
            dma: [DmaChannel::new(); 8],

            nmitimen: 0,
            nmi_flag: false,
            vblank_flag: false,
            hblank_flag: false,
            timeup_flag: false,
            htime: 0x01FF,
            vtime: 0x01FF,
            hdmaen: 0,
            joy1_state: 0,
            joy_strobe: false,
            joy_shift: 0,
            wmadd: 0,
            apu_ports: [0xAA, 0xBB, 0x00, 0x00],
            apu_ipl_state: 0,
            apu_read_count: 0,

            wrmpya: 0xFF,
            wrmpyb: 0,
            wrdiv_dividend: 0xFFFF,
            wrdiv_divisor: 0,
            rddiv_quotient: 0,
            rdmpy_product_or_remainder: 0,

            open_bus: 0,
        }
    }

    pub fn reset(&mut self) {
        self.wram.fill(0);
        self.ppu.reset();
        self.dma = [DmaChannel::new(); 8];
        self.nmitimen = 0;
        self.nmi_flag = false;
        self.vblank_flag = false;
        self.hblank_flag = false;
        self.timeup_flag = false;
        self.htime = 0x01FF;
        self.vtime = 0x01FF;
        self.hdmaen = 0;
        self.joy_strobe = false;
        self.joy_shift = 0;
        self.wmadd = 0;
        self.apu_ports = [0xAA, 0xBB, 0x00, 0x00];
        self.apu_ipl_state = 0;
        self.apu_read_count = 0;
        self.wrmpya = 0xFF;
        self.wrmpyb = 0;
        self.wrdiv_dividend = 0xFFFF;
        self.wrdiv_divisor = 0;
        self.rddiv_quotient = 0;
        self.rdmpy_product_or_remainder = 0;
        self.open_bus = 0;
    }

    // =========================================================================
    // Leitura no Espaço de Endereçamento de 24 Bits ($000000 - $FFFFFF)
    // =========================================================================
    pub fn read_u8(&mut self, bank: u8, addr: u16) -> u8 {
        let val = match (bank, addr) {
            // WRAM total mapeada em $7E e $7F (128 KB)
            (0x7E, _) => self.wram[addr as usize],
            (0x7F, _) => self.wram[0x10000 + addr as usize],

            // Bancos $00-$3F e $80-$BF
            (0x00..=0x3F | 0x80..=0xBF, 0x0000..=0x1FFF) => {
                // Espelho dos primeiros 8 KB da WRAM
                self.wram[addr as usize]
            }

            // Registradores PPU ($2100 - $213F)
            (0x00..=0x3F | 0x80..=0xBF, 0x2100..=0x213F) => {
                self.ppu.read_reg(addr)
            }

            // Portas APU I/O ($2140 - $2143)
            (0x00..=0x3F | 0x80..=0xBF, 0x2140..=0x2143) => {
                let idx = (addr - 0x2140) as usize;
                let mut val = self.apu_ports[idx];
                if self.apu_ipl_state == 2 {
                    if idx == 0 {
                        // Após finalizar upload IPL, muitos jogos aguardam $2140 zerar
                        self.apu_read_count = self.apu_read_count.wrapping_add(1);
                        if self.apu_read_count >= 2 {
                            self.apu_ports[0] = 0x00;
                        }
                    } else if idx == 3 && val == 0 {
                        // Alguns drivers SPC700 retornam nibble não-zero em $2143 como heartbeat/ACK
                        val = 0x01;
                    }
                }
                val
            }

            // WRAM Data Port ($2180)
            (0x00..=0x3F | 0x80..=0xBF, 0x2180) => {
                let val = self.wram[(self.wmadd & 0x1FFFF) as usize];
                self.wmadd = (self.wmadd + 1) & 0x1FFFF;
                val
            }

            // Manual Joypad ($4016)
            (0x00..=0x3F | 0x80..=0xBF, 0x4016) => {
                let bit = if (self.joy_shift & 0x8000) != 0 { 1 } else { 0 };
                if !self.joy_strobe {
                    self.joy_shift <<= 1;
                }
                bit
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4017) => 0x00,

            // Registradores de CPU e Controle ($4200 - $421F)
            (0x00..=0x3F | 0x80..=0xBF, 0x4210) => {
                // RDNMI: Lê flag NMI (bit 7) e limpa imediatamente
                let res = if self.nmi_flag { 0x82 } else { 0x02 };
                self.nmi_flag = false;
                res
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4211) => {
                // TIMEUP: IRQ status (bit 7) e limpa
                let res = if self.timeup_flag { 0x80 } else { 0x00 };
                self.timeup_flag = false;
                res
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4212) => {
                // HVBJOY: Status V-Blank (bit 7) e H-Blank (bit 6)
                let mut status = 0;
                if self.vblank_flag { status |= 0x80; }
                if self.hblank_flag { status |= 0x40; }
                status
            }

            // Hardware Math Readouts ($4214 - $4217)
            (0x00..=0x3F | 0x80..=0xBF, 0x4214) => {
                (self.rddiv_quotient & 0xFF) as u8
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4215) => {
                ((self.rddiv_quotient >> 8) & 0xFF) as u8
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4216) => {
                (self.rdmpy_product_or_remainder & 0xFF) as u8
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4217) => {
                ((self.rdmpy_product_or_remainder >> 8) & 0xFF) as u8
            }

            // Auto-Joypad
            (0x00..=0x3F | 0x80..=0xBF, 0x4218) => {
                (self.joy1_state & 0xFF) as u8
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4219) => {
                ((self.joy1_state >> 8) & 0xFF) as u8
            }

            // DMA Registers ($4300 - $437F)
            (0x00..=0x3F | 0x80..=0xBF, 0x4300..=0x437F) => {
                let ch = ((addr >> 4) & 0x07) as usize;
                let reg = (addr & 0x0F) as u8;
                let channel = &self.dma[ch];
                match reg {
                    0x0 => channel.control,
                    0x1 => channel.dest_reg,
                    0x2 => (channel.src_addr & 0xFF) as u8,
                    0x3 => ((channel.src_addr >> 8) & 0xFF) as u8,
                    0x4 => channel.src_bank,
                    0x5 => (channel.byte_count & 0xFF) as u8,
                    0x6 => ((channel.byte_count >> 8) & 0xFF) as u8,
                    _ => self.open_bus,
                }
            }

            // Cartucho (ROM / SRAM)
            _ => {
                if let Some(ref cart) = self.cartridge {
                    cart.read(bank, addr)
                } else {
                    self.open_bus
                }
            }
        };

        self.open_bus = val;
        val
    }

    // =========================================================================
    // Escrita no Espaço de Endereçamento de 24 Bits
    // =========================================================================
    pub fn write_u8(&mut self, bank: u8, addr: u16, val: u8) {
        self.open_bus = val;

        match (bank, addr) {
            // WRAM total em $7E e $7F
            (0x7E, _) => self.wram[addr as usize] = val,
            (0x7F, _) => self.wram[0x10000 + addr as usize] = val,

            // Espelho WRAM
            (0x00..=0x3F | 0x80..=0xBF, 0x0000..=0x1FFF) => {
                self.wram[addr as usize] = val;
            }

            // PPU Registers ($2100 - $213F)
            (0x00..=0x3F | 0x80..=0xBF, 0x2100..=0x213F) => {
                self.ppu.write_reg(addr, val);
            }

            // Portas APU I/O ($2140 - $2143): Máquina de estados do protocolo IPL do SPC700
            (0x00..=0x3F | 0x80..=0xBF, 0x2140..=0x2143) => {
                let idx = (addr - 0x2140) as usize;
                match self.apu_ipl_state {
                    0 => {
                        // Aguardando kickoff $CC em $2140 (enquanto mantém $AA/$BB visível)
                        if idx == 0 && val == 0xCC {
                            self.apu_ports[0] = 0xCC;
                            self.apu_ipl_state = 1;
                        } else if idx >= 2 {
                            self.apu_ports[idx] = val;
                        }
                    }
                    1 => {
                        // Upload IPL em andamento: ecoa $2140..$2143
                        self.apu_ports[idx] = val;
                        if idx == 0 && self.apu_ports[1] == 0x00 && val != 0xCC {
                            // CPU sinalizou execução do código enviado ($2141 == 0)
                            self.apu_ipl_state = 2;
                            self.apu_read_count = 0;
                        }
                    }
                    _ => {
                        // Driver SPC700 rodando: ecoa escrita; se escrever $FF em $2140 com $F0 em $2141, volta ao IPL
                        if idx == 0 && val == 0xFF && self.apu_ports[1] == 0xF0 {
                            self.apu_ports[0] = 0xAA;
                            self.apu_ports[1] = 0xBB;
                            self.apu_ipl_state = 0;
                        } else {
                            self.apu_ports[idx] = val;
                            self.apu_read_count = 0;
                        }
                    }
                }
            }

            // WRAM Data Port ($2180-$2183)
            (0x00..=0x3F | 0x80..=0xBF, 0x2180) => {
                self.wram[(self.wmadd & 0x1FFFF) as usize] = val;
                self.wmadd = (self.wmadd + 1) & 0x1FFFF;
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x2181) => {
                self.wmadd = (self.wmadd & 0x1FF00) | (val as u32);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x2182) => {
                self.wmadd = (self.wmadd & 0x100FF) | ((val as u32) << 8);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x2183) => {
                self.wmadd = (self.wmadd & 0x0FFFF) | (((val as u32) & 0x01) << 16);
            }

            // Joypad Strobe ($4016)
            (0x00..=0x3F | 0x80..=0xBF, 0x4016) => {
                let new_strobe = (val & 0x01) != 0;
                if new_strobe || (self.joy_strobe && !new_strobe) {
                    // Latch joypad 1 (bit 15 = B, bit 14 = Y, ... bit 4 = R)
                    self.joy_shift = self.joy1_state;
                }
                self.joy_strobe = new_strobe;
            }

            // CPU Control & DMA ($4200 - $421F)
            (0x00..=0x3F | 0x80..=0xBF, 0x4200) => {
                self.nmitimen = val;
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4207) => {
                self.htime = (self.htime & 0x0100) | (val as u16);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4208) => {
                self.htime = (self.htime & 0x00FF) | (((val as u16) & 0x01) << 8);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4209) => {
                self.vtime = (self.vtime & 0x0100) | (val as u16);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x420A) => {
                self.vtime = (self.vtime & 0x00FF) | (((val as u16) & 0x01) << 8);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x420C) => {
                self.hdmaen = val;
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4202) => {
                self.wrmpya = val;
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4203) => {
                self.wrmpyb = val;
                self.rdmpy_product_or_remainder = (self.wrmpya as u16) * (self.wrmpyb as u16);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4204) => {
                self.wrdiv_dividend = (self.wrdiv_dividend & 0xFF00) | (val as u16);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4205) => {
                self.wrdiv_dividend = (self.wrdiv_dividend & 0x00FF) | ((val as u16) << 8);
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x4206) => {
                self.wrdiv_divisor = val;
                if val == 0 {
                    self.rddiv_quotient = 0xFFFF;
                    self.rdmpy_product_or_remainder = self.wrdiv_dividend;
                } else {
                    self.rddiv_quotient = self.wrdiv_dividend / (val as u16);
                    self.rdmpy_product_or_remainder = self.wrdiv_dividend % (val as u16);
                }
            }
            (0x00..=0x3F | 0x80..=0xBF, 0x420B) => {
                // MDMAEN: Dispara transferência DMA imediata nos canais ativos
                self.trigger_dma(val);
            }

            // DMA Registers ($4300 - $437F)
            (0x00..=0x3F | 0x80..=0xBF, 0x4300..=0x437F) => {
                let ch = ((addr >> 4) & 0x07) as usize;
                let reg = (addr & 0x0F) as u8;
                let channel = &mut self.dma[ch];
                match reg {
                    0x0 => channel.control = val,
                    0x1 => channel.dest_reg = val,
                    0x2 => channel.src_addr = (channel.src_addr & 0xFF00) | (val as u16),
                    0x3 => channel.src_addr = (channel.src_addr & 0x00FF) | ((val as u16) << 8),
                    0x4 => channel.src_bank = val,
                    0x5 => channel.byte_count = (channel.byte_count & 0xFF00) | (val as u16),
                    0x6 => channel.byte_count = (channel.byte_count & 0x00FF) | ((val as u16) << 8),
                    0x7 => channel.hdma_bank = val,
                    _ => {}
                }
            }

            // Cartucho (SRAM / Mapeador)
            _ => {
                if let Some(ref mut cart) = self.cartridge {
                    cart.write(bank, addr, val);
                }
            }
        }
    }

    #[inline(always)]
    pub fn read_u16(&mut self, bank: u8, addr: u16) -> u16 {
        let low = self.read_u8(bank, addr) as u16;
        let high = self.read_u8(bank, addr.wrapping_add(1)) as u16;
        (high << 8) | low
    }

    #[inline(always)]
    pub fn write_u16(&mut self, bank: u8, addr: u16, val: u16) {
        self.write_u8(bank, addr, (val & 0xFF) as u8);
        self.write_u8(bank, addr.wrapping_add(1), ((val >> 8) & 0xFF) as u8);
    }

    #[inline(always)]
    pub fn read_u24(&mut self, bank: u8, addr: u16) -> (u8, u16) {
        let low = self.read_u8(bank, addr) as u16;
        let high = self.read_u8(bank, addr.wrapping_add(1)) as u16;
        let b = self.read_u8(bank, addr.wrapping_add(2));
        (b, (high << 8) | low)
    }

    // =========================================================================
    // Motor DMA de Uso Geral (Bus A -> Bus B)
    // =========================================================================
    pub fn trigger_dma(&mut self, channel_mask: u8) {
        for ch in 0..8 {
            if (channel_mask & (1 << ch)) == 0 {
                continue;
            }

            let control = self.dma[ch].control;
            let dest_b = 0x2100 | (self.dma[ch].dest_reg as u16);
            let mut src_addr = self.dma[ch].src_addr;
            let src_bank = self.dma[ch].src_bank;
            let count = if self.dma[ch].byte_count == 0 {
                0x10000
            } else {
                self.dma[ch].byte_count as usize
            };

            let step: i32 = match (control >> 3) & 0x03 {
                0 => 1,  // Increment
                2 => -1, // Decrement
                _ => 0,  // Fixed
            };

            let mode = control & 0x07;
            for i in 0..count {
                let current_dest = match mode {
                    0 => dest_b,
                    1 => dest_b + ((i % 2) as u16),
                    2 => dest_b,
                    3 | 7 => dest_b + (((i >> 1) % 2) as u16),
                    _ => dest_b + ((i % 4) as u16),
                };

                // Barramento A -> Barramento B
                if (control & 0x80) == 0 {
                    let byte = self.read_u8(src_bank, src_addr);
                    self.write_u8(0, current_dest, byte);
                } else {
                    let byte = self.read_u8(0, current_dest);
                    self.write_u8(src_bank, src_addr, byte);
                }

                src_addr = ((src_addr as i32) + step) as u16;
            }

            self.dma[ch].src_addr = src_addr;
            self.dma[ch].byte_count = 0;
        }
    }

    pub fn init_hdma(&mut self) {
        for ch in 0..8 {
            if (self.hdmaen & (1 << ch)) == 0 {
                continue;
            }
            self.dma[ch].a2_addr = self.dma[ch].src_addr;
            let bank = self.dma[ch].src_bank;
            let addr = self.dma[ch].a2_addr;
            let count = self.read_u8(bank, addr);
            self.dma[ch].a2_addr = addr.wrapping_add(1);
            self.dma[ch].line_counter = count;
            self.dma[ch].do_transfer = count != 0;
            if (self.dma[ch].control & 0x40) != 0 && count != 0 {
                let ind_addr = self.read_u16(bank, self.dma[ch].a2_addr);
                self.dma[ch].a2_addr = self.dma[ch].a2_addr.wrapping_add(2);
                self.dma[ch].byte_count = ind_addr;
            }
        }
    }

    pub fn step_hdma(&mut self) {
        for ch in 0..8 {
            if (self.hdmaen & (1 << ch)) == 0 {
                continue;
            }
            let lc = self.dma[ch].line_counter;
            if lc == 0 {
                continue;
            }
            let do_transfer = self.dma[ch].do_transfer;
            let control = self.dma[ch].control;
            let indirect = (control & 0x40) != 0;
            let mode = control & 0x07;
            let dest_b = 0x2100 | (self.dma[ch].dest_reg as u16);

            let transfer_len = match mode {
                0 => 1,
                1 | 2 | 6 => 2,
                _ => 4,
            };

            if do_transfer {
                for i in 0..transfer_len {
                    let current_dest = match mode {
                        0 => dest_b,
                        1 => dest_b + ((i % 2) as u16),
                        2 | 6 => dest_b,
                        3 | 7 => dest_b + (((i >> 1) % 2) as u16),
                        _ => dest_b + ((i % 4) as u16),
                    };
                    let byte = if indirect {
                        let b = self.dma[ch].hdma_bank;
                        let a = self.dma[ch].byte_count;
                        self.dma[ch].byte_count = a.wrapping_add(1);
                        self.read_u8(b, a)
                    } else {
                        let b = self.dma[ch].src_bank;
                        let a = self.dma[ch].a2_addr;
                        self.dma[ch].a2_addr = a.wrapping_add(1);
                        self.read_u8(b, a)
                    };
                    self.write_u8(0, current_dest, byte);
                }
            }

            let new_lc = (lc & 0x7F).saturating_sub(1);
            if new_lc == 0 {
                let bank = self.dma[ch].src_bank;
                let addr = self.dma[ch].a2_addr;
                let next_lc = self.read_u8(bank, addr);
                self.dma[ch].a2_addr = addr.wrapping_add(1);
                self.dma[ch].line_counter = next_lc;
                self.dma[ch].do_transfer = next_lc != 0;
                if indirect && next_lc != 0 {
                    let ind_addr = self.read_u16(bank, self.dma[ch].a2_addr);
                    self.dma[ch].a2_addr = self.dma[ch].a2_addr.wrapping_add(2);
                    self.dma[ch].byte_count = ind_addr;
                }
            } else {
                self.dma[ch].line_counter = (lc & 0x80) | new_lc;
                self.dma[ch].do_transfer = (lc & 0x80) != 0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdma_non_repeat_transfers_only_on_first_line() {
        let mut bus = Bus::new();
        // Tabela direta em WRAM ($7E:0000):
        // 0x03 (não-repeat, 3 linhas): transfere 0x05 na linha 0 e mantém nas linhas 1 e 2
        // 0x82 (repeat, 2 linhas): transfere 0x0A na linha 3 e 0x0B na linha 4
        // 0x00: fim da tabela
        let table = [0x03, 0x05, 0x82, 0x0A, 0x0B, 0x00];
        bus.wram[..table.len()].copy_from_slice(&table);

        bus.dma[0].control = 0x00; // Direto, 1 byte por transferência
        bus.dma[0].dest_reg = 0x00; // $2100 INIDISP
        bus.dma[0].src_bank = 0x7E;
        bus.dma[0].src_addr = 0x0000;
        bus.hdmaen = 0x01;

        bus.init_hdma();

        // Linha 0: transfere 0x05
        bus.step_hdma();
        assert_eq!(bus.ppu.inidisp, 0x05);
        assert_eq!(bus.dma[0].a2_addr, 0x0002);

        // Linhas 1 e 2: não-repeat não deve transferir novamente nem avançar o ponteiro
        bus.ppu.inidisp = 0x00;
        bus.step_hdma();
        assert_eq!(bus.ppu.inidisp, 0x00);
        assert_eq!(bus.dma[0].a2_addr, 0x0002);

        bus.step_hdma();
        assert_eq!(bus.ppu.inidisp, 0x00);
        assert_eq!(bus.dma[0].a2_addr, 0x0003); // Leu próximo cabeçalho 0x82

        // Linhas 3 e 4: repeat transfere 0x0A e 0x0B
        bus.step_hdma();
        assert_eq!(bus.ppu.inidisp, 0x0A);
        bus.step_hdma();
        assert_eq!(bus.ppu.inidisp, 0x0B);
        assert_eq!(bus.dma[0].line_counter, 0x00);

        // Linha 5: encerrado
        bus.step_hdma();
        assert_eq!(bus.ppu.inidisp, 0x0B);
        assert_eq!(bus.dma[0].a2_addr, 0x0006);
    }
}
