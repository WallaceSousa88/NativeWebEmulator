import { defineConfig } from 'vite';

export default defineConfig({
  assetsInclude: ['**/*.wasm'],
  server: {
    port: 5173,
    host: true, // Permite acesso via localhost ou IP local
  },
});
