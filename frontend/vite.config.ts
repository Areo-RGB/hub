import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import path from 'path';
import tailwindcss from '@tailwindcss/vite';
import dotenv from 'dotenv';
// Import the package.json to get the version
import { readFileSync } from 'fs';

// Align proxy target with backend (.env lives at repo root; cwd may be frontend/)
dotenv.config({ path: path.resolve(__dirname, '../.env') });
const backendTarget = `http://127.0.0.1:${process.env.PORT || '3000'}`;

// Get package.json version
const packageJson = JSON.parse(readFileSync(path.resolve(__dirname, '../package.json'), 'utf-8'));

// For runtime configuration, we'll always use relative paths
// BASE_PATH will be determined at runtime
const basePath = '';

// https://vitejs.dev/config/
export default defineConfig({
  base: './', // Always use relative paths for runtime configuration
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  define: {
    // Make package version available as global variable
    // BASE_PATH will be loaded at runtime
    'import.meta.env.PACKAGE_VERSION': JSON.stringify(packageJson.version),
  },
  build: {
    sourcemap: true, // Enable source maps for production build
  },
  server: {
    proxy: {
      [`${basePath}/api`]: {
        target: backendTarget,
        changeOrigin: true,
      },
      [`${basePath}/auth`]: {
        target: backendTarget,
        changeOrigin: true,
      },
      [`${basePath}/config`]: {
        target: backendTarget,
        changeOrigin: true,
      },
      [`${basePath}/public-config`]: {
        target: backendTarget,
        changeOrigin: true,
      },
    },
  },
});
