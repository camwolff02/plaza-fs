// SPDX-License-Identifier: AGPL-3.0-only
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { svelteTesting } from '@testing-library/svelte/vite';
import { defineConfig, loadEnv } from 'vite';

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, '.', 'VITE_');
  const target = env.VITE_PLAZA_URL;
  return {
    plugins: [svelte(), svelteTesting()],
    clearScreen: false,
    server: {
      port: 1420,
      strictPort: true,
      // Browser dev mode: forward /__plaza to a real node so no CORS setup is needed.
      proxy: target
        ? { '/__plaza': { target, changeOrigin: true, rewrite: (p) => p.replace(/^\/__plaza/, '') } }
        : undefined,
    },
    build: { target: 'safari15', outDir: 'dist' },
    test: {
      environment: 'jsdom',
      setupFiles: ['./src/test-setup.ts'],
      include: ['src/**/*.test.ts'],
    },
  };
});
