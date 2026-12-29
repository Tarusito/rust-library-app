# Mi biblioteca en el móvil por 0 €

El ordenador es el único sitio donde añades y quitas los libros. Una vez sincronizado, puedes apagarlo. El teléfono consulta la última versión publicada y guarda una copia para buscar sin conexión. Puedes seguir usando la aplicación de escritorio sin configurar Firebase.

## 1. Comprueba la biblioteca local

Cierra la versión anterior y abre **Mi biblioteca** 0.6.0 o posterior. El primer inicio pasa el catálogo vinculado y las altas a SQLite. Si el catálogo original se ha movido, entra en **Datos y copias → Importar catálogo ABIES** y selecciona el archivo. Comprueba el número de ejemplares antes de conectar Firebase.

**Datos y copias → Exportar copia JSON** crea una copia completa que puedes guardar en otro disco. Incluye los registros ABIES originales, la ruta de procedencia, los libros añadidos y el progreso. No contiene la sesión de Firebase. El archivo original de ABIES permanece intacto.

## 2. Crea un proyecto gratuito dedicado a la biblioteca

En la [consola de Firebase](https://console.firebase.google.com/) inicia sesión con la cuenta de Google que administrará el proyecto.

1. Pulsa **Crear proyecto**. Puedes desactivar Google Analytics. Mantén **Spark**, sin vincular ninguna cuenta de facturación. Usa un proyecto nuevo porque la publicación reemplaza las reglas de la base y el sitio predeterminado de Hosting.
2. En **Compilación → Realtime Database** pulsa **Crear base de datos**, elige Europa si está disponible y **modo bloqueado**. Copia su URL raíz completa, por ejemplo `https://mi-proyecto-default-rtdb.europe-west1.firebasedatabase.app`. No hace falta importar el JSON en la consola.
3. En **Authentication → Método de inicio de sesión** activa **Correo electrónico/contraseña**. En **Usuarios → Añadir usuario** crea un usuario con un correo y una contraseña larga. Servirá en el ordenador y en el móvil. Copia su **UID** de la tabla. La app del móvil solo consulta: no tiene ninguna opción para cambiar el catálogo.
4. En la vista general del proyecto registra una aplicación **Web** con el icono **</>**. Puedes omitir la configuración de Hosting del asistente de Google. En **Configuración del proyecto → General → Tus aplicaciones → Configuración del SDK** localiza los campos `projectId`, `apiKey` y `appId`. Son valores de configuración del cliente web. No descargues claves de servicio ni certificados privados.

Se usan [Realtime Database](https://firebase.google.com/docs/database/security/rules-conditions), Authentication con contraseña y [Firebase Hosting clásico](https://firebase.google.com/docs/hosting/quickstart). No necesitas App Hosting, Firestore, Storage, Functions, SMS, un dominio de pago ni publicar en tiendas.

## 3. Publica desde el ordenador

Necesitas Node.js 24 LTS y conexión a internet. En una terminal, dentro de la carpeta del repositorio, ejecuta una línea cada vez.

```sh
cd mobile
npm ci
npx firebase login
npm run publish:library
```

Autoriza el inicio de sesión en el navegador con la cuenta de Google que administra el proyecto. El asistente pide, en orden, `projectId`, `apiKey`, `appId`, `databaseURL` y el UID del usuario. Pega solo cada valor, sin comillas. Confirma la publicación escribiendo de nuevo el ID del proyecto. El asistente compila la PWA, publica las reglas y el sitio y muestra la dirección del móvil. Si un paso propone activar Blaze, cancela y revisa que hayas seleccionado los productos indicados.

- Las contraseñas de los usuarios se introducen únicamente al iniciar sesión en las aplicaciones.
- El asistente guarda la configuración en la carpeta `mobile`. Solo la configuración pública web pasa al sitio. La autorización de los datos depende de las reglas de Firebase.
- Si te equivocas en algún campo, ejecuta `npm run configure` y después `npm run publish:library`. Para actualizar la web basta con repetir `npm ci` y `npm run publish:library` desde esa carpeta.
- Si otra persona prepara el escritorio, entrégale la app y `mobile/sync-config.json` por un canal privado. Node y la consola de Firebase solo hacen falta para publicar.

## 4. Conecta tus dispositivos

**Escritorio.** En **Mis libros → Sincronizar móvil → Elegir sync-config.json** selecciona el archivo generado. Verifica el destino, escribe el correo y la contraseña y pulsa **Conectar y sincronizar**. Autoriza el llavero del sistema si lo solicita. Espera al mensaje **Sincronizado** y revisa el recuento. El acceso renovable se guarda en el almacén de credenciales del sistema. Con conexión, los cambios se publican automáticamente. Si cierras antes, se vuelven a comprobar al abrir.

**Móvil.** Abre `https://TU-PROJECT-ID.web.app`, sustituyendo el identificador por el que te mostró el asistente. En Safari de iPhone usa **Compartir → Añadir a pantalla de inicio**. En Chrome de Android usa **Instalar aplicación** o **Añadir a pantalla de inicio**. Abre el icono, entra con el mismo correo y contraseña y espera a que aparezcan los libros. La cámara solo se pide al pulsar el botón del código de barras.

**¿Lo tengo?** Al escanear o buscar un ISBN o un título, el móvil responde **Sí, lo tienes**, con la ubicación o la signatura de cada ejemplar, o **No lo tienes**. Muchos libros no tienen ISBN en el catálogo. Si un ISBN no aparece, compruébalo también por el título.

**Prueba rápida.** Añade un libro en el escritorio, espera al mensaje de sincronización y pulsa la flecha circular del teléfono. Busca su título. Activa el modo avión y vuelve a buscar el título. El móvil comprueba los cambios al abrir, al recuperar la conexión, al volver a primer plano y cada cinco minutos mientras esté visible.

## Qué se conserva y cuánto cuesta

- SQLite y las copias se guardan en la carpeta de datos del usuario. En macOS está en `~/Library/Application Support/Mi-biblioteca/`. Para localizarla en cualquier equipo usa **Datos y copias → Abrir carpeta de copias**. La app actualiza la copia del día al abrir y al guardar. Conserva las 30 últimas fechas con actividad según UTC y hace una copia independiente antes de sustituir la biblioteca.
- Para recuperar todo, selecciona **Datos y copias → Restaurar copia JSON** y confirma el recuento. La restauración reemplaza el catálogo local y, si está conectado, se sincroniza también. Conserva una copia reciente fuera del equipo. Los archivos locales no están cifrados por la aplicación.
- Firebase recibe los datos de consulta, incluidos ISBN, autor, título, editorial, signatura y ubicación. Las notas privadas, precios, rutas y el registro completo de ABIES quedan en el ordenador. Las portadas se piden a Open Library por ISBN o identificador al abrir la ficha. Las imágenes de cámara se procesan en el dispositivo.
- La dirección web es pública. Las reglas permiten entrar solo al usuario autorizado. Cerrar sesión borra la copia del navegador. Si se pierde el teléfono, cambia la contraseña del usuario en Authentication y vuelve a conectar el ordenador. Una copia sin conexión no se borra a distancia. Protege el teléfono con bloqueo de pantalla.
- **Desconectar este equipo** detiene la publicación y conserva los datos remotos. Si la nube contiene una versión distinta a la esperada, la app bloquea la sobrescritura. Utiliza el ordenador principal y la última copia sincronizada. Evita editar desde dos ordenadores.
- En el [plan Spark](https://firebase.google.com/pricing), Realtime Database incluye 1 GB almacenado y 10 GB de descarga mensual. Hosting tiene sus propias cuotas. Las búsquedas y filtros se resuelven localmente. Tras la primera descarga se consulta la versión y se piden los cambios. Revisa **Uso** en la consola. Si se agota una cuota, puede interrumpirse el servicio online hasta que se renueve. Mientras sigas en Spark sin facturación, no hay cargos por exceso. SQLite y las copias locales siguen disponibles.
