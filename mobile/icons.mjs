import { PNG } from 'pngjs'
import { writeFileSync } from 'node:fs'
for (const n of [180, 192, 512]) {
  const png = new PNG({ width: n, height: n })
  for (let i = 0; i < n * n; i++) {
    const x = (((i % n) + 0.5) * 100) / n,
      y = ((Math.floor(i / n) + 0.5) * 100) / n
    const book = (x, y) =>
      Math.hypot(Math.max(0, Math.abs(x) - 3.5), Math.max(0, Math.abs(y) - 21)) <= 2
    const [r, g, b] =
      book(x - 29, y - 50) || book(x - 46, y - 50)
        ? [254, 253, 252]
        : book((x - 67) * 0.96 - (y - 50) * 0.28, (x - 67) * 0.28 + (y - 50) * 0.96)
          ? [134, 222, 214]
          : [13, 13, 13]
    png.data.set([r, g, b, 255], i * 4)
  }
  writeFileSync('public/icon-' + n + '.png', PNG.sync.write(png))
}
