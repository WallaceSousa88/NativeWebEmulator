import { readFileSync } from 'fs';

const wasm = readFileSync('./web/public/wasm/snes_core.wasm');
const mod = await WebAssembly.instantiate(wasm, { env: {} });
const exp = mod.instance.exports;

exp.snes_init();

// Cria uma ROM LoROM mínima (32KB = 0x8000 bytes)
const rom = new Uint8Array(0x8000);

// Cabeçalho SNES LoROM fica em 0x7FC0
// Título (21 bytes)
const title = 'TEST ROM             ';
for (let i = 0; i < 21; i++) {
  rom[0x7FC0 + i] = title.charCodeAt(i);
}
// ROM layout: 0x20 = LoROM
rom[0x7FC0 + 0x15] = 0x20;
// Cartridge type: 0x00 = ROM only
rom[0x7FC0 + 0x16] = 0x00;
// ROM size: 0x08 = 256KB ou 0x07 = 128KB
rom[0x7FC0 + 0x17] = 0x08;
// RAM size: 0
rom[0x7FC0 + 0x18] = 0x00;
// Country: 0x01 = USA
rom[0x7FC0 + 0x19] = 0x01;
// Checksum complement & Checksum
rom[0x7FC0 + 0x1C] = 0x00;
rom[0x7FC0 + 0x1D] = 0x00;
rom[0x7FC0 + 0x1E] = 0xFF;
rom[0x7FC0 + 0x1F] = 0xFF;

// Vetores nativos (0x7FE4 - 0x7FEE)
// Vetores de emulação (0x7FF4 - 0x7FFE)
// Reset vector fica em 0x7FFC (little-endian) -> aponta para $8000
const RESET_ADDR = 0x8000;
rom[0x7FFC] = RESET_ADDR & 0xFF;
rom[0x7FFD] = (RESET_ADDR >> 8) & 0xFF;

// Código da ROM a partir de 0x0000 (mapeado para $8000 no SNES LoROM)
// Programa 65c816:
// 78       SEI
// 18       CLC
// FB       XCE
// A9 0F    LDA #$0F
// 8D 00 21 STA $2100  (INIDISP = brilho 15, Force Blank OFF!)
// A9 00    LDA #$00
// 8D 21 21 STA $2121  (CGADD = 0)
// A9 FF    LDA #$FF
// 8D 22 21 STA $2122  (CGDATA low byte)
// A9 03    LDA #$03
// 8D 22 21 STA $2122  (CGDATA high byte -> BGR555 cor)
// 4C 18 80 JMP $8018  (loop infinito)

const code = [
  0x78,             // SEI
  0x18,             // CLC
  0xFB,             // XCE
  0xA9, 0x0F,       // LDA #$0F
  0x8D, 0x00, 0x21, // STA $2100 (INIDISP)
  0xA9, 0x00,       // LDA #$00
  0x8D, 0x21, 0x21, // STA $2121 (CGADD)
  0xA9, 0xFF,       // LDA #$FF
  0x8D, 0x22, 0x21, // STA $2122 (CGDATA)
  0xA9, 0x03,       // LDA #$03
  0x8D, 0x22, 0x21, // STA $2122 (CGDATA)
  0x4C, 0x12, 0x80, // JMP $8012 (loop infinito para o próprio JMP)
];

rom.set(code, 0x0000);

console.log('Alocando memória Wasm para a ROM...');
const ptr = exp.snes_alloc(rom.length);
new Uint8Array(exp.memory.buffer, ptr, rom.length).set(rom);

console.log('Chamando snes_load_rom...');
const status = exp.snes_load_rom(ptr, rom.length);
exp.snes_dealloc(ptr, rom.length);
console.log(`Load status: ${status}`);

console.log(`Reset Vector: $${exp.snes_get_rom_reset_vector().toString(16)}`);
console.log(`PC inicial: $${exp.snes_get_pc().toString(16)}`);
console.log(`INIDISP inicial: 0x${exp.snes_get_inidisp().toString(16)}`);

console.log('Executando 1 frame (snes_step_frame)...');
exp.snes_step_frame();

console.log(`PC pós frame: $${exp.snes_get_pc().toString(16)}`);
console.log(`INIDISP pós frame: 0x${exp.snes_get_inidisp().toString(16)}`);
console.log(`Last Opcode: 0x${exp.snes_get_last_opcode().toString(16)}`);

const fbPtr = exp.snes_get_fb_ptr();
const fb = new Uint8Array(exp.memory.buffer, fbPtr, 16);
console.log('FB primeiros 16 bytes:');
console.log(Array.from(fb).map(b => b.toString(16).padStart(2, '0')).join(' '));
