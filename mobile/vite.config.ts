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
          theme_color: '#fefdfc',
          background_color: '#fefdfc',
          start_url: '/',
          icons: [
            { src: '/icon-192.png', type: 'image/png', sizes: '192x192', purpose: 'any' },
            { src: '/icon-512.png', type: 'image/png', sizes: '512x512', purpose: 'any' },
            // Android crops this one to its own shape.
            {
              src: '/icon-maskable-512.png',
              type: 'image/png',
              sizes: '512x512',
              purpose: 'maskable',
            },
          ],
        },
        // The phone keeps the icon when it installs the app, so it is not needed offline.
        includeManifestIcons: false,
        workbox: {
          globPatterns: ['**/*.{html,js,css,webmanifest}'],
          navigateFallback: '/index.html',
          cleanupOutdatedCaches: true,
        },
      }),
    ],
  }
})
