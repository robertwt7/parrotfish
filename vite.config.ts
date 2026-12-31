import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  root: 'window',
  plugins: [react()],
  clearScreen: false,
  server: { port: 5190, strictPort: true },
  build: { outDir: '../dist/window', emptyOutDir: true, target: ['chrome109', 'safari16'] },
});
