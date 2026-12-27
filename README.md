# Mi biblioteca

[![CI](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml/badge.svg)](https://github.com/Tarusito/rust-library-app/actions/workflows/ci.yml)

Aplicación de escritorio para Windows y macOS escrita en Rust con egui y eframe.

Escribe un título y pulsa **Añadir** o **Enter**. Marca la casilla de un libro cuando lo termines para actualizar el progreso. **Quitar** elimina ese título de la lista. Los datos se guardan en el equipo al cerrar la ventana y se recuperan al volver a abrirla.

## Ejecutar en local

Instala [Rust estable con rustup](https://rustup.rs/). En Windows usa la cadena de herramientas MSVC con las herramientas de compilación de Visual Studio para C++ y el SDK de Windows. En macOS instala las herramientas de línea de comandos de Xcode con `xcode-select --install`.

```sh
git clone https://github.com/Tarusito/rust-library-app.git
cd rust-library-app
cargo run --locked
```

Para generar un ejecutable optimizado, ejecuta `cargo build --release --locked` en el sistema de destino. El binario se crea en `target/release/` con el nombre `rust-library-app.exe` en Windows y `rust-library-app` en macOS.

## Desarrollo

La interfaz y el guardado local están en [src/main.rs](src/main.rs). Las reglas de la biblioteca y sus pruebas están en [src/library.rs](src/library.rs).

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

GitHub Actions ejecuta estas comprobaciones en Windows y macOS con cada push y cada pull request. Las pruebas unitarias validan la lógica de la lista. Para comprobar el guardado manualmente, añade un libro, márcalo como leído, cierra la ventana y vuelve a abrirla.
