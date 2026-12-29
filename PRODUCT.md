# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Una sola persona, familiar de quien desarrolla la aplicación. Es un adulto con soltura en el ordenador y en el móvil. Valora la rapidez y tener todos los datos a mano.

La usa en dos situaciones:

- **En el ordenador, catalogando.** Da de alta libros nuevos por título, ISBN, cámara o foto y completa sus fichas.
- **Fuera de casa, con el móvil.** Comprueba si ya tiene un libro antes de comprarlo o aceptarlo, a menudo con poca cobertura.

## Product Purpose

Mi biblioteca reúne en un solo catálogo los libros de una casa, incluidos los importados de ABIES, el programa de gestión de bibliotecas escolares.

Hay dos tareas principales, confirmadas por el responsable del proyecto:

1. **Saber si ya lo tiene.** Tiene éxito cuando la respuesta a un título o un ISBN llega en segundos, con o sin conexión, y sin dudas entre ediciones o ejemplares.
2. **Catalogar la colección.** Tiene éxito cuando dar de alta un libro exige escribir lo mínimo y la ficha queda lo más completa posible.

Localizar un ejemplar por su ubicación o signatura es una función disponible, pero secundaria. La aplicación no registra lecturas, por decisión del responsable.

## Positioning

Combina en una misma ficha los datos de la Biblioteca Nacional de España, Open Library e ISBN España con el registro original de ABIES, que nunca se modifica. Funciona en local, sin cuenta ni suscripción, y el móvil lleva una copia que se consulta sin conexión.

## Operating Context

- **Escritorio:** aplicación nativa para macOS y Windows escrita en Rust con egui. Es el único sitio donde se añaden, completan o quitan libros.
- **Móvil:** PWA en `mobile/`, instalable en iPhone y Android. Solo consulta, por decisión del responsable: así la base y las copias del ordenador son siempre la versión buena.
- **Entre ambos:** Firebase con el plan gratuito Spark. El escritorio publica y el móvil lee. Es opcional.
- **Entradas:** lector de códigos USB, cámara, fotos del código de barras y archivos JSON de ABIES.
- **Copias:** SQLite en el equipo, copias JSON diarias y exportación completa.

## Capabilities and Constraints

- **Siempre gratis.** Ninguna función puede depender de un servicio de pago, ni ahora ni en el futuro. Requisito confirmado.
- La biblioteca tiene varios miles de ejemplares. Buscar, filtrar y desplazarse deben seguir siendo inmediatos.
- Cerca de la mitad de los ejemplares importados no tiene ISBN. Ninguna tarea puede darlo por hecho.
- Puede haber varios ejemplares del mismo título. Se distinguen por su número y no se fusionan.
- Lo que añaden los catálogos completa la ficha y nunca sustituye lo que ya había.
- Las notas, los importes y el registro completo de ABIES no salen del ordenador.
- Consultar los catálogos o descargar portadas de los libros guardados requiere una acción o un permiso de la persona.
- Google Books queda descartado sin una clave de API propia, porque su cuota sin clave es cero.
- **Términos:** ejemplar, signatura, ubicación, número de registro y ficha.
- **Sobre la plataforma:** se anota `web` por la PWA. El escritorio es nativo con egui y no sigue las convenciones de iOS ni de Android.

Sin decidir:

- Si se incluirá una tipografía propia. Hoy se usa la del sistema.

## Brand Commitments

- Nombre: Mi biblioteca.
- Idioma: español de España, con tuteo y frases cortas que dicen qué ocurre y qué hacer.

## Evidence on Hand

- Datos reales: el catálogo de la persona, solo en su equipo. No se copia al repositorio, a capturas ni a ejemplos.
- Datos de prueba: ejemplares ficticios en los tests de Rust y en `mobile/emulator.mjs`.
- Portadas: Open Library, según disponibilidad.
- No hay testimonios, métricas de uso ni logotipo. No se inventan.

## Product Principles

1. **Primero, la respuesta.** «¿Lo tengo?» se resuelve antes de mostrar cualquier otra cosa.
2. **Escribir lo mínimo.** Si un catálogo o un código de barras lo sabe, no se le pide a la persona.
3. **Sus datos mandan.** Nada externo sobrescribe, oculta ni publica lo que ya había.
4. **Todos los datos, con orden.** La ficha puede ser larga; lo esencial se ve sin buscar.
5. **Útil sin red y sin factura.** Lo imprescindible funciona sin conexión y a coste cero.
