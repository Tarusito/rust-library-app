import { BrowserMultiFormatReader } from '@zxing/browser'
import { BarcodeFormat, DecodeHintType } from '@zxing/library'
import { isbn } from './data'
export async function scan(
  video: HTMLVideoElement,
  signal: AbortSignal,
  found: (s: string) => void,
) {
  const reader = new BrowserMultiFormatReader(
    new Map([[DecodeHintType.POSSIBLE_FORMATS, [BarcodeFormat.EAN_13]]]),
  )
  if (signal.aborted) return
  const controls = await reader.decodeFromConstraints(
    { video: { facingMode: { ideal: 'environment' }, width: { ideal: 1920 } }, audio: false },
    video,
    (r, _, control) => {
      if (!r || signal.aborted) return
      const code = isbn(r.getText())
      if (code) {
        control.stop()
        found(code)
      }
    },
  )
  if (signal.aborted) controls.stop()
  else signal.addEventListener('abort', () => controls.stop(), { once: true })
}
