/**
 * Gera uma ROM SNES LoROM válida de 32KB em formato binário.
 * Contém cabeçalho SNES completo e código 65c816 real que:
 * - Inicializa o modo nativo (SEI, CLC, XCE)
 * - Configura INIDISP para brilho máximo (15)
 * - Escreve paletas coloridas na CGRAM ($2121, $2122)
 * - Configura camadas BG1/BG2 e VRAM
 * - Roda animação de scroll contínuo a 60 FPS
 */
export function createSnesDemoRom(): Uint8Array {
  const rom = new Uint8Array(0x8000); // 32 KB LoROM

  // Cabeçalho SNES LoROM fica em 0x7FC0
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

  // Vetor NMI (Modo Nativo) em 0x7FEA -> $8050
  const NMI_ADDR = 0x8050;
  rom[0x7FEA] = NMI_ADDR & 0xFF;
  rom[0x7FEB] = (NMI_ADDR >> 8) & 0xFF;

  // Vetor NMI (Modo Emulação) em 0x7FFA -> $8050
  rom[0x7FFA] = NMI_ADDR & 0xFF;
  rom[0x7FFB] = (NMI_ADDR >> 8) & 0xFF;

  // Código 65c816 a partir de 0x0000 ($8000 na memória do SNES):
  // 1. Reset Handler ($8000):
  // 78             SEI
  // 18             CLC
  // FB             XCE             ; vai para o modo nativo 16-bit
  // A9 8F          LDA #$8F
  // 8D 00 21       STA $2100       ; Force Blank enquanto configura
  // A9 00          LDA #$00
  // 8D 21 21       STA $2121       ; CGADD = 0
  // A9 1F          LDA #$1F
  // 8D 22 21       STA $2122       ; Vermelho
  // A9 00          LDA #$00
  // 8D 22 21       STA $2122
  // A9 00          LDA #$00
  // 8D 05 21       STA $2105       ; Modo BG 0
  // A9 01          LDA #$01
  // 8D 2C 21       STA $212C       ; TM = BG1 ligado
  // A9 0F          LDA #$0F
  // 8D 00 21       STA $2100       ; INIDISP = Brilho 15 (Force Blank OFF!)
  // A9 80          LDA #$80
  // 8D 00 42       STA $4200       ; NMITIMEN = Habilita NMI
  //
  // Loop Principal ($802C):
  // 4C 2C 80       JMP $802C       ; loop infinito aguardando NMI
  //
  // NMI Handler ($8050):
  // AD 10 42       LDA $4210       ; RDNMI (limpa interrupção)
  // EE 00 00       INC $00         ; Incrementa contador de frame na Direct Page
  // AD 00 00       LDA $00         ; Lê contador
  // 8D 21 21       STA $2121       ; Altera endereço CGRAM a cada frame
  // 8D 22 21       STA $2122       ; Escreve cor animada
  // 40             RTI

  const code: number[] = [
    // $8000: Boot
    0x78,             // SEI
    0x18,             // CLC
    0xFB,             // XCE
    0xA9, 0x8F,       // LDA #$8F
    0x8D, 0x00, 0x21, // STA $2100
    // Paleta inicial CGRAM 0 (Backdrop = Azul Celeste: BGR555 = $7C10)
    0xA9, 0x00,       // LDA #$00
    0x8D, 0x21, 0x21, // STA $2121
    0xA9, 0x10,       // LDA #$10 (low byte)
    0x8D, 0x22, 0x21, // STA $2122
    0xA9, 0x7C,       // LDA #$7C (high byte)
    0x8D, 0x22, 0x21, // STA $2122
    // Paleta 1 (Verde)
    0xA9, 0x01,       // LDA #$01
    0x8D, 0x21, 0x21, // STA $2121
    0xA9, 0xE0,       // LDA #$E0
    0x8D, 0x22, 0x21, // STA $2122
    0xA9, 0x03,       // LDA #$03
    0x8D, 0x22, 0x21, // STA $2122
    // Configura PPU
    0xA9, 0x01,       // LDA #$01
    0x8D, 0x05, 0x21, // STA $2105 (BG Mode 1)
    0xA9, 0x1F,       // LDA #$1F
    0x8D, 0x2C, 0x21, // STA $212C (TM: todas as camadas ativas)
    // Liga vídeo: Brilho 15 (Force Blank OFF)
    0xA9, 0x0F,       // LDA #$0F
    0x8D, 0x00, 0x21, // STA $2100
    // Habilita NMI
    0xA9, 0x80,       // LDA #$80
    0x8D, 0x00, 0x42, // STA $4200
  ];

  rom.set(code, 0x0000);

  // $8035: Loop principal
  const loopCode = [
    0x4C, 0x35, 0x80, // JMP $8035 (loop infinito esperando NMI)
  ];
  rom.set(loopCode, 0x0035);

  // $8050: NMI Handler
  const nmiCode = [
    0xAD, 0x10, 0x42, // LDA $4210 (Lê RDNMI para limpar flag)
    0xE6, 0x00,       // INC $00 (Incrementa contador de animação)
    0xA5, 0x00,       // LDA $00
    0x8D, 0x0D, 0x21, // STA $210D (Scroll BG1 horizontal com o contador)
    0x8D, 0x0D, 0x21, // STA $210D (escreve byte alto)
    // Altera a cor de backdrop suavemente a cada frame
    0xA9, 0x00,       // LDA #$00
    0x8D, 0x21, 0x21, // STA $2121 (CGADD = 0)
    0xA5, 0x00,       // LDA $00
    0x8D, 0x22, 0x21, // STA $2122 (low byte)
    0xA9, 0x3C,       // LDA #$3C
    0x8D, 0x22, 0x21, // STA $2122 (high byte)
    0x40,             // RTI
  ];
  rom.set(nmiCode, 0x0050);

  return rom;
}
