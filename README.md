# Mi biblioteca

[![CI](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml/badge.svg)](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml)

![La biblioteca en el escritorio y la respuesta «Sí, lo tienes» en el móvil, con libros ficticios](docs/mi-biblioteca.png)

Biblioteca personal para Windows y macOS escrita en Rust con egui. Funciona en local con SQLite y genera copias JSON. Una PWA de consulta opcional permite buscar los libros en el móvil con y sin conexión.

**[Configurar la sincronización y la PWA con Firebase Spark](CONFIGURAR.md)**

## Mis libros

Es la vista inicial. Muestra los libros de pie en un estante que se adapta al ancho de la ventana. Pulsa un libro para abrir su ficha. Incluye las altas de la app y los ejemplares importados de ABIES. **Datos y copias → Importar catálogo ABIES** acepta un JSON con una lista de registros con el campo `Titulo`. Al actualizar desde la versión anterior se migra el catálogo vinculado si está disponible. Los cambios posteriores del fichero de origen requieren una nueva importación. Se conserva el original. Filtra por título, autor, editorial o ISBN, incluso sin tildes. Si el filtro no devuelve nada, puedes pasar la consulta a **Buscar libro nuevo**.

**Mostrar portadas de Open Library** está desactivado al principio. Al activarlo se envía a Open Library el ISBN o el identificador de portada de los libros que aparecen en pantalla. Las imágenes se guardan en la carpeta `portadas` de los datos de la aplicación y no se vuelven a pedir. Open Library limita las consultas de portadas por ISBN, así que las que faltan llegan poco a poco.

**Completar desde los catálogos**, en la ficha de un libro con ISBN, consulta la BNE, Open Library e ISBN España y guarda solo los datos que faltan, como la sinopsis, los temas, el título original o la serie. Nunca sustituye lo que ya había ni modifica el registro original de ABIES.

El menú **Datos y copias** permite exportar y restaurar el catálogo completo, incluidas las altas, y abrir la carpeta de copias automáticas. Para trasladar la biblioteca a otro ordenador usa la copia completa.

## Buscar libro nuevo

Cada consulta por título, ISBN, cámara o foto busca a la vez en la [Biblioteca Nacional de España](https://apidatosabiertos.bne.es/api/) y en **Open Library**. Las etiquetas identifican la fuente de cada resultado. Si ambas devuelven el mismo ISBN y título normalizado, y los años son compatibles, la ficha combina la información y conserva ambas etiquetas. Si falla un servicio puedes seguir usando los resultados del otro.

Puedes usar **Completar ficha** antes de guardar para añadir la signatura, el número de registro, la ubicación u otros datos del ejemplar. Pulsa **Ver ficha** para consultar los datos, agrupados en sinopsis, obra, edición, temas, ejemplar y enlaces. En las fichas del JSON, **Registro original** permite desplegar todos los campos, incluidos los datos anidados de ABIES. La portada de un resultado se carga al mostrarlo. La imagen puede corresponder a otra impresión y no todos los libros tienen una.

- **Título**. Escribe el nombre, pulsa **Buscar** o Enter y selecciona **Guardar** en la ficha correcta. Una búsqueda por título identifica una obra. Para registrar una edición concreta, usa el ISBN.
- **ISBN**. Introduce 10 o 13 caracteres, con o sin espacios y guiones. Los lectores USB que funcionan como teclado pueden escribir el código directamente en el buscador.
- **Escanear**. Permite el uso de la cámara y centra el código EAN-13 completo en horizontal dentro del recuadro. En macOS se usan Vision y el lector de barras de Rust sobre los fotogramas a resolución completa. Al reconocerlo, la aplicación busca la edición. Pulsa Esc o **Cancelar** para cancelar.
- **Abrir foto**. Elige un JPG, PNG o WebP de hasta 32 megapíxeles con el código enfocado.
- **Añadir a mano**. Rellena el título y, si los tienes, el autor y el ISBN. También funciona sin internet. Si acabas de buscar un ISBN válido, aparecerá ya escrito en la ficha.

**Quitar de Mis libros**, en la ficha, retira un libro añadido desde la app y **Deshacer** permite recuperar la última eliminación. Los cambios se guardan automáticamente. Se conservan las listas creadas con la versión 0.1.

## Catálogos y privacidad

La aplicación consulta [Open Library por título](https://openlibrary.org/dev/docs/api/search) o [por ISBN](https://openlibrary.org/dev/docs/api/books). Si no hay resultados para el ISBN, **Buscar en ISBN España** permite consultarlo en el [catálogo del Ministerio de Cultura](https://www.cultura.gob.es/cultura/libro/isbn/base-de-datos-de-libros). Esta consulta adicional depende del formato del formulario público del Ministerio.

La cámara y las fotos se procesan en memoria en el dispositivo. En la búsqueda local no se envía ninguna consulta. La búsqueda de libros nuevos envía la consulta a los dos catálogos. Las [portadas](https://openlibrary.org/dev/docs/api/covers) de tus libros solo se piden si activas la opción o pulsas **Ver portada en Open Library** en una ficha. La sincronización se activa de forma explícita desde **Sincronizar móvil** y publica una selección de campos para consulta. El teléfono no modifica el catálogo.

## Compilar

Instala [Rust estable con rustup](https://rustup.rs/). En Windows usa la cadena MSVC con las herramientas de compilación de Visual Studio para C++ y el SDK de Windows. En macOS instala las herramientas de línea de comandos de Xcode con `xcode-select --install`.

```sh
git clone https://github.com/Tarusito/rust-library-app.git
cd rust-library-app
cargo run --locked
```

- **Windows**. Ejecuta `cargo build --release --locked` para crear `target/release/rust-library-app.exe`.
- **macOS**. Ejecuta `./packaging/macos.sh` para crear `target/release/Mi biblioteca.app` con el permiso de cámara y una firma local. También crea el instalador `target/release/Mi-biblioteca.dmg`, para Mac con chip de Apple si se compila en uno de ellos. Para abrirla, ejecuta `open "target/release/Mi biblioteca.app"`.

## Pruebas

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

GitHub Actions ejecuta estas comprobaciones en Windows y macOS con cada push y cada pull request. Para probar también los catálogos con conexión a internet, ejecuta `cargo test --locked live_ -- --ignored`. Para verificar todos los registros del archivo vinculado, usa `cargo test --release --locked verify_linked_catalog -- --ignored --nocapture`. En Mac, `cargo test --release --locked physical_preview -- --ignored` enciende la cámara para comprobar cinco fotogramas sin guardar imágenes. Para probar el flujo completo, escanea un ISBN impreso, comprueba los datos, guarda el libro y vuelve a abrir la aplicación.

### PWA y Firebase en local

Requiere Node 24, Chrome, Rust y una versión de Java compatible con los emuladores (probado con Java 25). En un entorno de prueba dedicado usa estos comandos. Se crean cuentas y ejemplares ficticios en los emuladores locales. El test reinicia el catálogo de prueba. El lector móvil utiliza vídeo sintético.

```sh
cd mobile
npm ci
npm run build
npx firebase emulators:exec --only auth,database --project demo-biblioteca --config firebase.test.json "npm test"
```
