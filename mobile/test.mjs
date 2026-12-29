import { provision } from './emulator.mjs'
import { chromium, expect } from '@playwright/test'
import { preview } from 'vite'
import { execFileSync } from 'node:child_process'

const { reader, writer, base } = await provision()
execFileSync(process.execPath, ['node_modules/vite/bin/vite.js', 'build', '--mode', 'emulator'], {
  stdio: 'inherit',
})
const server = await preview({
  mode: 'emulator',
  preview: { host: '127.0.0.1', port: 14173, strictPort: true },
})
let browser
try {
  browser = await chromium.launch({ channel: 'chrome' })
  const ctx = await browser.newContext({
    viewport: { width: 390, height: 844 },
    isMobile: true,
    hasTouch: true,
    locale: 'es-ES',
  })
  const page = await ctx.newPage()
  const byName = (name) => page.getByRole('button', { name, exact: true })
  const title = (text) => page.getByText(text, { exact: true })
  const fits = async () =>
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
  let delta = false
  page.on('request', (req) => {
    if (new URL(req.url()).searchParams.get('startAt') === '3') delta = true
  })
  page.on('pageerror', (err) => console.error(err.name))
  // The test never requests access to a physical camera.
  await page.addInitScript(() => {
    navigator.mediaDevices.getUserMedia = async () => {
      const canvas = document.createElement('canvas')
      canvas.width = 640
      canvas.height = 480
      const g = canvas.getContext('2d')
      const bars =
        '10101110110001001010011101111010100111010111101010101110011100101010000110011010011101000100101'
      const draw = () => {
        g.fillStyle = 'white'
        g.fillRect(0, 0, 640, 480)
        g.fillStyle = 'black'
        for (let i = 0; i < bars.length; i++)
          if (bars[i] === '1') g.fillRect(82 + i * 5, 150, 5, 180)
      }
      draw()
      const stream = canvas.captureStream(12)
      const timer = setInterval(() => (stream.active ? draw() : clearInterval(timer)), 80)
      return stream
    }
  })
  await page.goto('http://127.0.0.1:14173')
  await byName('Abrir biblioteca').waitFor({ timeout: 8000 })
  await fits()
  await page.screenshot({ path: 'test-results/login.png' })
  await page.getByLabel('Correo electrónico').fill(reader.email)
  await page.getByLabel('Contraseña').fill(reader.password)
  await byName('Abrir biblioteca').click()
  const book = 'El árbol de las palabras'
  await expect(title(book)).toBeVisible({ timeout: 10000 })
  await expect(title('2 en total')).toBeVisible()
  await expect(title('Las islas')).toHaveCount(0)
  await page.screenshot({ path: 'test-results/library.png' })
  await page.setViewportSize({ width: 320, height: 680 })
  await fits()
  const input = page.getByRole('searchbox')
  for (const q of ['arbol', '0-306-40615-2', '9780306406157']) {
    await input.fill(q)
    await expect(title(book)).toBeVisible()
    await expect(title('Viaje al mar')).toHaveCount(0)
  }
  const verdict = page.getByRole('region', { name: 'Respuesta' })
  const says = (text) => expect(verdict.getByRole('heading')).toHaveText(text)
  await says('Sí, lo tienes')
  await expect(verdict).toContainText('Sala 3')
  await input.fill('arbol palabras')
  await says('Sí, lo tienes')
  // One loose word does not settle it.
  await input.fill('arbol')
  await expect(verdict.getByRole('heading')).toHaveCount(0)
  await input.fill('9780306406158')
  await says('Ese ISBN no es válido')
  await input.fill('el quijote')
  await says('No lo tienes')
  await input.fill('9788478886500')
  await says('No lo tienes')
  await expect(verdict).toContainText('Uno de tus libros no tiene ISBN')
  await fits()
  await byName('Buscar por título').click()
  await expect(input).toBeFocused()
  await expect(input).toHaveValue('')
  await byName('Escanear ISBN').click()
  await expect(input).toHaveValue('9780306406157', { timeout: 8000 })
  await says('Sí, lo tienes')
  await page.screenshot({ path: 'test-results/answer.png' })
  await input.fill('')
  await title(book).click()
  await expect(title('Sala 3')).toBeVisible()
  await fits()
  await byName('Cerrar').click()
  const url = base + '/catalog.json?auth=' + writer.idToken
  const { items } = await (await fetch(url)).json()
  const payload = {
    head: { rev: 3, digest: 'next', count: 2, updated: Date.now() },
    'items/a2': { ...items.a2, rev: 3, title: 'Nuevo título' },
  }
  expect(
    (
      await fetch(base + '/catalog.json?auth=' + reader.idToken, {
        method: 'PATCH',
        body: JSON.stringify(payload),
      })
    ).status,
  ).toBe(401)
  expect((await fetch(url, { method: 'PATCH', body: JSON.stringify(payload) })).ok).toBe(true)
  await byName('Actualizar catálogo').click()
  await expect(title('Nuevo título')).toBeVisible()
  expect(delta).toBe(true)
  await page.evaluate(async () => {
    await navigator.serviceWorker.ready
  })
  await ctx.setOffline(true)
  await page.reload()
  await expect(title('Nuevo título')).toBeVisible({ timeout: 10000 })
  await input.fill('9780306406157')
  await says('Sí, lo tienes')
  await expect(verdict).toContainText('Según la copia del')
  await input.fill('arbol')
  await expect(title(book)).toBeVisible()
  page.on('dialog', (d) => d.accept())
  await byName('Cerrar sesión').click()
  await expect(byName('Abrir biblioteca')).toBeVisible()
  expect(
    await page.evaluate(
      async () =>
        new Promise((resolve) => {
          const op = indexedDB.open('keyval-store')
          op.onsuccess = () => {
            const count = op.result.transaction('keyval').objectStore('keyval').count()
            count.onsuccess = () => resolve(count.result)
          }
        }),
    ),
  ).toBe(0)
  console.log(
    'PWA verificada en Chrome. Acceso, búsqueda, respuestas, fichas, cambios, modo avión y borrado local correctos.',
  )
} finally {
  await browser?.close()
  await server.close()
}
