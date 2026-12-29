# Diseño: Mi biblioteca

El sistema visual que comparten la aplicación de escritorio y la PWA. Si cambia, cambia en las dos.

## Sistema

- Tema: Ink, de Hallmark. Género editorial, pantallas de aplicación.
- Ejes: papel claro, sans grotesca, acento turquesa. Postura contenida.
- Firma: el estante. Los libros se apoyan en una línea de tinta que recorre toda la fila, sin tarjetas ni sombras.

## Tokens

| Papel | Uso | Web (`mobile/src/tokens.css`) | Escritorio (`src/view.rs`) |
| --- | --- | --- | --- |
| Papel | Fondo | `--color-paper` | `PAPER` 254, 253, 251 |
| Papel 2 y 3 | Botones, encuadernaciones | `--color-paper-2`, `--color-paper-3` | `PAPER_2`, `PAPER_3` |
| Tinta | Títulos, líneas de apertura, acción principal | `--color-ink` | `INK` 13, 13, 13 |
| Tinta suave | Etiquetas y datos secundarios | `--color-muted` | `MUTED` 82, 82, 82 |
| Filete | Separación entre filas | `--color-rule` | `RULE` 219, 219, 216 |
| Turquesa | Solo el foco del teclado y el texto seleccionado | `--color-accent`, `--color-accent-soft` | `ACCENT`, `SELECTED` |

- Letra: la del sistema. Avenir Next en macOS y iOS, Segoe UI en Windows. Títulos en negrita con el espaciado un 2 o 3 % más cerrado.
- Radios: 10 px en controles, 12 px en ventanas, 2 px en las encuadernaciones.

## Reglas

- El color lo ponen las portadas. Sin portada, el libro lleva una encuadernación en blanco, gris o tinta con su título. El mismo título recibe siempre el mismo tono y altura.
- «¿Lo tengo?» se responde antes que nada. **Sí** va en un bloque relleno de tinta y **No** en uno con borde grueso, siempre con icono y texto. Si el catálogo no lo aclara, no se afirma.
- Una sección se abre con una línea de tinta y separa sus filas con filetes.
- Una sola acción principal por pantalla, rellena de tinta. Las demás van con borde.
- Las listas se separan con punto y coma y los datos con coma, nunca con puntos centrados.
- Nada se mueve salvo para indicar un estado.
