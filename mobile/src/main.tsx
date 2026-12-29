import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { onAuthStateChanged, signInWithEmailAndPassword, signOut, type User } from 'firebase/auth'
import { LogOut, RefreshCw, ScanBarcode, Search, X, Check, BookOpen, WifiOff } from 'lucide-react'
import {
  auth,
  cached,
  forget,
  refresh,
  normalize,
  find,
  answer,
  signature,
  type Answer,
  type Book,
  type Row,
  type Snapshot,
} from './data'
import './style.css'

function Brand() {
  return <div className="brand">Mi biblioteca</div>
}
function Login() {
  const [error, setError] = useState(''),
    [busy, setBusy] = useState(false)
  return (
    <section className="login">
      <Brand />
      <h1>
        Tu biblioteca
        <br />
        de bolsillo
      </h1>
      {!auth ? (
        <p>
          Falta conectar la biblioteca a Firebase. Consulta la guía de configuración del escritorio.
        </p>
      ) : (
        <form
          onSubmit={async (e) => {
            e.preventDefault()
            setBusy(true)
            setError('')
            const data = new FormData(e.currentTarget)
            try {
              await signInWithEmailAndPassword(
                auth!,
                String(data.get('email')).trim(),
                String(data.get('password')),
              )
            } catch {
              setError('No se pudo acceder. Comprueba la conexión, el correo y la contraseña.')
              setBusy(false)
            }
          }}
        >
          <label>
            Correo electrónico
            <input name="email" type="email" autoComplete="email" required />
          </label>
          <label>
            Contraseña
            <input name="password" type="password" autoComplete="current-password" required />
          </label>
          {error && <p role="alert">{error}</p>}
          <button className="primary" type="submit" disabled={busy} aria-busy={busy}>
            {busy ? 'Conectando…' : 'Abrir biblioteca'}
          </button>
          <small>
            Usa el mismo correo y contraseña que en el ordenador. La biblioteca queda disponible sin
            conexión en este teléfono hasta que cierres sesión.
          </small>
        </form>
      )}
    </section>
  )
}
function Sheet({
  children,
  close,
  title,
}: {
  children: ReactNode
  close: () => void
  title: string
}) {
  const ref = useRef<HTMLDialogElement>(null)
  useEffect(() => {
    const dialog = ref.current!
    dialog.showModal()
    return () => dialog.close()
  }, [])
  return (
    <dialog ref={ref} aria-label={title} onCancel={close}>
      <header>
        <strong>{title}</strong>
        <button type="button" className="icon" onClick={close} aria-label="Cerrar">
          <X />
        </button>
      </header>
      {children}
    </dialog>
  )
}
function Camera({ choose }: { choose: (s?: string) => void }) {
  const video = useRef<HTMLVideoElement>(null),
    [error, setError] = useState('')
  useEffect(() => {
    const controller = new AbortController()
    import('./scanner')
      .then(({ scan }) => {
        if (!controller.signal.aborted) return scan(video.current!, controller.signal, choose)
      })
      .catch(() =>
        setError('No se pudo abrir la cámara. Revisa el permiso del navegador o escribe el ISBN.'),
      )
    return () => controller.abort()
  }, [])
  return (
    <Sheet title="Escanear ISBN" close={() => choose()}>
      {error ? (
        <p role="alert">{error}</p>
      ) : (
        <>
          <div className="camera">
            <video ref={video} muted playsInline />
          </div>
          <p className="hint">Centra el código de barras completo y mantén el libro quieto.</p>
        </>
      )}
    </Sheet>
  )
}
function Cover({ b }: { b: Book }) {
  const [failed, fail] = useState(false)
  const key = b.cover ? 'id/' + b.cover : b.isbn ? 'isbn/' + b.isbn : ''
  return (
    <div className={'cover ' + tone(b)}>
      {key && !failed ? (
        <img
          onError={() => fail(true)}
          referrerPolicy="no-referrer"
          loading="lazy"
          alt=""
          src={'https://covers.openlibrary.org/b/' + key + '-M.jpg?default=false'}
        />
      ) : (
        <BookOpen aria-hidden />
      )}
    </div>
  )
}
// Bindings without a cover take one of five tones and three heights, always the same per title.
function tone(b: Book) {
  const n = [...b.title].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 9973, 7)
  return 'tone-' + (n % 5) + ' tall-' + (n % 4)
}
function Details({ b, close }: { b: Book; close: () => void }) {
  const labels = [
    ['ISBN', b.isbn],
    ['Editorial', b.publisher],
    ['Año', b.year],
    ['Edición', b.edition],
    ['Colección', b.collection],
    ['Idioma', b.language],
    ['Ejemplar', b.code],
    ['Signatura', signature(b.shelf)],
    ['Ubicación', b.location],
  ]
  return (
    <Sheet title="Ficha del libro" close={close}>
      <div className="info">
        <Cover b={b} />
        <div>
          <h2>{b.title}</h2>
          {b.subtitle && <p className="subtitle">{b.subtitle}</p>}
          <p>{b.author}</p>
        </div>
      </div>
      <dl>
        {labels.map(([k, v]) =>
          v ? (
            <div key={k}>
              <dt>{k}</dt>
              <dd>{v}</dd>
            </div>
          ) : null,
        )}
      </dl>
    </Sheet>
  )
}
const COPIES = 3
function Verdict({
  result,
  query,
  without,
  stale,
  open,
  byTitle,
}: {
  result?: Answer
  query: string
  without: number
  stale: string
  open: (id: string) => void
  byTitle: () => void
}) {
  const yes = result?.kind === 'yes' ? result.copies : []
  const book = yes[0]?.b
  return (
    <section className={result ? 'verdict verdict-' + result.kind : ''} aria-label="Respuesta">
      {/* Always mounted, so that a screen reader announces each new answer. */}
      <div role="status">
        {book && (
          <>
            <h2>
              <Check aria-hidden /> Sí, lo tienes
            </h2>
            <p className="verdict-title">{book.title}</p>
            {book.author && <p>{book.author}</p>}
            {yes.length > 1 && <p>{yes.length.toLocaleString('es-ES')} ejemplares</p>}
          </>
        )}
        {result?.kind === 'no' && (
          <>
            <h2>
              <X aria-hidden /> No lo tienes
            </h2>
            <p>
              {result.code
                ? `Ningún libro tiene el ISBN ${result.code}.`
                : `Ningún libro coincide con «${query.trim()}». Revisa cómo está escrito o prueba con menos palabras.`}
            </p>
            {result.code && without > 0 && (
              <p>
                {without === 1
                  ? 'Uno de tus libros no tiene ISBN. Compruébalo también por el título.'
                  : `${without.toLocaleString('es-ES')} de tus libros no tienen ISBN. Compruébalo también por el título.`}
              </p>
            )}
          </>
        )}
        {result?.kind === 'invalid' && (
          <>
            <h2>Ese ISBN no es válido</h2>
            <p>Falta algún número o hay uno equivocado. Revísalo o escanea el código.</p>
          </>
        )}
        {result && result.kind !== 'invalid' && stale && <p>{stale}</p>}
      </div>
      {result?.kind === 'no' && result.code && without > 0 && (
        <button type="button" className="more" onClick={byTitle}>
          Buscar por título
        </button>
      )}
      {book && (
        <ul>
          {yes.slice(0, COPIES).map(({ id, b }) => {
            const shelf = signature(b.shelf)
            return (
              <li key={id}>
                <button type="button" onClick={() => open(id)}>
                  <span>
                    {/* ABIES often leaves the location empty. The call number is then the way to find it. */}
                    <b>{b.location || (shelf ? `Signatura ${shelf}` : 'Sin signatura')}</b>
                    {b.location && shelf && <span>Signatura {shelf}</span>}
                    <span>
                      {[b.publisher, b.year].filter(Boolean).join(', ')}{' '}
                      {b.code && <span className="code">{b.code}</span>}
                    </span>
                  </span>
                  <u>Ver ficha</u>
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </section>
  )
}
function Catalog({ user }: { user: User }) {
  const [data, setData] = useState<Snapshot>(),
    [status, setStatus] = useState('Actualizando…'),
    [busy, setBusy] = useState(false)
  const [query, setQuery] = useState(''),
    [limit, setLimit] = useState(40)
  const [detail, setDetail] = useState<string>(),
    [camera, setCamera] = useState(false),
    [reload, retry] = useState(0)
  const controller = useRef<AbortController | null>(null)
  const input = useRef<HTMLInputElement>(null),
    top = useRef<HTMLElement>(null)
  async function logout() {
    controller.current?.abort()
    await forget(user)
    await signOut(auth!)
  }
  useEffect(() => {
    const abort = new AbortController()
    controller.current = abort
    let running = false
    async function load() {
      if (running || document.hidden) return
      running = true
      setBusy(true)
      try {
        const local = await cached(user)
        if (abort.signal.aborted) return
        if (local) setData(local)
        const next = await refresh(user, local, abort.signal)
        if (abort.signal.aborted) return
        setData(next)
        setStatus(next ? '' : 'Esperando la primera sincronización')
      } catch (e) {
        if (abort.signal.aborted) return
        if (e instanceof Error && e.message === 'denied') {
          await forget(user)
          setData(undefined)
          setStatus('Esta cuenta no tiene acceso.')
        } else setStatus('Sin conexión o sin actualizar')
      } finally {
        setBusy(false)
        running = false
      }
    }
    void load()
    const timer = setInterval(load, 300000)
    window.addEventListener('online', load)
    document.addEventListener('visibilitychange', load)
    return () => {
      clearInterval(timer)
      abort.abort()
      window.removeEventListener('online', load)
      document.removeEventListener('visibilitychange', load)
    }
  }, [reload, user])
  const rows = useMemo(
    () =>
      Object.entries(data?.books ?? {})
        .map(([id, b]) => ({
          id,
          b,
          text: normalize(
            [
              b.title,
              b.author,
              b.publisher,
              b.isbn,
              b.code,
              b.location,
              b.collection,
              b.subtitle,
              b.year,
              signature(b.shelf),
            ].join(' '),
          ),
        }))
        .sort((a, b) => a.b.title.localeCompare(b.b.title, 'es')),
    [data],
  )
  const hits = useMemo(() => find(rows, query), [rows, query])
  const result = useMemo(
    () => (data && query.trim() ? answer(rows, hits, query) : undefined),
    [data, rows, hits, query],
  )
  const without = useMemo(() => rows.filter(({ b }) => !b.isbn).length, [rows])
  // The answer already shows its first copies. The shelf holds the rest.
  const results: Row[] =
    result?.kind === 'yes' ? [...result.copies.slice(COPIES), ...result.others] : hits
  // Keeps the answer in view when the shelf had been scrolled.
  useEffect(() => {
    const y = top.current ? top.current.offsetTop + top.current.offsetHeight : 0
    if (query && window.scrollY > y) window.scrollTo({ top: y })
  }, [query])
  const date =
    data &&
    new Date(data.updated).toLocaleString('es-ES', { dateStyle: 'short', timeStyle: 'short' })
  return (
    <>
      <header>
        <Brand />
        <button
          type="button"
          className="icon"
          aria-label="Actualizar catálogo"
          disabled={busy}
          onClick={() => retry((v) => v + 1)}
        >
          <RefreshCw className={busy ? 'spin' : ''} />
        </button>
        <button
          type="button"
          className="icon"
          aria-label="Cerrar sesión"
          onClick={() => {
            if (confirm('¿Cerrar sesión y borrar la copia de este móvil?')) void logout()
          }}
        >
          <LogOut />
        </button>
      </header>
      <section className="tools" ref={top}>
        <div className="summary">
          <h1>Mis libros</h1>
          <span>
            <b>{rows.length.toLocaleString('es-ES')}</b> en total
          </span>
        </div>
        <small role="status">
          {status && status.startsWith('Sin ') && <WifiOff size={16} />}
          {status || 'Última sincronización'}
          {date && (status ? '. Copia del ' : ': ') + date}
        </small>
      </section>
      <div className="search">
        <label>
          <Search />
          <input
            ref={input}
            aria-label="Buscar"
            type="search"
            value={query}
            placeholder="Título, autor, ISBN…"
            onChange={(e) => {
              setQuery(e.target.value)
              setLimit(40)
            }}
          />
        </label>
        <button
          type="button"
          className="scan"
          aria-label="Escanear ISBN"
          onClick={() => setCamera(true)}
        >
          <ScanBarcode size={26} />
        </button>
      </div>
      <Verdict
        result={result}
        query={query}
        without={without}
        stale={status && date ? `Según la copia del ${date}.` : ''}
        open={setDetail}
        byTitle={() => {
          setQuery('')
          input.current?.focus()
        }}
      />
      <div className="list">
        {query && results.length > 0 && (
          <small aria-live="polite">
            {result?.kind === 'yes'
              ? 'También coinciden'
              : results.length === 1
                ? '1 resultado'
                : results.length.toLocaleString('es-ES') + ' resultados'}
          </small>
        )}
        <div className="shelf" aria-busy={busy && !data}>
          {!data &&
            busy &&
            Array.from({ length: 9 }, (_, i) => (
              <span className="book" key={i} aria-hidden>
                <span className="stand">
                  <span className={'binding blank tall-' + (i % 4)} />
                </span>
              </span>
            ))}
          {results.slice(0, limit).map(({ id, b }) => (
            <button type="button" className="book" key={id} onClick={() => setDetail(id)}>
              <span className="stand">
                <span className={'binding ' + tone(b)}>
                  <strong>{b.title}</strong>
                </span>
              </span>
              <span className="description">
                <span>{b.author || b.publisher}</span>
                <small>
                  {b.year && <span>{b.year}</span>}
                  {(b.code || b.isbn) && <span>{b.code || b.isbn}</span>}
                </small>
              </span>
            </button>
          ))}
        </div>
        {results.length > limit && (
          <button type="button" className="more" onClick={() => setLimit((n) => n + 40)}>
            Mostrar más
          </button>
        )}
        {!results.length && !busy && !result && (
          <p>
            {!data
              ? 'No hay una copia disponible en este dispositivo.'
              : 'No hay libros que coincidan. Prueba con otro título o ISBN.'}
          </p>
        )}
      </div>
      {detail && data?.books[detail] && (
        <Details b={data.books[detail]} close={() => setDetail(undefined)} />
      )}
      {camera && (
        <Camera
          choose={(s) => {
            setCamera(false)
            if (s) {
              setQuery(s)
              setLimit(40)
            }
          }}
        />
      )}
    </>
  )
}
function App() {
  const [user, setUser] = useState<User | null | undefined>(auth ? undefined : null)
  useEffect(() => {
    if (auth) return onAuthStateChanged(auth, setUser)
  }, [])
  return user === undefined ? <Brand /> : user ? <Catalog key={user.uid} user={user} /> : <Login />
}
createRoot(document.getElementById('root')!).render(<App />)
