import { initializeApp, type FirebaseOptions } from 'firebase/app'
import {
  initializeAuth,
  indexedDBLocalPersistence,
  connectAuthEmulator,
  type User,
} from 'firebase/auth'
import { get, set, del } from 'idb-keyval'
declare const __FIREBASE__: FirebaseOptions | null
const cfg = __FIREBASE__
export const auth = cfg
  ? initializeAuth(initializeApp(cfg), { persistence: indexedDBLocalPersistence })
  : null
if (import.meta.env.MODE === 'emulator' && auth)
  connectAuthEmulator(auth, 'http://127.0.0.1:19099', { disableWarnings: true })

export interface Book {
  title: string
  author: string
  publisher: string
  year: string
  code: string
  isbn: string
  edition: string
  collection: string
  language: string
  location: string
  shelf: string
  subtitle: string
  cover?: number
}
export type Snapshot = { rev: number; digest: string; updated: number; books: Record<string, Book> }
const cacheKey = (user: User) => 'catalog-v1:' + cfg?.databaseURL + ':' + user.uid
export const cached = (user: User) => get<Snapshot>(cacheKey(user))
export const forget = (user: User) => del(cacheKey(user))

export async function refresh(
  user: User,
  old: Snapshot | undefined,
  signal: AbortSignal,
): Promise<Snapshot | undefined> {
  const token = await user.getIdToken()
  async function read(path: string, params: Record<string, string> = {}) {
    const u = new URL(cfg!.databaseURL + '/catalog/' + path + '.json')
    u.search = new URLSearchParams({ ...params, auth: token }).toString()
    const res = await fetch(u, {
      signal,
      cache: 'no-store',
      referrerPolicy: 'no-referrer',
      redirect: 'error',
    })
    if ([401, 403].includes(res.status)) throw Error('denied')
    if (!res.ok) throw Error('network')
    return res.json()
  }
  for (let retry = 0; retry < 3; retry++) {
    const head = await read('head')
    if (!head) {
      await forget(user)
      return
    }
    if (old?.digest === head.digest && old?.rev === head.rev) return old
    const delta = old && head.rev > old.rev ? old : undefined
    const books: Record<string, Book> = delta ? { ...delta.books } : {}
    const entries: Record<string, Book & { deleted?: boolean }> = await read(
      'items',
      delta ? { orderBy: '"rev"', startAt: String(delta.rev + 1) } : {},
    )
    for (const [id, value] of Object.entries(entries ?? {})) {
      if (value.deleted) delete books[id]
      else books[id] = value
    }
    if (Object.keys(books).length !== head.count || (await read('head'))?.digest !== head.digest) {
      old = undefined
      continue
    }
    const next = { rev: head.rev, digest: head.digest, updated: head.updated, books }
    if (signal.aborted || user.uid !== auth?.currentUser?.uid) throw Error('cancel')
    await set(cacheKey(user), next)
    return next
  }
  throw Error('retry')
}

export const normalize = (text: string) =>
  text
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim()
export function isbn(text: string) {
  const d = text
    .toUpperCase()
    .replace(/^ISBN(?:-1[03])?:?/, '')
    .replace(/[-=\s–]/g, '')
  if (/^\d{9}[\dX]$/.test(d)) {
    if ([...d].reduce((a, c, i) => a + (c === 'X' ? 10 : Number(c)) * (10 - i), 0) % 11) return ''
    const prefix = '978' + d.slice(0, 9)
    return prefix + digit(prefix)
  }
  return /^(978|979)[0-9]{10}$/.test(d) &&
    !d.startsWith('9790') &&
    Number(d[12]) === digit(d.slice(0, 12))
    ? d
    : ''
}
function digit(d: string) {
  return (10 - ([...d].reduce((a, c, i) => a + Number(c) * (i % 2 ? 3 : 1), 0) % 10)) % 10
}
export function signature(value: string) {
  try {
    return Object.values(JSON.parse(value)).filter(Boolean).join(' ') || ''
  } catch {
    return value
  }
}

export type Row = { id: string; b: Book; text: string }
export type Answer =
  { kind: 'yes'; copies: Row[]; others: Row[] } | { kind: 'no'; code: string } | { kind: 'invalid' }
const sameWords = (text: string) => normalize(text).split(' ').sort().join(' ')

/** Rows that match a query. */
export function find(rows: Row[], query: string) {
  const code = isbn(query)
  if (code) return rows.filter(({ b }) => b.isbn === code)
  const words = normalize(query).split(' ')
  return rows.filter(({ text }) => words.every((w) => text.includes(w)))
}
/** Answers "do I have it?" only when the catalogue settles it. */
export function answer(rows: Row[], hits: Row[], query: string): Answer | undefined {
  const code = isbn(query),
    text = normalize(query)
  if (code) {
    if (!hits.length) return { kind: 'no', code }
    const titles = new Set(hits.map(({ b }) => sameWords(b.title)))
    // The same title may be there under another ISBN, or without one.
    const others = rows.filter(({ b }) => b.isbn !== code && titles.has(sameWords(b.title)))
    return { kind: 'yes', copies: hits, others }
  }
  if (!hits.length) {
    if (/^[\dx\s=–-]+$/i.test(query.trim()) && query.replace(/\D/g, '').length >= 9)
      return { kind: 'invalid' }
    return text.length >= 3 ? { kind: 'no', code: '' } : undefined
  }
  const wanted = sameWords(query)
  let copies = hits.filter(({ b }) => sameWords(b.title) === wanted)
  if (!copies.length) {
    // Two or more words that lead to a single title are as good as the full title.
    const words = text.split(' ')
    const named = hits.filter(({ b }) => {
      const title = normalize(b.title)
      return words.every((w) => title.includes(w))
    })
    if (words.length > 1 && new Set(named.map(({ b }) => sameWords(b.title))).size === 1)
      copies = named
  }
  if (!copies.length) return
  return { kind: 'yes', copies, others: hits.filter((r) => !copies.includes(r)) }
}
