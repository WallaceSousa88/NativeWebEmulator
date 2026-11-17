import * as fflate from 'fflate';

// Cria um ZIP em memória contendo uma ROM fictícia
const fakeRom = new Uint8Array(32768);
fakeRom.fill(0xEA); // NOPs

const zipped = fflate.zipSync({
  'game.sfc': fakeRom,
  'readme.txt': new TextEncoder().encode('Instrucoes'),
});

console.log(`ZIP criado com ${zipped.length} bytes`);

// Descompacta
const unzipped = fflate.unzipSync(zipped);
console.log('Arquivos no ZIP:', Object.keys(unzipped));

for (const [name, data] of Object.entries(unzipped)) {
  console.log(`- ${name}: ${data.length} bytes`);
}
