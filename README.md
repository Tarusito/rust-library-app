# Mi biblioteca

[![CI](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml/badge.svg)](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml)

Biblioteca personal para Windows y macOS escrita en Rust con egui. Los libros y su estado de lectura se guardan en el equipo, sin crear una cuenta.

## Mis libros

Es la vista inicial. Incluye los libros que has guardado en la app y todos los ejemplares del JSON de ABIES vinculado. Para vincularlo, pulsa **Elegir JSON** y selecciona una lista de registros con el campo `Titulo`. El menú **JSON** permite recargar, cambiar o desvincular el archivo. Filtra por título, autor, editorial o ISBN, incluso sin tildes. Si el filtro no devuelve nada, puedes pasar la consulta a **Buscar libro nuevo**.

Cada ejemplar del JSON ya cuenta como guardado. La app conserva el archivo en modo de lectura, guarda el estado **Leído** por ejemplar en este equipo y mantiene los libros añadidos desde la app al desvincularlo. Si cambias la ruta del JSON, los estados de lectura de ese archivo pueden dejar de aparecer.

## Buscar libro nuevo

Cada consulta por título, ISBN, cámara o foto busca a la vez en la [Biblioteca Nacional de España](https://apidatosabiertos.bne.es/api/) y en **Open Library**. Las etiquetas identifican la fuente de cada resultado. Si ambas devuelven el mismo ISBN y título normalizado, y los años son compatibles, la ficha combina la información y conserva ambas etiquetas. Si falla un servicio puedes seguir usando los resultados del otro.

Puedes usar **Completar ficha** antes de guardar para añadir la signatura, el número de registro, la ubicación u otros datos del ejemplar. Pulsa **Ver ficha** para consultar los datos bibliográficos y de ejemplar. En las fichas del JSON, **Registro original** permite desplegar todos los campos, incluidos los datos anidados de ABIES. **Ver portada en Open Library** solicita la imagen al pulsar el botón, mediante el identificador de portada o el ISBN. La imagen puede corresponder a otra impresión y no todos los libros tienen una.

- **Título**. Escribe el nombre, pulsa **Buscar** o Enter y selecciona **Guardar** en la ficha correcta. Una búsqueda por título identifica una obra. Para registrar una edición concreta, usa el ISBN.
- **ISBN**. Introduce 10 o 13 caracteres, con o sin espacios y guiones. Los lectores USB que funcionan como teclado pueden escribir el código directamente en el buscador.
- **Escanear**. Permite el uso de la cámara y centra el código EAN-13 completo en horizontal dentro del recuadro. En macOS se usan Vision y el lector de barras de Rust sobre los fotogramas a resolución completa. Al reconocerlo, la aplicación busca la edición. Pulsa Esc o **Cancelar** para cancelar.
- **Abrir foto**. Elige un JPG, PNG o WebP de hasta 32 megapíxeles con el código enfocado.
- **Añadir a mano**. Rellena el título y, si los tienes, el autor y el ISBN. También funciona sin internet. Si acabas de buscar un ISBN válido, aparecerá ya escrito en la ficha.

La casilla **Leído** actualiza el progreso. **Quitar** retira un libro añadido desde la app y **Deshacer** permite recuperar la última eliminación. Los cambios se guardan automáticamente. Se conservan las listas creadas con la versión 0.1.

## Catálogos y privacidad

La aplicación consulta [Open Library por título](https://openlibrary.org/dev/docs/api/search) o [por ISBN](https://openlibrary.org/dev/docs/api/books). Si no hay resultados para el ISBN, **Buscar en ISBN España** permite consultarlo en el [catálogo del Ministerio de Cultura](https://www.cultura.gob.es/cultura/libro/isbn/base-de-datos-de-libros). Esta consulta adicional depende del formato del formulario público del Ministerio.

La cámara y las fotos se procesan en memoria en el dispositivo. En la búsqueda local no se envía ninguna consulta. La búsqueda de libros nuevos envía la consulta a los dos catálogos. Las [portadas](https://openlibrary.org/dev/docs/api/covers) se consultan individualmente y se descartan al cerrar la ficha. No se suben imágenes ni se sincroniza la colección entre ordenadores. No se necesitan claves de API.

## Compilar

Instala [Rust estable con rustup](https://rustup.rs/). En Windows usa la cadena MSVC con las herramientas de compilación de Visual Studio para C++ y el SDK de Windows. En macOS instala las herramientas de línea de comandos de Xcode con `xcode-select --install`.

```sh
git clone https://github.com/Tarusito/rust-library-app.git
cd rust-library-app
cargo run --locked
```

- **Windows**. Ejecuta `cargo build --release --locked` para crear `target/release/rust-library-app.exe`.
- **macOS**. Ejecuta `./packaging/macos.sh` para crear `target/release/Mi biblioteca.app` con el permiso de cámara y una firma local. Para abrirla, ejecuta `open "target/release/Mi biblioteca.app"`.

## Pruebas

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

GitHub Actions ejecuta estas comprobaciones en Windows y macOS con cada push y cada pull request. Para probar también los catálogos con conexión a internet, ejecuta `cargo test --locked live_ -- --ignored`. Para verificar todos los registros del archivo vinculado, usa `cargo test --release --locked verify_linked_catalog -- --ignored --nocapture`. En Mac, `cargo test --release --locked physical_preview -- --ignored` enciende la cámara para comprobar cinco fotogramas sin guardar imágenes. Para probar el flujo completo, escanea un ISBN impreso, comprueba los datos, guarda el libro y vuelve a abrir la aplicación.
