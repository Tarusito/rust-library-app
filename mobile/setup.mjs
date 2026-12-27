import { createInterface } from 'node:readline/promises'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'
import { execFileSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

process.chdir(fileURLToPath(new URL('.', import.meta.url)))
const deploy = process.argv.includes('--deploy')
const terminal = createInterface({ input: process.stdin, output: process.stdout })
const ask = async (label) => (await terminal.question(label + ' › ')).trim()
const save = (file, data) =>
  writeFileSync(file, JSON.stringify(data, null, 2) + '\n', { mode: 0o600 })
const validUid = (s) => typeof s === 'string' && /^[a-zA-Z0-9_-]{1,128}$/.test(s)
async function setup() {
  let projectId, apiKey, databaseURL, appId, writer, reader
  const local = 'library.local.json'
  if (deploy && existsSync(local)) {
    ;({ projectId, apiKey, databaseURL, appId, writer, reader } = JSON.parse(
      readFileSync(local, 'utf8'),
    ))
    console.log('Se reutiliza la configuración local. Puedes cambiarla con npm run configure.')
  } else {
    console.log(
      'Usa un proyecto Firebase Spark exclusivo para esta biblioteca. No pegues contraseñas ni claves privadas.',
    )
    projectId = await ask('ID del proyecto (projectId)')
    apiKey = await ask('Clave pública de la aplicación web (apiKey)')
    appId = await ask('ID de la aplicación web (appId)')
    databaseURL = (await ask('URL raíz de Realtime Database (databaseURL)')).replace(/\/+$/, '')
    writer = await ask('UID de la cuenta del escritorio')
    reader = await ask('UID de la cuenta de consulta del móvil')
  }
  if (!/^[a-z][a-z0-9-]{4,28}[a-z0-9]$/.test(projectId)) throw Error('Revisa el ID del proyecto.')
  if (!/^AIza[0-9A-Za-z_-]{30,50}$/.test(apiKey) || !/^1:[0-9]+:web:[a-z0-9]+$/i.test(appId))
    throw Error('Revisa apiKey y appId de la aplicación web.')
  if (
    !/^https:\/\/[a-z0-9-]+(?:\.firebaseio\.com|\.[a-z0-9-]+\.firebasedatabase\.app)$/.test(
      databaseURL,
    ) ||
    ![projectId, projectId + '-default-rtdb'].includes(new URL(databaseURL).hostname.split('.')[0])
  ) {
    throw Error('Usa la URL https de la base predeterminada del proyecto, sin rutas ni parámetros.')
  }
  if (
    !validUid(writer) ||
    !validUid(reader) ||
    writer === reader ||
    [writer, reader].some((s) => ['__WRITER__', '__READER__'].includes(s))
  )
    throw Error('Introduce dos UID distintos de Firebase Authentication.')
  const web = { projectId, apiKey, appId, databaseURL }
  const rules = readFileSync('rules.template.json', 'utf8')
    .replaceAll('__WRITER__', writer)
    .replaceAll('__READER__', reader)
  save(local, { ...web, writer, reader })
  save('public/config.json', web)
  save('sync-config.json', { apiKey, databaseUrl: databaseURL, writer })
  save('rules.live.json', JSON.parse(rules))
  console.log('Configuración preparada en ' + process.cwd() + ' para ' + projectId + '.')
  if (!deploy) return
  console.log(
    'Se reemplazarán las reglas de Realtime Database y el sitio de Hosting predeterminado del proyecto ' +
      projectId +
      '.',
  )
  if ((await ask('Escribe el ID del proyecto para publicar')) !== projectId)
    throw Error('Publicación cancelada.')
  terminal.close()
  execFileSync(process.execPath, [process.env.npm_execpath, 'run', 'build'], { stdio: 'inherit' })
  execFileSync(
    process.execPath,
    [
      'node_modules/firebase-tools/lib/bin/firebase.js',
      'deploy',
      '--only',
      'database,hosting',
      '--project',
      projectId,
    ],
    { stdio: 'inherit' },
  )
  console.log(
    'En Mi biblioteca, abre Sincronizar móvil y elige sync-config.json. En el teléfono abre https://' +
      projectId +
      '.web.app',
  )
}
try {
  await setup()
} catch (error) {
  console.error(error.message)
  process.exitCode = 1
} finally {
  terminal.close()
}
