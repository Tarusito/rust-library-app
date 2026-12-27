# Mi biblioteca

[![CI](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml/badge.svg)](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml)

Biblioteca personal para Windows y macOS escrita en Rust con egui. Los libros y su estado de lectura se guardan en el equipo, sin crear una cuenta.

## Añadir un libro

- **Título**. Escribe el nombre, pulsa **Buscar** o Enter y selecciona **Guardar** en la ficha correcta. Una búsqueda por título identifica una obra. Para registrar una edición concreta, usa el ISBN.
- **ISBN**. Introduce 10 o 13 caracteres, con o sin espacios y guiones. Los lectores USB que funcionan como teclado pueden escribir el código directamente en el buscador.
- **Escanear**. Permite el uso de la cámara y centra el código EAN-13 completo en horizontal. Al reconocerlo, la aplicación busca la edición. Pulsa Esc o **Volver a mi lista** para cancelar.
- **Abrir foto**. Elige un JPG, PNG o WebP de hasta 32 megapíxeles con el código enfocado.
- **Añadir a mano**. Rellena el título y, si los tienes, el autor y el ISBN. También funciona sin internet. Si acabas de buscar un ISBN válido, aparecerá ya escrito en la ficha.

La casilla **Leído** actualiza el progreso. **Quitar** retira el libro y **Deshacer** permite recuperar la última eliminación. Los cambios se guardan automáticamente. Se conservan las listas creadas con la versión 0.1.

## Catálogos y privacidad

La aplicación consulta [Open Library por título](https://openlibrary.org/dev/docs/api/search) o [por ISBN](https://openlibrary.org/dev/docs/api/books). Si no hay resultados para el ISBN, **Buscar en ISBN España** permite consultarlo en el [catálogo del Ministerio de Cultura](https://www.cultura.gob.es/cultura/libro/isbn/base-de-datos-de-libros). Esta segunda consulta depende del formato del formulario público del Ministerio.

La cámara y las fotos se procesan en memoria en el dispositivo. Los catálogos reciben únicamente el título o ISBN de la búsqueda y los datos habituales de una solicitud web. No se suben imágenes ni se sincroniza la colección entre ordenadores. No se necesitan claves de API.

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

GitHub Actions ejecuta estas comprobaciones en Windows y macOS con cada push y cada pull request. Para probar también los catálogos con conexión a internet, ejecuta `cargo test --locked -- --include-ignored`. Para probar la cámara física, escanea un ISBN impreso, comprueba los datos, guarda el libro y vuelve a abrir la aplicación.
