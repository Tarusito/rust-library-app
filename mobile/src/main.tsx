import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import { onAuthStateChanged, signInWithEmailAndPassword, signOut, type User } from 'firebase/auth'
import { LogOut, RefreshCw, ScanBarcode, Search, X, BookOpen, WifiOff } from 'lucide-react'
import {
  auth,
  cached,
  forget,
  refresh,
  normalize,
  isbn,
  signature,
  type Book,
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
            Usa tu cuenta de consulta. La biblioteca queda disponible sin conexión en este teléfono
            hasta que cierres sesión.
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
function Tag({ read }: { read: boolean }) {
  return <span className={read ? 'tag tag-read' : 'tag'}>{read ? 'Leído' : 'Por leer'}</span>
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
          <Tag read={b.read} />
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
function Catalog({ user }: { user: User }) {
  const [data, setData] = useState<Snapshot>(),
    [status, setStatus] = useState('Actualizando…'),
    [busy, setBusy] = useState(false)
  const [query, setQuery] = useState(''),
    [filter, setFilter] = useState('Todos'),
    [limit, setLimit] = useState(40)
  const [detail, setDetail] = useState<string>(),
    [camera, setCamera] = useState(false),
    [reload, retry] = useState(0)
  const controller = useRef<AbortController | null>(null)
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
  const code = isbn(query),
    words = normalize(query).split(' ')
  const results = rows.filter(
    ({ b, text }) =>
      (filter === 'Todos' || b.read === (filter === 'Leídos')) &&
      (code ? b.isbn === code : words.every((w) => text.includes(w))),
  )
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
      <section className="tools">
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
      <nav aria-label="Estado de lectura">
        {['Todos', 'Por leer', 'Leídos'].map((f) => (
          <button
            type="button"
            key={f}
            aria-pressed={filter === f}
            onClick={() => {
              setFilter(f)
              setLimit(40)
            }}
          >
            {f}
          </button>
        ))}
      </nav>
      <div className="list">
        {(query || filter !== 'Todos') && (
          <small aria-live="polite">{results.length} resultados</small>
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
                {b.read && <Tag read />}
              </span>
            </button>
          ))}
        </div>
        {results.length > limit && (
          <button type="button" className="more" onClick={() => setLimit((n) => n + 40)}>
            Mostrar más
          </button>
        )}
        {!results.length && !busy && (
          <p>
            {data
              ? 'No hay libros que coincidan. Prueba con otro título o ISBN.'
              : 'No hay una copia disponible en este dispositivo.'}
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
              setFilter('Todos')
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
