import { readFileSync } from 'node:fs'
import { randomUUID } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import assert from 'node:assert/strict'

const base = 'http://127.0.0.1:19000'
const auth = 'http://127.0.0.1:19099/identitytoolkit.googleapis.com/v1/accounts:signUp?key=demo'
const admin = { Authorization: 'Bearer owner' }
const request = async (url, options) => {
  const r = await fetch(url, options)
  if (!r.ok) throw Error('Emulator HTTP ' + r.status + ' ' + (await r.text()).slice(0, 160))
  return r.json()
}
export async function provision() {
  const signup = async () => {
    const email = randomUUID() + '@example.test',
      password = randomUUID()
    const result = await request(auth, {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ email, password, returnSecureToken: true }),
    })
    return { email, password, ...result }
  }
  const writer = await signup(),
    reader = await signup(),
    other = await signup()
  const rules = readFileSync('rules.template.json', 'utf8')
    .replaceAll('__WRITER__', writer.localId)
    .replaceAll('__READER__', reader.localId)
  await request(base + '/.settings/rules.json', { method: 'PUT', body: rules, headers: admin })
  await request(base + '/catalog.json', { method: 'DELETE', headers: admin })
  execFileSync('cargo', ['test', '--release', '--locked', 'emulator_publish', '--', '--ignored'], {
    cwd: '..',
    env: {
      ...process.env,
      TEST_WRITER: writer.localId,
      TEST_EMAIL: writer.email,
      TEST_PASSWORD: writer.password,
    },
    stdio: 'inherit',
  })
  const get = (token) => fetch(base + '/catalog/head.json' + (token ? '?auth=' + token : ''))
  assert.equal((await get()).status, 401)
  assert.equal((await get(other.idToken)).status, 401)
  assert.equal((await get(reader.idToken)).status, 200)
  assert.equal(
    (await fetch(base + '/catalog.json?auth=' + reader.idToken, { method: 'DELETE' })).status,
    401,
  )
  const data = await request(base + '/catalog.json?auth=' + reader.idToken)
  assert.equal(data.head.rev, 2)
  assert.equal(data.items.a1.publisher, 'Norte')
  assert.equal(data.items.a3.deleted, true)
  console.log('Acceso anónimo y ajeno denegado. El móvil puede leer y no puede borrar.')
  return { reader, writer, base }
}
if (process.argv[1]?.endsWith('/emulator.mjs')) await provision()
