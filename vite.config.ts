import { defineConfig } from 'vite';
import { seatMap } from './tools/seat-map/index.mjs';
import vue from '@vitejs/plugin-vue';

export default defineConfig({
  plugins: [vue(), seatMap()],
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
  clearScreen: false,
});
