# Rattle Native · TSX, componentes y datos

[English (US)](../en-us/tsx.md) · [Español](../es/tsx.md) · [日本語](../ja/tsx.md) · [한국어](../ko/tsx.md) · [简体中文](../zh-cn/tsx.md) · [繁體中文](../zh-tw/tsx.md)

[Primeros pasos](README.md)

## Compartir el estado entre campos

Los dos campos de [Mirror](../../examples/mirror.tsx) se vinculan a una misma señal de texto. Al editar uno, se actualizan el otro y la etiqueta. Una `key` estable permite identificar cada control desde la terminal.

```tsx
import { App, Button, Input, Text, signal } from "@rattlenative/core";

const word = signal("");

export default (
  <App title="Mirror">
    <Input key="first" bind={word} placeholder="First" />
    <Input key="second" bind={word} placeholder="Second" />
    <Text>Result • {word.value}</Text>
    <Button key="clear" onClick={() => word.clear()}>Clear</Button>
  </App>
);
```

```sh
./rattle-native inspect examples/mirror.tsx "@first=Hello" @clear
```

Comprueba que aparezca `Result • Hello` y que luego se borre el valor. Declara las señales en el nivel superior del módulo. Usa `computed` para calcular valores derivados, como la suma de los puntos de dos equipos.

## Compilar TSX y Tailwind

El verificador de tipos predeterminado es `tsgo`. Configura `RTN_TS_ENGINE=tsrs` para probar la versión en Rust. Ambos usan Node.js durante la compilación. Examina el DSL generado, compila el paquete y ábrelo directamente.

```sh
./rattle-native transpile examples/tailwind.tsx
RTN_TS_ENGINE=tsrs ./rattle-native build examples/tailwind.tsx
./rattle-native run out/tailwind.tsx.rshb
```

Usa cadenas estáticas en `className` y define los colores en [theme.css](../../tsx/theme.css). Las clases de Tailwind compatibles se convierten en estilos nativos. Si alguna clase no es compatible, la compilación falla. Para ejecutar la interfaz no necesitas navegador, JavaScript ni GPUI.

Prueba los [colores semánticos de Tailwind](../../README.md#semantic-tailwind-colors) en la ventana de renderizado por software. Añade `--theme-pair` a ambos comandos y pulsa F6. Cambian el fondo, el texto, el botón y el borde del campo. Un color explícito como `bg-[#0f766e]` se mantiene fijo.

Abre [Studio notes](../../README.md#styled-controls-in-the-software-window) para probar Button, Input, Card y Badge de `@rattlenative/ui`. Usa `--disabled=clear` para ver un botón desactivado. Pega varias líneas en el título para ver el borde de error.

Cambia el tamaño de la ventana del [ejemplo de diseño](../../README.md#responsive-rows-and-measured-labels). El campo ocupa el espacio que deja el botón de ancho fijo. Usa `items-center` para centrar los controles de una fila en vertical y `justify-end` para alinearlos a la derecha. Con `--measure`, `w-fit` mide las etiquetas literales al compilar. Deja que el ancho del texto dinámico sea flexible.

En [Notas de campo](../../examples/wrap.tsx), `flex-wrap` pasa los botones a la línea siguiente cuando falta espacio. Pulsa Mayús+Tab antes de cambiar el tamaño de la ventana para seguir el botón que tiene el foco. En Text, usa `truncate` para una sola línea o de `line-clamp-1` a `line-clamp-6` para limitar el número de líneas. La ventana con renderizado por software reserva esas líneas y conserva el texto completo.

En el [diario de viaje](../../examples/flex.tsx), `flex-1` reparte el espacio a partir de un ancho de contenido de cero, `grow` parte del ancho indicado y `shrink-0` conserva el ancho de la insignia. La ventana interactiva mide la altura de Text con `h-auto` según el ancho disponible. Con `line-clamp-4`, el resumen ocupa de una a cuatro líneas.

En el [resumen del sprint](../../examples/grid.tsx), `grid-cols-1 sm:grid-cols-2 md:grid-cols-3` cambia la distribución a dos y tres columnas cuando la ventana alcanza los 640 y 768 píxeles lógicos de ancho, respectivamente. A los 640, `sm:col-span-full` reserva una fila para la última tarjeta. A los 768, `md:col-span-1` la coloca junto a las otras dos. Escribe una nota y cambia el ancho de la ventana para comprobar que se conservan el borrador y el foco.

En el [espacio de trabajo del equipo](../../examples/shell.tsx), escribe una actualización y amplía la ventana hasta los 768 píxeles lógicos. La barra de herramientas (`md:hidden`) se oculta y aparece la barra lateral (`hidden md:flex`). Selecciona **Preview**, reduce el ancho y elige **Draft** para seguir editando el texto. La insignia usa `hidden sm:block` para aparecer a partir de los 640 píxeles. Los controles ocultos no ocupan espacio y la tecla Tab los omite.

Abre la [bandeja del proyecto](../../examples/inbox.tsx) en la [ventana con renderizado por software](../../README.md#styled-task-inbox) con `--demo-rows=10000`. Busca `10000`, elimina la tarea que aparece, escribe `Review 10000` en **New task** y pulsa Enter. Pulsa F6 para cambiar de tema. La lista usa `gap-3` para separar las filas e `item` para definir el relleno y las esquinas redondeadas. Al cerrar la ventana se descartan los cambios.

Añade `--scroll-area=queue` al comando `rattle-window` para mantener el formulario a la vista. Pulsa Fin antes de seleccionar un campo. La lista muestra la tarea 10 000 y puedes buscar sin volver al principio.

En el [explorador de tareas](../../examples/streams.tsx), envuelve cada lista en un [ScrollArea](../../README.md#independent-lists-with-scrollarea) de `@rattlenative/core`. Usa `flex-1` para ocupar el espacio restante de la columna o `h-32` para fijar la altura. Desplázate por cada panel, abre **Summary** y selecciona **Back to lists**. Cada clave estable permite recuperar la posición de su panel. El filtro solo afecta al panel derecho. Las casillas se sincronizan en ambos.

En el [explorador de libros](../../examples/book-grid.tsx), un `ScrollArea` contiene un único `DataTable` con `paging="sqlite"`. La propiedad `visibleRows` permite mostrar ocho filas bajo el encabezado fijo. La [ventana con renderizado por software](../../README.md#paged-books-with-scrollarea) abre una copia nueva de 100 000 libros de prueba. Haz clic en el título o el número de páginas y pulsa Enter para guardar o Esc para cancelar. Usa **Undo** y **Redo** para deshacer y rehacer los cambios guardados.

En el [registro de estudio](../../examples/session-grid.tsx), usa las [teclas de flecha](../../README.md#keyboard-navigation-in-a-paged-table) para moverte entre celdas. Pulsa Enter para editar **Minutes** y otra vez para guardar. **Session ID** es de solo lectura. Pulsa Tab y busca `Day 07` para encontrar una sesión por el campo de fecha oculto.

Haz clic en un encabezado para ordenar o arrastra la línea divisoria para ajustar el ancho de las columnas vecinas. Para [pegar un rango](../../README.md#sorting-and-pasting-a-range), selecciona las celdas con el ratón o con Mayús y las flechas y pulsa Ctrl+V. En cada fila, separa con tabuladores los valores de las columnas editables. Ctrl+Z deshace todo el lote.

Con el foco en una celda, mantén pulsada Mayús y usa Re Pág, Av Pág, Inicio o Fin para ampliar la selección entre páginas. Ctrl+A selecciona todas las filas que coinciden con el filtro. Ctrl+C copia los valores de las columnas visibles en formato TSV, incluidas las de solo lectura. Si se superan las 1024 filas o 1 MiB, el portapapeles conserva su contenido. Puedes pegar hasta 32 filas seleccionadas a la vez.

Haz clic en **−** en el encabezado o pulsa Ctrl+H para ocultar una columna. Para volver a mostrar todas las columnas, haz clic en **Show all** o pulsa Ctrl+Mayús+H. Las columnas ocultas se omiten al copiar y pegar. Al ocultar una columna se eliminan su filtro y su criterio de ordenación.

Prueba [Project tracker](../../README.md#reordering-and-pinning-columns) con nueve columnas. Arrastra un encabezado o pulsa Ctrl y una flecha horizontal para mover la columna dentro de su grupo. Ctrl+P fija o libera la columna activa. Puedes fijar hasta tres columnas a la izquierda. Mantén pulsada Mayús mientras giras la rueda o arrastra la barra inferior para desplazarte por columnas completas. Al copiar se incluyen las columnas seleccionadas que quedaron fuera de la vista.

Las demos permiten [guardar la disposición y combinar filtros](../../README.md#saving-a-layout-and-combining-filters). Al volver a abrir la misma demo, se recuperan el orden, la visibilidad, la fijación y el ancho de las columnas. Ctrl+Mayús+R restablece la disposición. Las búsquedas, los criterios de ordenación y los filtros solo duran una sesión.

Las demos ejecutan las búsquedas, la ordenación y los filtros en segundo plano. Mientras aparece **Loading…**, la tabla y el recuento muestran el último resultado. Sigue escribiendo para sustituir la búsqueda en curso o pulsa Esc para cancelarla. Espera a que se actualicen los resultados antes de editar las filas.

La búsqueda global comienza tras una pausa de 120 ms al escribir. Pulsa Enter para omitir la espera restante. Si usas un método de entrada con composición, confirma primero el texto.

Pulsa Av Pág varias veces para probar la precarga de filas en la dirección del desplazamiento. Mientras se carga la página, puedes cambiar el destino con la rueda o las teclas de navegación. Pulsa Esc para cancelar el salto.

Pulsa Fin y después Re Pág para recorrer los resultados filtrados desde el final. La [prueba de rendimiento de la paginación](../../format/README.md#measuring-table-paging) mide la proporción de páginas precargadas a tiempo y la espera al cambiar de página.

El [analizador de paginación de SQLite](../../format/README.md#profiling-sorted-sqlite-pages) muestra cuánto tarda una consulta ordenada en devolver la primera fila y cuántas filas candidatas se leen para llenar la página.

La [prueba de rendimiento de los filtros numéricos](../../format/README.md#measuring-numeric-filters) mide por separado el tiempo que tarda la primera aplicación de un filtro en una conexión nueva y el de los cambios posteriores del umbral. Verifica los resultados con consultas SQL independientes.

La [prueba de rendimiento de la primera página](../../format/README.md#measuring-the-first-search-page) comprueba cuándo se pueden reutilizar las filas encontradas durante el recuento de una búsqueda global para mostrar la primera página.

Al buscar uno o dos caracteres en el orden original, el proceso de búsqueda comprueba todas las filas y solo prepara para su visualización el primer bloque de coincidencias. La [prueba de búsquedas cortas](../../format/README.md#measuring-short-searches) compara la latencia y el uso de memoria privada del proceso con la caché de texto activada y desactivada. La caché está desactivada de forma predeterminada.

La [comparación de estrategias](../../format/README.md#comparing-cache-policies) evalúa la creación de la caché en la primera búsqueda, en la segunda o en modo `auto`, que tiene en cuenta el número de filas, el tamaño del texto en minúsculas y el límite de memoria de la caché.

La [prueba de carga de búsquedas cortas](../../format/README.md#stress-testing-short-searches) comprueba el comportamiento con textos largos, columnas ocultas, ediciones sucesivas y búsquedas al alcanzar el límite de la caché.

Con `RTN_TABLE_TEXT_CACHE=incremental`, la [caché experimental](../../format/README.md#incremental-updates-after-a-save) puede actualizar una sola fila al guardar, deshacer o rehacer un cambio en una celda.

La [prueba de edición por lotes](../../format/README.md#chunked-updates-after-a-paste) compara `RTN_TABLE_TEXT_CACHE=chunked` con otras estrategias de actualización de la caché en una tabla de 100 000 filas al pegar 32 filas, deshacer y rehacer. En el modo `chunked`, la caché guarda los identificadores de fila y los desplazamientos en un solo arreglo. Cada bloque de hasta 256 filas tiene su propio búfer de texto.

La [comparación de cachés](../../format/README.md#comparing-batch-cache-policies) abarca textos largos, campos mixtos y el límite de 8 MiB. Algunas tablas solo caben en una de las dos estructuras de caché.

Configura `RTN_TABLE_TEXT_CACHE=adaptive` para probar la política experimental. Da prioridad a los bloques y usa un búfer plano si es la única opción que cabe en el presupuesto. Si ambas opciones superan el límite, recorre los datos sin caché. El comportamiento predeterminado se mantiene. Al construir la caché por bloques, el hilo de trabajo reutiliza un único búfer temporal de hasta 128 KiB y lo libera al terminar el recorrido.

El [experimento de longitud de las filas](../../format/README.md#row-length-distributions) compara la memoria y el tiempo de búsqueda con un búfer plano o por bloques para distintas distribuciones con la misma media.

El [experimento de búsqueda y edición](../../format/README.md#search-and-edit-histories) mide el costo de pasar de un búfer plano a bloques en la primera edición por lotes. Solo la versión de prueba realiza este cambio.

Con `adaptive`, el proceso en segundo plano [agrupa los cambios de varias transacciones](../../format/README.md#combining-committed-row-ids) para actualizar hasta 32 filas distintas, incluidas las que se modifican al deshacer o rehacer. Si una transacción falla, los cambios pendientes anteriores se conservan. Al llegar a 33 filas distintas, se vuelven a cargar los datos.

La [prueba de larga duración de la caché](../../format/README.md#long-running-cache-sessions) mide el uso de memoria en una misma sesión al editar, deshacer, rehacer y sustituir conexiones de lectura repetidamente. Usa `--baseline` para comparar dos versiones de `adaptive` en ambos órdenes y comprobar que cada búsqueda toma la misma decisión de caché y reserva la misma cantidad de bytes.

La [prueba de memoria de las conexiones de lectura](../../format/README.md#measuring-sqlite-reader-memory) comprueba que la conexión de lectura anterior de SQLite se cierre antes de abrir la siguiente.

En Linux, la ventana recibe un aviso en cuanto la página está lista. La [prueba de latencia de entrada](../../format/README.md#measuring-input-to-presentation) compara este mecanismo con el sondeo cada 16 ms y mide cuánto tarda el compositor en mostrar la página tras recibir una pulsación de tecla o un giro de la rueda del ratón.

La [prueba de caché en ventana](../../format/README.md#comparing-cache-policies-in-a-window) compara la latencia de presentación y el uso de memoria privada con la configuración predeterminada y con `adaptive`. Incluye la primera búsqueda, las búsquedas sucesivas, la escritura rápida y las búsquedas después de pegar 32 filas, deshacer y rehacer el cambio.

La [prueba de frecuencia de búsqueda](../../format/README.md#comparing-search-frequency) compara la configuración predeterminada, `second` y `adaptive` en ventanas nuevas con una, dos o tres búsquedas de texto corto. También mide por separado las búsquedas que solo usan FTS5.

La [prueba con varias ventanas](../../format/README.md#measuring-memory-across-open-windows) compara el uso de memoria y la latencia de búsqueda con 1, 4, 8 y 16 ventanas abiertas. Si hay varias, cierra la mitad, repite la búsqueda en las restantes y comprueba que todos los procesos de prueba terminen.

La [prueba del límite de caché de 8 MiB](../../format/README.md#testing-the-8-mib-cache-limit) usa texto multilingüe para comprobar el almacenamiento por bloques y en un búfer único, la vuelta al escaneo y la memoria tras cerrar las ventanas. En un caso, la conversión a minúsculas añade un byte y la reserva por bloques supera el límite.

La [prueba de los asignadores](../../format/README.md#measuring-retained-allocator-pages) comprueba que se liberen todos los bloques si falla la creación de la caché. Mide por separado las asignaciones activas de Rattle, el uso de memoria de SQLite y las páginas privadas que puede liberar cada asignador.

El [experimento de liberación de memoria](../../format/README.md#timing-a-single-release-on-cache-overflow) mide la latencia y el uso de memoria de la primera búsqueda y las siguientes al devolver la memoria sin usar una sola vez tras superar el límite de la caché.

La [comparación de compilaciones](../../format/README.md#comparing-builds-and-deferred-flat-cache-recovery) permite distinguir el efecto de liberar memoria del de cambiar la compilación. También comprueba que, si falla la creación de la caché por bloques, la siguiente búsqueda pueda crearla en un único búfer.

El [experimento del hilo de búsqueda](../../format/README.md#releasing-memory-after-the-worker-confirms-a-failed-build) comprueba que, si falla la creación de la caché, se libere memoria una sola vez y solo cuando las siguientes búsquedas deban escanear la misma instantánea. Si se puede reintentar con un único búfer, se conserva la memoria.

La [prueba de búsquedas simultáneas](../../format/README.md#concurrent-window-searches-under-memory-pressure) inicia la búsqueda en cuatro u ocho ventanas a la vez. Mide el uso de memoria y el tiempo hasta que aparecen los resultados en condiciones normales y bajo presión de memoria.

La [prueba de búsquedas repetidas con distintos límites de memoria](../../format/README.md#repeated-searches-at-different-memory-limits) ejecuta nueve búsquedas por ventana en las mismas ocho ventanas. Compara tres asignaciones de memoria con una ejecución sin límite flexible.

La [prueba con memoria fija por ventana](../../format/README.md#scaling-searches-at-a-fixed-memory-allowance) compara dos tamaños de datos en dos, cuatro y ocho ventanas. Distingue entre descartar la caché por su tamaño estimado y alcanzar el límite durante su creación.

El [diagnóstico de la primera búsqueda](../../format/README.md#diagnosing-the-first-search) repite el mismo binario para medir la variación de los tiempos. Después usa versiones instrumentadas para medir la lectura de SQLite, la creación de la caché y la liberación de memoria.

La [comparación de planes de lectura de SQLite](../../format/README.md#comparing-sqlite-scan-plans) comprueba el orden de los resultados, la validación de los campos y la cancelación. Luego mide el costo de ordenar las filas tras recorrer toda la tabla.

El [experimento de ordenar solo las coincidencias](../../format/README.md#sorting-only-matching-rows) compara tres métodos de lectura y comprueba cómo afectan al recorrido las búsquedas con muchos resultados y la reutilización de la caché.

El [experimento con un mapa de bits por posición](../../format/README.md#dense-searches-with-a-position-bitmap) comprueba las búsquedas con muchas coincidencias, el orden de la primera página y el uso de memoria con 100 000 filas.

El [experimento de muestreo en tres tramos](../../format/README.md#selecting-a-scan-with-three-samples) comprueba cuándo basta un recorrido para crear la caché en la primera búsqueda y cómo responde el lector si falla la estimación.

Pulsa Mayús y haz clic en un encabezado o usa Ctrl+Mayús+S para añadir un criterio de ordenación, invertirlo o quitarlo. Los números indican la prioridad. Pulsa Ctrl y haz clic en un encabezado o usa Ctrl+F en una celda para filtrar esa columna. Escribe parte del texto o una comparación de enteros como `>=14` y pulsa Intro. Cada fila debe cumplir todas las condiciones. Deja el campo vacío y pulsa Intro para quitar un filtro. Fuera del editor, Ctrl+Mayús+F borra todos los filtros de columna.

## Navegar con el teclado

Prueba el menú dentro del cuadro de diálogo en el [ejemplo de capas](../../examples/layers.tsx). En el [ejemplo de búsqueda](../../examples/search.tsx), pulsa Ctrl+K para abrir la paleta de comandos. Los componentes con estilos predefinidos se importan de `@rattlenative/ui`.

```sh
./rattle-native run examples/layers.tsx
./rattle-native run examples/search.tsx
```

Tab y Mayús+Tab mueven el foco. Usa las flechas para resaltar una opción e Intro para aceptarla. Esc cierra la capa superior. Los campos vinculados conservan los cambios. Si quieres descartarlos al cancelar, edita un borrador en una señal independiente.

## Conectar Rust y SQLite

El [planificador](../../examples/planner.tsx) usa `model` y `relation` para vincular tareas con proyectos y etiquetas. Una consulta `query` con `lookup` muestra el nombre del proyecto y conserva el ID de cada tarea.

```sh
./rattle-native dev examples/planner.tsx --data-dir out/planner-demo
```

Usa `request` para invocar comandos de Rust con tipos definidos y `requestRow` para operar sobre un registro concreto. Si cambias el esquema de Rust, ejecuta `./rattle-native bindings` para regenerar los tipos de TSX. Vuelve a abrir el mismo directorio de datos para ver los registros guardados.

## Paginar una DataTable

Usa un directorio nuevo para la prueba. El [ejemplo de escritura](../../examples/table.tsx) carga ocho libros. El [lector paginado](../../examples/paged.tsx) abre la misma base de datos. Para probar el diseño de dos columnas, sustituye solo la tabla del lector por este fragmento.

```sh
./rattle-native inspect examples/table.tsx --data-dir out/library-catalog @load
./rattle-native run examples/paged.tsx --data-dir out/library-catalog
```

Haz clic en un encabezado para alternar entre el orden ascendente, el descendente y el original. Los empates conservan el orden original. Re Pág y Av Pág desplazan la selección. La rueda desplaza la vista sin cambiar el ID de `bind`.

```tsx
<DataTable key="catalog" items={books} paging="sqlite" bind={selected}
  filter={filter} visibleRows={8} columns={[
    { key: "title", header: "Title", weight: 4, editable: true },
    { key: "pages", header: "Pages", weight: 1, editable: true },
  ]} />
```

Con `paging="sqlite"`, SQLite filtra y ordena todos los datos. `count` devuelve el total de coincidencias. El motor conserva en memoria hasta `visibleRows` filas por tabla (de 1 a 32, con 8 de forma predeterminada). Buscar fragmentos de texto o saltar a páginas lejanas puede requerir recorrer muchas filas.

Usa `persist` o `model` para guardar los datos. Las colecciones paginadas admiten tablas paginadas y `count`. Para listas, gráficos u otros agregados, usa el modo en memoria predeterminado. Si otro programa escribe en la base de datos, vuelve a abrir el visor.

### Editar una celda

Las columnas son de solo lectura por defecto. Añade `editable: true` a cada campo de origen que quieras editar. El ID y los campos de otras tablas siguen siendo de solo lectura. El texto debe ocupar una sola línea y un máximo de 512 bytes en UTF-8. Los números deben ser enteros de 64 bits con signo.

Ejecuta `./rattle-native demo-paging` y haz doble clic en un título o en el número de páginas. También puedes enfocar una fila y pulsar F2. Pulsa Enter o haz clic fuera de la celda para guardar. Tab guarda el cambio y pasa al siguiente campo editable de la fila. Esc descarta el borrador actual. Si falla la validación, corrige el valor marcado en rojo o pulsa Esc.

El siguiente comando modifica el libro número 1 en una base de datos temporal y busca su nuevo título. Debería aparecer un solo libro con 543 páginas.

```sh
./rattle-native demo-paging --fts '@catalog:edit:1:title=Native Books' @catalog:edit:1:pages=543 '@filter=Native Books'
```

![El editor conserva el número de páginas incorrecto para que puedas corregirlo](../paged-edit.png)

### Pegar y deshacer un lote

El ejemplo de la biblioteca usa `required: true` para rechazar títulos en blanco y `maxLength: 120` para limitar los títulos a 120 puntos de código Unicode. También se aplica el límite de 512 bytes. Para el número de páginas, `min: 1` y `max: 5000` incluyen ambos extremos.

Enfoca una fila y pulsa Ctrl+V para pegar valores separados por tabulaciones. Cada línea llena las columnas editables de izquierda a derecha, omitiendo el ID y el autor. Todas las líneas deben tener el mismo número de campos y caber en las filas cargadas. Si falla la validación o la escritura en la base de datos, se cancela el lote completo.

Fuera del editor de texto, Ctrl+Z deshace un lote guardado y Ctrl+Y o Ctrl+Shift+Z lo rehace. El historial conserva los últimos 32 guardados hasta que recargues la aplicación o salgas. Guardar un cambio nuevo borra el historial de rehacer. Este ejemplo de Bash pega tres filas, deshace el lote y lo vuelve a aplicar.

```bash
./rattle-native demo-paging --fts $'@catalog:paste:1=Ocean Atlas\t286\nRiver Notes\t415\nCity Maps\t187' undo redo
```

![Un número de páginas no válido en la fila 2 deja intactos los datos guardados](../paged-batch.png)

Ejecuta `./rattle-native bench-paging --edits` para comparar las operaciones de pegar, deshacer y rehacer con 100 000 libros, con y sin FTS5. Cada caso usa una base de datos temporal independiente en `out/`. Tras cuatro iteraciones de calentamiento, el CSV muestra la mediana y el percentil 95 de 40 muestras en milisegundos, sin incluir la preparación ni el dibujo. En Linux, el RSS en KiB mide la memoria residente del proceso completo entre lotes. El porcentaje de tiempo en la cola de ejecución estima la espera para acceder a la CPU.

**Cola de escritura de escritorio en fase experimental.** Ejecuta `RTN_TABLE_WRITES=queued ./rattle-native demo-paging --fts` para probarla con datos temporales. El guardado sigue siendo síncrono de forma predeterminada. En las tablas paginadas de SQLite abiertas con `run`, la cola admite hasta ocho operaciones, incluida la que está en curso, y avisa cuando se llena. Las operaciones de edición, pegado, deshacer y rehacer se ejecutan en orden. La tabla se actualiza tras cada confirmación. Otras entradas pueden esperar hasta que se vacíe la cola.

Al cerrar la ventana, la aplicación espera a que terminen las escrituras aceptadas. Si una falla, la ventana permanece abierta y se cancelan las operaciones posteriores en cola. Pulsa Ctrl+S para reintentar solo la operación fallida o Esc para confirmar el error y volver al borrador. Después puedes volver a cerrar la ventana.

### Buscar mientras escribes

Ejecuta `./rattle-native demo-paging` y escribe `Rust`. Una línea de color ámbar indica que el texto aún no se ha aplicado. Tras 120 ms sin cambios, un hilo en segundo plano consulta SQLite en modo de solo lectura. Pulsa Enter para omitir la espera restante. Si sigues escribiendo, la búsqueda anterior se cancela. La tabla y el número de resultados se actualizan juntos. Si la consulta falla, se conservan el filtro y los resultados anteriores.

| Pendiente · 100 000 libros | Filtro aplicado · 20 000 resultados |
| --- | --- |
| ![Pendiente · 100 000 libros](../filter-pending.png) | ![Filtro aplicado · 20 000 resultados](../filter-applied.png) |

Los campos que usan los comandos del anfitrión o que añaden elementos a listas se actualizan de forma síncrona, al igual que `inspect`, la ordenación y el desplazamiento. La prueba mide el tiempo de encolar una edición en `deferred_edit` y la llamada más larga a `poll_filters` de cada búsqueda en `longest_poll_per_search`. Ambas métricas excluyen la espera hasta que aparecen los resultados.

### Seleccionar por posición en los resultados

El primer comando filtra el catálogo de ejemplo hasta obtener 20 000 libros, los ordena por número de páginas y selecciona el último resultado y luego el primero. `@catalog:index:0` selecciona el primer resultado en el orden actual. Usa `@catalog:select:104` para seleccionar un libro por ID si cumple el filtro.

```sh
./rattle-native demo-paging @filter=Rust @catalog:sort:pages @catalog:index:19999 @catalog:index:0
./rattle-native bench-paging
```

El segundo comando mide la búsqueda, el desplazamiento entre páginas contiguas y la alternancia entre Inicio y Fin. Muestra la mediana y el percentil 95 en microsegundos, sin contar la preparación ni el dibujo. Las páginas contiguas se consultan a partir de una fila ya cargada. Los saltos grandes aún pueden requerir recorrer muchas filas.

### Indexar un catálogo de SQLite con FTS5

Usa SQLite con el tokenizador trigram de FTS5. Cierra el lector antes de indexar el catálogo de ocho libros creado arriba. Los dos últimos comandos se pueden ejecutar por separado para buscar títulos en varios idiomas o comparar el rendimiento con los mismos 100 000 libros antes y después de crear el índice.

```sh
./rattle-native index examples/paged.tsx --data-dir out/library-catalog
./rattle-native inspect examples/paged.tsx --data-dir out/library-catalog @filter=Rust
./rattle-native demo-paging --fts @filter=圖書館 @filter=图书馆 @filter=図書館 @filter=도서관 @filter=biblioteca
./rattle-native bench-paging --fts
```

La salida `search FTS5 trigram` indica que se usó el índice. Tras convertir el texto a minúsculas, se necesitan al menos tres caracteres Unicode para buscar una secuencia literal mediante el índice. Las comillas, `*` y `OR` se tratan como texto. Las búsquedas más cortas o con campos relacionados recorren las filas.

Ejecuta `index` una vez para activar la indexación. Cuando insertas, modificas o eliminas una fila con Rattle Native, el índice se actualiza en la misma transacción. Si reemplazas la colección completa, se procesan todas las filas.

Una escritura externa invalida el índice de la colección afectada. Al volver a abrir el visor de escritorio con paginación, se reconstruyen en segundo plano solo los índices invalidados. Puedes seguir buscando mediante un recorrido de las filas durante la reconstrucción o si esta falla. `inspect` omite la reparación. Usa `index` para reconstruir todos los índices manualmente.

Este ejemplo simula un cambio externo en un catálogo temporal de 100 000 libros. Escribe `Repaired` en la ventana. Solo debería aparecer el libro número 502.

```sh
./rattle-native demo-paging --repair
```

## Distribuir una pantalla

Ejecuta `cargo build --locked`. Copia `target/debug/rattle-native` y el paquete compilado a un equipo compatible que tenga instaladas las bibliotecas nativas. Desde el directorio que contiene ambos archivos, ejecuta `./rattle-native run tailwind.tsx.rshb`.

[Primeros pasos](README.md)
