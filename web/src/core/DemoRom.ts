/**
 * Gera uma ROM SNES LoROM válida de 32KB em formato binário.
 * Contém cabeçalho SNES completo e código 65c816 real que:
 * - Inicializa o modo nativo (SEI, CLC, XCE)
 * - Escreve paletas coloridas na CGRAM ($2121, $2122)
 * - Escreve tiles 4BPP e tilemap BG1 na VRAM ($2115-$2119)
 * - Configura INIDISP para brilho máximo (15) e habilita NMI ($4200)
 * - Roda animação de scroll contínuo e paleta a 60 FPS no NMI Handler
 */
export function createSnesDemoRom(): Uint8Array {
  const rom = new Uint8Array(0x8000); // 32 KB LoROM

  // Cabeçalho SNES LoROM em 0x7FC0
  const title = 'SNES WASM DEMO 60FPS ';
  for (let i = 0; i < 21; i++) {
    rom[0x7FC0 + i] = title.charCodeAt(i);
  }

  rom[0x7FC0 + 0x15] = 0x20; // LoROM
  rom[0x7FC0 + 0x16] = 0x00; // ROM only
  rom[0x7FC0 + 0x17] = 0x08; // 256KB
  rom[0x7FC0 + 0x18] = 0x00; // No RAM
  rom[0x7FC0 + 0x19] = 0x01; // USA / NTSC
  rom[0x7FC0 + 0x1C] = 0x00; // Checksum complement
  rom[0x7FC0 + 0x1D] = 0x00;
  rom[0x7FC0 + 0x1E] = 0xFF; // Checksum
  rom[0x7FC0 + 0x1F] = 0xFF;

  // Vetor de Reset (Modo Emulação) em 0x7FFC -> $8000
  const RESET_ADDR = 0x8000;
  rom[0x7FFC] = RESET_ADDR & 0xFF;
  rom[0x7FFD] = (RESET_ADDR >> 8) & 0xFF;

  // Vetor NMI (Modo Nativo) em 0x7FEA -> $8200
  const NMI_ADDR = 0x8200;
  rom[0x7FEA] = NMI_ADDR & 0xFF;
  rom[0x7FEB] = (NMI_ADDR >> 8) & 0xFF;

  // Vetor NMI (Modo Emulação) em 0x7FFA -> $8200
  rom[0x7FFA] = NMI_ADDR & 0xFF;
  rom[0x7FFB] = (NMI_ADDR >> 8) & 0xFF;

  const bytes: number[] = [];
  const emit = (...b: number[]) => bytes.push(...b);

  // $8000: Boot
  emit(0x78);             // SEI
  emit(0x18);             // CLC
  emit(0xFB);             // XCE (Native mode, M=1, X=1)
  emit(0xA9, 0x8F);       // LDA #$8F
  emit(0x8D, 0x00, 0x21); // STA $2100 (Force Blank ON)

  // CGRAM: Cor 0 (Backdrop azul escuro), Cor 1 (Ciano), Cor 2 (Amarelo), Cor 3 (Magenta)
  emit(0xA9, 0x00, 0x8D, 0x21, 0x21); // CGADD = 0
  emit(0xA9, 0x00, 0x8D, 0x22, 0x21); // C0 low
  emit(0xA9, 0x28, 0x8D, 0x22, 0x21); // C0 high ($2800 = azul escuro)
  emit(0xA9, 0xE0, 0x8D, 0x22, 0x21); // C1 low
  emit(0xA9, 0x7F, 0x8D, 0x22, 0x21); // C1 high ($7FE0 = ciano)
  emit(0xA9, 0xFF, 0x8D, 0x22, 0x21); // C2 low
  emit(0xA9, 0x03, 0x8D, 0x22, 0x21); // C2 high ($03FF = amarelo)
  emit(0xA9, 0x1F, 0x8D, 0x22, 0x21); // C3 low
  emit(0xA9, 0x7C, 0x8D, 0x22, 0x21); // C3 high ($7C1F = magenta)

  // VMAIN = $80 (incremento por word após escrita em $2119)
  emit(0xA9, 0x80, 0x8D, 0x15, 0x21);

  // Escreve Tile #1 (4bpp = 16 words) em VRAM word $0010
  emit(0xA9, 0x10, 0x8D, 0x16, 0x21); // VMADDL = $10
  emit(0xA9, 0x00, 0x8D, 0x17, 0x21); // VMADDH = $00
  // Bitplanes 0 e 1 (8 linhas): borda + xadrez
  const bp01: [number, number][] = [
    [0xFF, 0x00],
    [0x81, 0x3C],
    [0xA5, 0x42],
    [0x99, 0x5A],
    [0x99, 0x5A],
    [0xA5, 0x42],
    [0x81, 0x3C],
    [0xFF, 0x00],
  ];
  for (const [lo, hi] of bp01) {
    emit(0xA9, lo, 0x8D, 0x18, 0x21);
    emit(0xA9, hi, 0x8D, 0x19, 0x21);
  }
  // Bitplanes 2 e 3 (8 words zerados)
  for (let i = 0; i < 8; i++) {
    emit(0xA9, 0x00, 0x8D, 0x18, 0x21);
    emit(0xA9, 0x00, 0x8D, 0x19, 0x21);
  }

  // Preenche Tilemap BG1 em VRAM word $1000 (1024 entries = 32x32)
  emit(0xA9, 0x00, 0x8D, 0x16, 0x21); // VMADDL = $00
  emit(0xA9, 0x10, 0x8D, 0x17, 0x21); // VMADDH = $10

  // Loop 16-bit com X/Y ou dois loops 8-bit (X=32 linhas, Y=32 colunas)
  emit(0xA2, 0x20); // LDX #$20 (32)
  const outerLoopAddr = 0x8000 + bytes.length;
  emit(0xA0, 0x20); // LDY #$20 (32)
  const innerLoopAddr = 0x8000 + bytes.length;
  // Escreve tile #1 alternando com tile #0 (xadrez)
  emit(0x8A);             // TXA
  emit(0x49, 0x00);       // EOR #$00
  emit(0x98);             // TYA
  emit(0x18);             // CLC
  // Usa X ^ Y bit 0 para alternar tile 1 / tile 0
  emit(0x8A);             // TXA
  emit(0x29, 0x01);       // AND #$01
  emit(0x85, 0x02);       // STA $02
  emit(0x98);             // TYA
  emit(0x29, 0x01);       // AND #$01
  emit(0x45, 0x02);       // EOR $02 (0 ou 1)
  emit(0x8D, 0x18, 0x21); // STA $2118 (tile 0 ou 1)
  emit(0xA9, 0x00, 0x8D, 0x19, 0x21); // STA $2119 (palette 0)
  emit(0x88);             // DEY
  const bneInnerOff = (innerLoopAddr - (0x8000 + bytes.length + 2)) & 0xFF;
  emit(0xD0, bneInnerOff); // BNE innerLoop
  emit(0xCA);             // DEX
  const bneOuterOff = (outerLoopAddr - (0x8000 + bytes.length + 2)) & 0xFF;
  emit(0xD0, bneOuterOff); // BNE outerLoop

  // Configura PPU:
  // BG1SC ($2107) = $10 (base = $1000 words, 32x32)
  emit(0xA9, 0x10, 0x8D, 0x07, 0x21);
  // BG12NBA ($210B) = $00 (char base = $0000)
  emit(0xA9, 0x00, 0x8D, 0x0B, 0x21);
  // BGMODE ($2105) = $01 (Mode 1: BG1 4bpp)
  emit(0xA9, 0x01, 0x8D, 0x05, 0x21);
  // TM ($212C) = $01 (BG1 ativo)
  emit(0xA9, 0x01, 0x8D, 0x2C, 0x21);
  // INIDISP ($2100) = $0F (Brilho 15, Force Blank OFF)
  emit(0xA9, 0x0F, 0x8D, 0x00, 0x21);
  // NMITIMEN ($4200) = $81 (NMI + Auto-Joypad)
  emit(0xA9, 0x81, 0x8D, 0x00, 0x42);

  // Loop principal: espera NMI
  const mainLoopAddr = 0x8000 + bytes.length;
  emit(0x4C, mainLoopAddr & 0xFF, (mainLoopAddr >> 8) & 0xFF); // JMP mainLoop

  rom.set(bytes, 0x0000);

  // $8200: NMI Handler
  const nmiCode = [
    0xAD, 0x10, 0x42,       // LDA $4210 (limpa NMI flag)
    0xE6, 0x00,             // INC $00 (contador de frame)
    0xA5, 0x00,             // LDA $00
    0x8D, 0x0D, 0x21,       // STA $210D (BG1HOFS low)
    0xA9, 0x00,             // LDA #$00
    0x8D, 0x0D, 0x21,       // STA $210D (BG1HOFS high)
    0xA5, 0x00,             // LDA $00
    0x4A,                   // LSR A
    0x8D, 0x0E, 0x21,       // STA $210E (BG1VOFS low)
    0xA9, 0x00,             // LDA #$00
    0x8D, 0x0E, 0x21,       // STA $210E (BG1VOFS high)
    // Anima cor 0 (backdrop) suavemente
    0xA9, 0x00, 0x8D, 0x21, 0x21, // CGADD = 0
    0xA5, 0x00, 0x29, 0x1F,       // LDA $00 & 0x1F
    0x8D, 0x22, 0x21,             // CGDATA low
    0xA9, 0x3C, 0x8D, 0x22, 0x21, // CGDATA high
    0x40,                   // RTI
  ];
  rom.set(nmiCode, 0x0200);

  return rom;
}
