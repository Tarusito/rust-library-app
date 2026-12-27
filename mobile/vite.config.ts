import { defineConfig } from 'vite'
import { VitePWA } from 'vite-plugin-pwa'
import react from '@vitejs/plugin-react'
import { existsSync, readFileSync } from 'node:fs'

export default defineConfig(({ mode }) => {
  const demo = mode === 'emulator'
  const cfg = demo
    ? { apiKey: 'demo', projectId: 'demo-biblioteca', databaseURL: 'http://127.0.0.1:19000' }
    : existsSync('public/config.json')
      ? JSON.parse(readFileSync('public/config.json', 'utf8'))
      : null
  return {
    define: { __FIREBASE__: JSON.stringify(cfg) },
    build: { outDir: demo ? 'test-results/dist' : 'dist' },
    plugins: [
      react(),
      VitePWA({
        registerType: 'autoUpdate',
        injectRegister: 'script',
        manifest: {
          name: 'Mi biblioteca',
          short_name: 'Biblioteca',
          lang: 'es',
          description: 'Consulta tus libros y escanea un ISBN.',
          display: 'standalone',
          theme_color: '#f8f6ee',
          background_color: '#f8f6ee',
          start_url: '/',
          icons: [192, 512].map((size) => ({
            src: '/icon-' + size + '.png',
            type: 'image/png',
            sizes: size + 'x' + size,
            purpose: 'any maskable',
          })),
        },
        workbox: {
          globPatterns: ['**/*.{html,js,css,png,webmanifest}'],
          navigateFallback: '/index.html',
          cleanupOutdatedCaches: true,
        },
      }),
    ],
  }
})
