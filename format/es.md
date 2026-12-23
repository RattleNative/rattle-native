# Contrato RSH2 / RSH4 / RSH5 / RSH6 / RSH16 y ventana de Rattle

R3 admite ventanas de Linux ajustables, foco de teclado, un subconjunto de estilos y formularios con campos de una línea. Rust sigue siendo el entorno predeterminado. La entrada UTF-8 admite hasta 4 MiB, con un registro por línea y campos separados por espacios. Los números son u32 decimales. Los títulos y etiquetas conservan los espacios internos, requieren contenido y admiten hasta 512 bytes.

| Registro en orden de lectura | Regla |
| --- | --- |
| `version count title` | De 1 a 128 estados. El estado inicial es 0. |
| `Q name "text"`, `G name 0`, `G name 1` | En RSH4, RSH5, RSH6 y RSH16 se declaran hasta 128 señales de texto o indicadores con nombres únicos antes de los estilos y las claves. Cada definición admite hasta 512 bytes. |
| `Y selector property=value …` | En RSH6 y RSH16, antes de las claves y los nodos. Una regla con nombre sobrescribe propiedades individuales del estilo base. |
| `K key name` | Opcional. Las claves y los nombres son únicos. La clave debe aparecer en alguna vista. Los nombres admiten 512 bytes en segmentos no vacíos separados por puntos, con letras y números ASCII, guiones y guiones bajos. |
| `N R`, `N C`, `N T text`, `N V number`, `N B label` | Fila, columna, texto, valor del estado o botón. Índices desde 0, hasta 64 × count nodos. |
| `N I name placeholder`, `N L template` | RSH4 / RSH5 / RSH6 / RSH16 · Campo de una línea y etiqueta con referencias a `{name}`. |
| `N X name label` | En RSH16 la casilla alterna directamente entre 0 y 1. |
| `S key:parent:index …` | Una vista por estado en orden, con 1–64 nodos en preorden. El padre es la raíz 0 o un contenedor abierto, hasta 16 niveles. Claves positivas, únicas por vista y de tipo estable. Cada índice debe existir y cada V visible debe coincidir con el estado. |
| `E from slot to op …` | Ambos estados deben existir. Cada posición de botón tiene exactamente una transición o una acción de borrado o inserción. Las demás no tienen ninguna. Las posiciones empiezan en 0. |
| `A from slot clear name` | RSH4 / RSH5 / RSH6 / RSH16 · Borra la señal de texto y actualiza todos los controles vinculados. |

En cada posición de destino se da prioridad a conservar con `.`, luego mover con `Mkey:parent` y finalmente escribir con `Pkey:parent:index`. Todos los movimientos leen el árbol original. La cantidad de operaciones determina la nueva longitud. El resultado debe coincidir con el destino. Si falla la carga, el proceso termina con código 2 sin emitir la vista inicial. Los errores de entrada llevan el prefijo `invalid:`. Otras versiones, propiedades no admitidas y almacenamiento reciben `unsupported:`. No hay sustitución automática por Rust.

## Listas en memoria

Studio checklist filtra al escribir y Reading queue muestra dos etiquetas por fila. El límite predeterminado es de 128 tareas por lista. Al añadir una tarea se quitan los espacios de los extremos y se vacía el borrador si la operación tiene éxito. Un borrador en blanco o una lista llena conservan el contenido. Los ID aumentan y nunca se reutilizan.

La búsqueda recorta la consulta y compara subcadenas en minúsculas. Mover una fila intercambia solo filas visibles adyacentes. Los recuentos incluyen las filas ocultas. El clic se cancela si cambia el ID entre la pulsación y la liberación. Cada fila admite una etiqueta, una casilla o una columna de hasta cuatro etiquetas, seguidas de hasta tres botones. Se puede cambiar el estado de finalización. Quedan fuera el cambio de nombre y la persistencia.

RSH5 · `J name`, `N U name filter`, `W …`, `A from slot push name draft`, `{name.open}`, `{name.done}`

```sh
"$run/replay" draft=Map 2 draft=日記 2 query=map 7:1:toggle 5 < "$run/tasks.rshb"
```

## Listas virtuales

Los adaptadores de prueba de Rattle aceptan `--list-limit=N` (de 1 a 10 000) y varios argumentos `--prime=ACTION` para ejecutar acciones antes del primer fotograma. Usa solo datos sintéticos porque otros procesos pueden leer los argumentos. Asigna a `run` el directorio que imprime `run.sh`. Los comandos siguientes crean 10 000 tareas en memoria.

Se conserva toda la altura de desplazamiento y solo se crean controles para las filas de altura fija visibles total o parcialmente. Tab también llega a las filas fuera de pantalla. Todos los datos permanecen en memoria. Cada consulta nueva recorre la lista y guarda las posiciones coincidentes para reutilizarlas al desplazarse. `--trace-viewport` registra el desplazamiento, las celdas creadas y los ID visibles. `--full` calcula la disposición de todas las filas coincidentes y redibuja la ventana completa para comparar las capturas. El recuento de celdas de `viewport.json` representa el trabajo de disposición.

```sh
./runtime/rattle/build.sh
python3 -I tests/conformance/virtual.py "$run" --demo
```

## Experimento de paginación de solo lectura con SQLite

Además del entorno descrito abajo, instala los archivos de desarrollo de SQLite con FTS5 y trigramas y prepara las dependencias sin conexión de Cargo para `sqlite`. Ejecuta `nice -n 15 ./tests/conformance/paged.sh`. En `out/paged.*` encontrarás `results.txt`, las trazas por página y `versions.txt`. El script compila el [ejemplo TSX](../tests/conformance/paged.tsx) una sola vez. Rust crea la tabla y el índice. Python inserta 100 000 registros sintéticos y compara el recuento, la posición, el uso del índice, los ID, los títulos y los autores de ambos lectores con valores independientes.

La [caché](../runtime/rattle/paging/src/cache.rt) conserva hasta tres veces las filas visibles. Con 8 filas visibles guarda hasta 24. Esta cifra excluye el bloque temporal y los búferes de SQLite. Cambiar el filtro vuelve al principio. Un error de lectura o un cambio de versión de la base de datos detiene la reproducción antes del siguiente cuadro. Las consultas cortas o sin un índice válido recorren el texto Unicode de forma síncrona. El escritor proporciona el formato del índice.

De forma predeterminada, el programa sin ventana admite la tabla Book de solo lectura del ejemplo RSH24 con 1–32 filas visibles. El cargador, la ventana y los valores predeterminados habituales se mantienen. Bazel comprueba la caché por separado. El programa SQLite se enlaza con `--unproved`.

## Ventana nativa opcional de la tabla Book

Instala las dependencias del prototipo Linux, SQLite, Sway, wtype, grim e ImageMagick y ejecuta `nice -n 15 ./tests/conformance/paged.sh --window`. La [prueba](../tests/conformance/paged_window.py) abre el [visor](../runtime/rattle/paging/window.rt) en una pantalla Wayland privada con una copia indexada de la base de datos sintética. Guarda capturas de los repintados parciales y completos, hashes de píxeles, trazas de ambos lectores y regiones actualizadas. Para abrir el visor en tu escritorio, asigna las rutas impresas en Evidence y Window evidence a `run` y `window`, respectivamente.

```sh
"$window/desktop" "$run/paged.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")"
```

Selecciona una fila con un clic o con las flechas verticales. La rueda, Re Pág, Av Pág, Inicio y Fin desplazan la vista y conservan el ID seleccionado. Haz clic en el buscador o pulsa Tab para escribir al final. Retroceso borra un grafema y Esc cancela la composición o limpia el filtro. La búsqueda usa solo texto confirmado y vuelve a mostrar la fila seleccionada si coincide. Utiliza únicamente datos sintéticos porque las trazas incluyen la consulta y las filas visibles. El visor independiente se abre en modo de solo lectura de forma predeterminada y se enlaza con `--unproved`.

El borrador aparece de inmediato. Tras 120 ms sin cambios, el [hilo de búsqueda](../runtime/rattle/paging/filter.rt) consulta una conexión independiente de solo lectura. Mientras se muestra `Searching…`, se mantienen las filas y el recuento anteriores. Cambiar el texto o la selección cancela la solicitud previa. Antes de mostrar el resultado se comprueban el número de solicitud y la versión de la base de datos. Si aparece `Search failed`, se restaura la consulta anterior y se conservan las filas. Al cerrar, el visor cancela la búsqueda y espera al hilo antes de liberar SDL. El arranque, el desplazamiento normal y la reproducción sin ventana siguen siendo síncronos.

Las [pruebas](../tests/conformance/filter_window.py) de `--window` usan el mismo objeto Rattle y una función de C exclusiva de prueba para pausar el recorrido o retrasar una respuesta. Cubren escritura rápida, respuestas tardías, cambios de selección, cancelación, reintento tras un bloqueo, escritura externa antes de mostrar el resultado y cierre durante la búsqueda. Los bloqueos y las escrituras se hacen en copias de prueba. Las capturas y `events.log` se guardan en `$window`. Las pausas artificiales impiden medir la latencia.

## Edición de una celda en una copia de prueba

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --edit` solo con datos sintéticos. Asigna las rutas impresas de `Evidence` y `Window evidence` a `run` y `window`, respectivamente. El [editor](../runtime/rattle/paging/cell.rt) requiere el [ejemplo editable](../tests/conformance/editable.tsx) y un directorio nuevo en cada ejecución. Abre el origen en modo de solo lectura y escribe únicamente en la copia marcada como `TEST COPY`.

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-1"
```

Haz doble clic en Title o Pages, o haz clic y pulsa Enter. Al escribir se sustituye el valor inicial. Enter guarda y Esc cancela. Cerrar la ventana descarta el borrador. El título debe ocupar una sola línea, tener hasta 120 puntos de código Unicode y contener algún carácter que no sea un espacio en blanco. El número de páginas debe ser un entero de 1 a 5000. El ID y el autor son de solo lectura.

Al [guardar](../runtime/rattle/paging/sqlite/write.rt), una transacción síncrona actualiza SQLite y FTS5 y prepara la página filtrada. La vista cambia tras confirmar la transacción. El ID sigue seleccionado aunque la fila deje de aparecer en los resultados. Si la base de datos está ocupada, se revierte la operación y se conserva el borrador. Pulsa Enter cuando se libere el bloqueo. Las pruebas de [reversión](../tests/conformance/editable.py) y de [ventana](../tests/conformance/cell_window.py) cubren celdas individuales y lotes. La prueba de ventana también requiere `wl-copy` y `wl-paste` en la pantalla privada de Wayland.

### Pegar, deshacer y rehacer

Sal del editor de celdas, selecciona una fila visible y pulsa Ctrl+V. Cada línea contiene un título y, opcionalmente, un tabulador y el número de páginas. Todas las líneas deben tener igual número de columnas. El pegado empieza en Title, omite Author y debe caber en las filas visibles. El ejemplo muestra ocho filas. Si falla la validación, se indican el ID de la fila y la columna del primer error y se cancela todo el lote.

Ctrl+Z deshace un lote. Ctrl+Shift+Z o Ctrl+Y lo rehace. El historial de la sesión guarda las últimas 32 operaciones entre ediciones individuales y pegados. Ambas acciones usan los ID originales y vuelven a seleccionar el primero aunque el filtro oculte la fila. Solo al confirmar un cambio nuevo se descartan las operaciones que se podían rehacer. Al cerrar la ventana se pierde el historial y los valores guardados permanecen en la copia.

### Escrituras opcionales en segundo plano

La ventana de prueba guarda de forma síncrona por defecto. Añade `--async-writes` después del nuevo directorio para activar la [cola de escritura](../runtime/rattle/paging/queue.rt). Requiere una conexión SQLite en modo serializado. Un único hilo procesa los comandos en orden mientras se muestra el último estado confirmado. Se aceptan hasta ocho comandos, incluido el que está en curso. Los adicionales se rechazan. Cada pegado conserva el texto del portapapeles y los ID visibles al entrar en la cola. Si una fila de destino deja de estar visible, el pegado falla. La navegación puede esperar hasta que se vacíe la cola.

```sh
"$window/desktop" "$run/editable.rshb" "$run/viewer/table/books.sqlite3" "$(cat "$run/index-format.txt")" --edit-copy "$window/manual-2" --async-writes
```

Con `--async-writes`, el hilo guarda el resultado antes de enviar un evento privado de SDL. Solo el hilo de la interfaz recoge el resultado, por lo que una notificación duplicada no repite la operación. Si pasan 250 ms sin eventos durante una escritura, la ventana comprueba si se perdió una notificación. Para comparar con el sondeo anterior de 8 ms, sustituye `--async-writes` por `--poll-writes`.

Al cerrar la ventana se espera a que terminen las escrituras aceptadas. Un fallo cancela los comandos posteriores y la solicitud de cierre. Ctrl+S reintenta solo el comando fallido. Esc cierra el aviso y vuelve al borrador de la celda si lo hay. Después puedes cerrar la ventana de nuevo. Las [pruebas de ventana](../tests/conformance/write_window.py) usan un ejecutable adicional que se detiene antes de COMMIT para verificar el orden, la reversión y el cierre. Esta pausa no sirve para medir el rendimiento.

### Medición de la latencia de escritura

En Linux, instala las dependencias de las pruebas de ventana y ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench`. El [programa de prueba](../tests/conformance/write_timing.py) usa una copia nueva de 100 000 libros sintéticos con índice FTS5 en una pantalla privada de Wayland. Cada ciclo pega ocho filas de títulos y páginas, deshace, rehace y vuelve a deshacer. `single` espera la actualización de los datos tras cada tecla. `burst` envía las cuatro juntas. Cada combinación de modo y ritmo se ejecuta cuatro veces con cuatro ciclos de calentamiento y 25 ciclos medidos por ejecución.

El [programa de medición](../tests/conformance/write_timing.c) usa el mismo objeto Rattle que la ventana normal. En `summary.csv`, `dispatch_us` mide la espera en la cola de SDL. `first_us` llega hasta la primera respuesta visual del grupo, que puede ser solo un aviso de guardado. `data_us` mide hasta la actualización de los datos confirmados de cada tecla y `group_us` hasta la última del grupo. `transaction_us` va de BEGIN IMMEDIATE a COMMIT e incluye el índice y la preparación de la página. La medición visual termina al volver de la API de SDL y excluye la latencia del monitor. RSS indica la memoria residente de todo el proceso en KiB.

Cada grupo compara escrituras síncronas (`sync`), sondeo de 8 ms (`poll`) y eventos de SDL (`queued`). `postcommit_us` mide el tiempo desde que vuelve COMMIT hasta que SDL envía las filas actualizadas. `safety_timeouts` cuenta las comprobaciones de respaldo, incluido el calentamiento.

`trials.csv` registra la carga del equipo. Si en alguna ejecución la CPU está libre menos del 50% del tiempo, la presión de CPU supera el 10% o la espera de planificación de los hilos de interfaz y escritura suma más del 5% del tiempo transcurrido, se repiten los tres modos. `events.csv` conserva todas las mediciones. El resumen incluye solo los grupos aceptados.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-journals` para comparar el modo predeterminado del diario de reversión, `DELETE`, con `TRUNCATE` y `PERSIST` en copias de datos sintéticos. Los tres usan notificaciones SDL y el mismo ajuste de sincronización de SQLite. `trials.csv` registra los ajustes efectivos y el tamaño del diario tras el cierre. El diario puede conservar valores antiguos. Solo el programa de prueba cambia de modo. La prueba `--edit` también bloquea COMMIT en cada modo y comprueba la reversión, FTS5 y el reintento.

Ambas pruebas desglosan cada transacción en BEGIN, preparación de SQL fuera de la actualización de página, cambios de filas, operaciones explícitas de FTS5, actualización de página, COMMIT y tiempo restante. `commit_us` incluye el trabajo aplazado por SQLite. `slowest.csv` recoge las 20 transacciones aceptadas más lentas de cada modo y ritmo para comparar las fases dentro de cada transacción.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-io` para repetir la comparación de diarios con un [VFS de prueba](../tests/conformance/commit_io.h) solo en la conexión que escribe en la copia. Requiere el VFS `unix` de SQLite en Linux con métodos de archivo de versión 3. Durante COMMIT, `db_sync_us` y `journal_sync_us` miden el tiempo de `xSync` en la base de datos y en el diario. Los CSV también registran el número de sincronizaciones, el tiempo de escritura y los bytes escritos correctamente, la eliminación o el truncamiento del diario y el tiempo restante en `commit_other_us`. Estas medidas forman parte de `commit_us` y excluyen las escrituras anteriores a COMMIT. Las llamadas al VFS incluyen esperas de planificación y no permiten determinar la latencia del dispositivo ni la durabilidad ante cortes eléctricos.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-wal` para comparar DELETE con WAL con umbrales de 1000 y 100 páginas para los puntos de control automáticos. Cada conexión de escritura verifica `synchronous=FULL`. En modo WAL, las métricas del diario corresponden al archivo WAL. `checkpoints.csv` agrupa las transacciones según si COMMIT escribió páginas en la base principal. No detecta intentos sin escrituras. `trials.csv` registra el tamaño del WAL antes y después del cierre y el tiempo desde la solicitud de cierre hasta la salida del proceso.

La [prueba de recuperación](../tests/conformance/wal_recovery.py) usa 1000 páginas. Comprueba una lectura con una instantánea anterior, el rechazo de una operación de deshacer, la salida abrupta del proceso antes y después de COMMIT y la reapertura con Rust y Rattle. No simula un corte eléctrico. Un punto de control TRUNCATE externo puede cambiar `data_version` e impedir deshacer aunque las filas sigan iguales. La prueba indica `LIMIT` y comprueba la protección contra sobrescrituras. Conserva los archivos WAL y de memoria compartida mientras la base esté abierta. El entorno habitual mantiene su configuración.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --wal-check` para probar la recuperación y los conflictos sin abrir una ventana ni medir tiempos. Se requiere Python 3.11 o posterior con `sqlite3.Connection.serialize`. En `guard.csv`, `control` usa el proceso de escritura original, `pin` mantiene una instantánea de lectura entre escrituras y `late` deja que otra conexión complete TRUNCATE antes de tomar la instantánea. Si otra conexión confirma un cambio y luego confirma su reversión, la base puede quedar idéntica byte por byte. La prueba verifica que deshacer sigue sin poder sobrescribir ese trabajo.

Solo el [programa de prueba](../tests/conformance/wal_probe.c) conserva la instantánea adicional. Puede bloquear TRUNCATE y aun así dejar pasar un punto de control justo después de COMMIT. Compara `idle-control.csv` e `idle-pin.csv` para ver el tamaño del WAL mientras el editor está inactivo y otra conexión confirma 64 transacciones con un punto de control PASSIVE cada 16. La prueba verifica que TRUNCATE funciona al cerrar el editor.

El mismo comando genera `managed.csv` y `cycles.csv`. El primero compara PASSIVE y RESTART al ejecutar solo el punto de control o después de que otra conexión revierta o confirme una transacción. El segundo registra 163 operaciones por ejecución (un pegado y 81 pares de deshacer y rehacer), con y sin un lector que conserva una instantánea anterior. Otra conexión solicita los puntos de control sin esperar por bloqueos. El editor mantiene la comprobación original sin añadir un lector.

Consulta `busy`, `frames` y `copied` en conjunto. PASSIVE puede devolver `busy=0` aunque queden tramas pendientes. RESTART puede devolver `busy=1` con todas las tramas copiadas si otro escritor mantiene el bloqueo. Estas pruebas ejecutan TRUNCATE solo después de cerrar el editor. Si un lector lo impide, lo reintentan una vez cuando libera su instantánea. Otra herramienta que trunque el WAL durante la edición aún puede provocar el resultado `LIMIT` descrito arriba.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-passive` para comparar escrituras en cola con DELETE, WAL con puntos de control automáticos cada 1000 páginas y WAL con un [hilo de prueba en segundo plano](../tests/conformance/passive_worker.h) (`walbg`). Todos usan FULL. En la copia, `walbg` desactiva los puntos de control automáticos del escritor y solicita PASSIVE cada 1000 tramas adicionales. Reinicia el contador al detectar la reutilización del WAL. Las solicitudes pueden agruparse y el umbral no limita el tamaño del archivo.

Tres pruebas de ventana sin cronometrar solicitan PASSIVE tras cada confirmación. Verifican el cierre con deshacer y rehacer en cola, el reintento tras rechazar un pegado y el bloqueo de TRUNCATE por un lector anterior. Al cerrar, el programa espera al hilo y cierra la conexión de escritura antes de intentar TRUNCATE. La prueba vuelve a intentarlo tras liberar al lector. El control de carga incluye la espera del hilo en segundo plano. Los campos `bg_*` de `trials.csv` incluyen el calentamiento. En `events.csv`, `checkpoint_write` solo registra escrituras en la base principal durante el COMMIT del escritor.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-hybrid` para comparar los puntos de control automáticos (`wal1000`), el hilo en segundo plano (`walbg`) y el modo mixto (`walhybrid`). Este último ejecuta PASSIVE en segundo plano tras 50 ms sin confirmaciones. Al alcanzar 1500 tramas en el WAL, el escritor también ejecuta PASSIVE después de COMMIT. Su duración se incluye en la medición. Si el WAL sigue creciendo, el escritor espera 1000 tramas más antes de reintentarlo. Estos valores experimentales no garantizan un tamaño máximo.

`idle/idle.csv` y `stale-reader/idle.csv` registran el avance tras cada atajo sin una instantánea anterior y con ella. Al cerrar se omite el temporizador pendiente y se espera al trabajo en curso. Ambas pruebas de modo mixto generan `close.csv` mediante avisos de salida de Linux con pidfd. Cada mediana cubre cuatro ejecuciones, dos por ritmo de entrada. La pausa opcional de 150 ms precede a la solicitud de cierre y se excluye del tiempo. Las pruebas anteriores detectaban la salida por sondeo y sus tiempos de cierre no son directamente comparables.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-async-hybrid` para comparar `walbg`, `walhybrid` y `walasync`. En `walasync`, un mismo hilo en segundo plano atiende las solicitudes al alcanzar 1500 tramas o tras 50 ms de inactividad. El escritor continúa sin esperar. Al cerrar se espera al hilo. En `trials.csv`, `high_runs` cuenta los intentos por umbral, `high_blocked` los bloqueados o incompletos y `high_overlap` aquellos en los que el hilo detectó otra confirmación antes de registrar el fin.

Los tres controles adicionales de `gaps.csv` repiten 116 ediciones y cada 16 hacen una pausa de al menos 150 ms para verificar las filas y FTS5. Cada archivo `gaps-*/boundaries.csv` registra las tramas del WAL en la última confirmación del intervalo y el tamaño del archivo tras la pausa. Reutilizar tramas puede dejar el tamaño intacto. Estos controles se excluyen del resumen de latencia.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-backpressure` para comparar `walasync` (sin espera), `walwait4` (4 ms) y `walwait10` (10 ms). Solo la primera escritura tras una solicitud por umbral puede esperar antes de BEGIN IMMEDIATE. El escritor continúa cuando termina el intento en segundo plano, incluso si hubo un bloqueo o quedó trabajo pendiente, o cuando vence el plazo según el reloj monotónico. El hilo de la interfaz no espera esta condición. El cierre sigue esperando al hilo de mantenimiento.

La espera se incluye en `begin_us` y `transaction_us`. En `events.csv`, un `ticket` positivo identifica la solicitud. Si hay una solicitud y `backpressure_us` vale cero, el hilo ya había terminado. `timeout` indica que venció el plazo. La planificación puede retrasar la reanudación. `trials.csv` incluye el calentamiento. Ambos modos con espera también pausan el hilo durante el cierre para comprobar que deshacer agota el plazo una sola vez y que rehacer continúa.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-adaptive` para comparar la escritura sin espera, el límite fijo de 10 ms y `waladaptive`. El modo adaptativo no espera al alcanzar las primeras 1500 tramas. Solo permite esperar hasta 10 ms antes de la siguiente escritura si el último punto de control por umbral copió todas las tramas y el WAL creció otras 1000 sin señales de reutilización. Una bajada del contador reinicia la regla. Si el intento anterior sigue en curso o quedó incompleto, no se espera.

Cada ejecución adaptativa registra las decisiones en `decisions.csv`. La prueba reproduce los recuentos de tramas y comprueba qué escrituras podían esperar. El control sin cronometrar `stalled` pausa el primer punto de control que cumple las condiciones hasta terminar las 116 ediciones. La prueba verifica que el plazo vence una sola vez y comprueba las filas y FTS5 antes de reanudar el hilo. El tamaño máximo del WAL no está garantizado.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-soak` para realizar 10 000 transacciones en una sola ventana de `waladaptive` con una copia nueva de 100 000 libros sintéticos. En cada una de las diez rondas se hacen 600 ediciones continuas, se aplica y se borra un filtro y se completan cuatro grupos de 100 ediciones. Entre grupos hay una pausa de al menos 150 ms. Durante las escrituras, otra conexión de solo lectura coteja las filas y FTS5 en la misma instantánea. En las rondas 3 y 8 se conserva además una instantánea anterior durante 1000 confirmaciones. La prueba comprueba la reutilización del WAL al liberarla y la integridad de la base tras el cierre.

`spans.csv` registra la RSS, la memoria privada, las tramas del WAL, el tamaño del archivo y la carga del sistema al final de cada uno de los 50 intervalos. Al reutilizar el WAL, el archivo puede conservar su tamaño. Tras las primeras 16 ediciones de calentamiento, `events.csv` conserva todas las ediciones. `summary.csv` agrupa la latencia por ritmo y presencia de una instantánea anterior. Se excluyen sin repetir los intervalos con menos del 50 % de CPU inactiva, más del 10 % de presión de CPU o más del 5 % de espera conjunta del planificador para los hilos de interfaz, escritura y puntos de control.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-reclaim` para comparar tres políticas de WAL en copias nuevas de datos sintéticos. Cada política se prueba tres veces con 1000 ediciones por ejecución y en orden rotativo. Un lector conserva una instantánea anterior durante las confirmaciones 201 a 600. Se verifican las búsquedas, deshacer y rehacer, FTS5, `data_version` de la conexión de escritura y el cierre. Las tres políticas comparten los mismos puntos de control adaptativos en segundo plano.

- `retain` conserva el WAL para reutilizarlo hasta el cierre.
- `idle` intenta ejecutar TRUNCATE cada 100 ediciones tras al menos 150 ms de inactividad. Una tecla de prueba activa la operación en el hilo de la ventana con la conexión de escritura original. Si un lector la bloquea, se aplaza hasta la próxima pausa.
- `limit` configura `journal_size_limit` en 32 MiB en la conexión de escritura. SQLite puede reducir el archivo al reutilizar el WAL. Las tramas activas pueden superar este umbral experimental.

En `spans.csv`, compara el tamaño antes y después de la pausa (`wal_bytes` e `idle_bytes`) con los bloques asignados por el sistema de archivos (`allocated_bytes`). `ui_checkpoint_us` mide por separado el tiempo en el hilo de la ventana. En `events.csv`, `journal_truncate_us` forma parte de COMMIT y solo se resume cuando hubo truncamiento. La comparación de latencias incluye únicamente los intervalos correspondientes que superaron los controles de carga en las tres políticas. Se conserva la configuración habitual del diario.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --bench-limits` para realizar 10 000 ediciones en cada una de cuatro copias nuevas. Primero se prueba `retain` sin límite y después se configura `journal_size_limit` en 16, 32 y 64 MiB en la conexión de escritura. En cada ejecución se mantiene una instantánea de lectura durante las ediciones 2001 a 3000 y 7001 a 8000. El límite se aplica al reutilizar el WAL, que puede superarlo mientras está activo.

El archivo `recovery.csv` de cada ejecución identifica la primera confirmación en la que disminuye el número de tramas tras liberar la instantánea. `truncate_to` indica el tamaño en bytes solicitado al truncar correctamente el archivo mediante el VFS de SQLite. `spans.csv` distingue entre longitud del archivo y espacio asignado. `trials.csv` recoge el total de truncamientos. El resumen de latencia excluye el calentamiento y solo compara intervalos equivalentes que superan el control de carga en las cuatro ejecuciones. Cada política se prueba una vez en orden fijo, por lo que las diferencias pequeñas requieren más pruebas.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --recover-limit` para probar la política adaptativa de 32 MiB en una pantalla privada de Wayland. Se conserva una instantánea de lectura hasta que el WAL supera el umbral. Al liberarla se espera a que el proceso en segundo plano copie todas las tramas. La operación siguiente pega ocho filas o deshace el pegado. Para cada operación se comprueba el cierre normal y se interrumpe el proceso en cinco momentos. Estos son antes de COMMIT, durante la escritura de la primera trama nueva del WAL, justo antes y después del truncamiento y tras el retorno de COMMIT antes de que la interfaz reciba el resultado.

Se conservan la base de datos, el WAL y el archivo de memoria compartida tal como quedaron tras la interrupción. Rust y Rattle abren por primera vez copias independientes. Se comprueban las búsquedas y las 100 000 filas y se cotejan todas las entradas de FTS5 con un índice reconstruido de forma independiente. `recovery.csv` registra el punto de interrupción, los tamaños de archivo, las operaciones confirmadas en la interfaz y ambos resultados de recuperación. `old` indica los libros originales y `new` los valores pegados. Con la versión de SQLite probada ya se puede recuperar el cambio justo antes del truncamiento. La falta de confirmación en la interfaz no basta para decidir si es seguro reintentar. El sistema operativo sigue funcionando. La prueba no simula cortes de energía ni restaura el historial de deshacer en memoria.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --retry-check` para probar los reintentos de edición de libros sin ventana. Solo las copias nuevas de datos sintéticos contienen las tablas de prueba. El adaptador de Rattle adquiere el bloqueo de escritura de SQLite y comprueba el ID de operación, la secuencia esperada y la solicitud completa. Un adaptador de C exclusivo de la prueba convierte el BEGIN interno en un punto de guardado. El COMMIT original confirma juntos el registro de la operación, las filas y los cambios de FTS5. Repetir la solicitud devuelve el resultado registrado sin mover el cursor del historial. Se rechazan los ID reutilizados con otro contenido y las solicitudes nuevas con una secuencia obsoleta.

`recovery.csv` cubre el veto de la confirmación y la salida del proceso antes y después de COMMIT al pegar, deshacer y rehacer. Si se pierde el historial, no se pueden reanudar acciones de deshacer o rehacer pendientes. El experimento guarda indefinidamente las solicitudes completas, presupone que todos los escritores siguen el mismo protocolo y deja desactivados los reintentos automáticos. `trials.csv` y `summary.csv` comparan cuatro pares que superaron los controles de carga. Cada ejecución procesa 416 órdenes y excluye las primeras 16 del cálculo de latencia. El espacio incluye el índice único y se mide con `dbstat` de SQLite. La prueba usa WAL, sincronización FULL, un umbral de reutilización de 32 MiB y puntos de control automáticos de SQLite. Excluye el dibujo y el trabajador adaptativo.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --retention-check` para comparar tres políticas de conservación de registros de operaciones. La primera conserva todos, la segunda guarda los últimos 128 y la tercera elimina los que tienen al menos 60 segundos de antigüedad simulada. La caducidad se aplica durante la limpieza, tras cada lote de 32 órdenes y al final del periodo de inactividad. El ID incluye como prefijo la secuencia original de referencia. Una fila independiente conserva las últimas secuencias confirmada y eliminada, incluso sin registros. Reenviar una solicitud eliminada devuelve `expired request` sin repetir la edición. El resultado original deja de estar disponible.

`recovery.csv` cubre escrituras simultáneas, vetos de confirmación e interrupciones durante la limpieza. `sizes.csv` distingue las páginas asignadas a los registros, su índice y las secuencias, las páginas reutilizables de toda la base y el tamaño del archivo. Eliminar registros por sí solo no garantiza que el archivo se reduzca ni que el borrado sea seguro. `summary.csv` separa los tiempos de escritura y limpieza de tres grupos aceptados de 512 órdenes por política. Los umbrales y el reloj simulado solo se usan en las copias de prueba.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --schedule-check` para comparar la limpieza síncrona y la diferida en un único proceso de escritura de Rattle sin ventana. Cada limpieza conserva solo los registros de menos de 60 segundos simulados entre los 128 más recientes. La opción síncrona limpia antes de responder cada 32 escrituras. La diferida confirma primero las ediciones guardadas y agrupa las solicitudes de limpieza. Las procesa tras 5 ms sin entrada o 128 escrituras desde la última limpieza. Ambas completan el trabajo pendiente al cerrar. Entre limpiezas puede haber más de 128 registros.

El orden se alterna entre cuatro pares válidos de 512 escrituras por modo. `events.csv` mide el tiempo desde la solicitud hasta la respuesta, incluida la espera por la limpieza anterior. `sweeps.csv` registra el motivo y la última secuencia eliminada. `trials.csv` incluye el máximo de registros, la carga del equipo y el tiempo de cierre. `recovery.csv` comprueba los fallos de limpieza al cerrar. La prueba genera el evento final del temporizador y cuatro pausas reales de 25 ms. No incluye la interfaz gráfica.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --segment-check` para comparar la limpieza diferida original con la limpieza por segmentos de hasta 32 o 64 registros. Cada segmento confirma la eliminación y la actualización de la secuencia en una sola transacción. Entre segmentos se da prioridad a las solicitudes del usuario. Al alcanzar 160 o 192 registros, respectivamente, se completa un segmento antes de la próxima escritura. Al cerrar se eliminan todos los registros caducados o excedentes. Tras una interrupción se reanuda la limpieza desde la última secuencia y hora simulada confirmadas. Los reintentos pueden consultar el resultado hasta que se confirme el segmento.

Se prueban los seis órdenes posibles de las tres estrategias con 512 escrituras por prueba. En `events.csv` y `summary.csv`, `after_limit` identifica la primera solicitud tras cada limpieza forzada. La comparación usa las posiciones del control en `after_control_limit` y la unión de las posiciones de las tres estrategias en `after_any_limit`. Se excluyen las pausas de entrada programadas. `recovery.csv` cubre el veto y las interrupciones antes y después de confirmar el segundo segmento. Los umbrales solo se aplican a las copias de prueba sin ventana.

Ejecuta `nice -n 15 ./tests/conformance/paged.sh --adaptive-retention-check` para comparar tres estrategias con el mismo límite de 192 registros. `whole192` elimina todos los registros que cumplen los criterios en una transacción. `segment64` elimina hasta 64 por transacción. Al alcanzar el límite, `adaptive192` elimina hasta 64 y comprueba si hay solicitudes. Tras 5 ms sin entrada o al cerrar, elimina el resto de los registros caducados o excedentes de una vez. Al terminar se conservan hasta 128 registros de menos de 60 segundos simulados. Estos ajustes solo se aplican a las copias de prueba.

Cada perfil recorre los seis órdenes posibles con 512 escrituras por prueba y el mismo reloj simulado. `continuous-*.csv` no incluye pausas programadas. `gapped-*.csv` introduce 8 ms entre lotes de 32. Compara las mismas posiciones tras las limpiezas forzadas con `after_any_limit` y la primera respuesta tras cada pausa con `after_pause`. El evento final del temporizador y el cierre se miden juntos. Asigna a `run` el directorio local que aparece tras `Retry evidence` y ejecuta `python3 -I tests/conformance/verify_adaptive.py "$run"` para verificar la secuencia de limpieza, comparar los 100 000 registros y probar las búsquedas indexadas en ambos entornos de ejecución compilados localmente.

## Reproducir

Ejecuta `nice -n 15 ./tests/conformance/run.sh --regression` para comprobar la reproducción de paquetes y las listas virtuales sin ventana. A continuación, el script ejecuta `./tests/conformance/paged.sh --regression-check` para validar la paginación, la edición, la recuperación del WAL, los reintentos y la limpieza de registros en copias de datos sintéticos. El segundo comando también funciona por separado. Ambos se detienen si hay un error. Ninguno abre ventanas, espera a que baje la carga del equipo ni ejecuta pruebas de latencia.

Para dibujar sin ventana, primero ejecuta `cargo build --locked --no-default-features --features software-drawing --example rattle-frame` para llenar la caché de Cargo. Ejecuta `./tests/conformance/run.sh --software` para reproducir los paquetes y dibujarlos sin las pruebas de paginación. La regresión completa también incluye esta prueba. Rattle procesa los clics y calcula las regiones modificadas. Un proceso de Rust dibuja los comandos y compara el redibujado parcial con el completo en cada fotograma. El directorio de resultados contiene comandos `.draw` e imágenes `.ppm`. Consulta el [alcance y el ejemplo](../README.md#offscreen-drawing-driven-by-rattle).

Sigue las [instrucciones para la ventana interactiva de SDL3](../README.md#interactive-software-window) para compilar `rattle-window`. Ejecuta `./tests/conformance/run.sh --software-window` en una sesión privada de Wayland para comparar las capturas tras los clics con los fotogramas generados sin ventana y comprobar que Rattle termina al cerrar la ventana.

Instala `wtype` para simular el teclado. La prueba comprueba el recorrido con Tab y Mayús+Tab, la activación con Intro o la barra espaciadora, la pérdida del foco al pulsar Escape o cambiar de ventana y la posición y el área de los botones al redimensionar la ventana.

La [lista virtual de ejemplo](../README.md#virtual-list-demo) usa `--demo-rows=10000` para crear 10 000 tareas de prueba en memoria. Usa la rueda, Re Pág, Av Pág, Inicio o Fin para desplazarte. Solo se calcula la posición de las celdas visibles. El foco sigue al identificador de la tarea incluso fuera de la vista. Al cerrar la ventana se descartan los cambios.

Reduce la ventana de renderizado por software a 320 × 420 para ver las [filas adaptables y los estados de los controles](../README.md#responsive-rows-and-control-states). Si la lista mide menos de 480 píxeles lógicos de ancho, los botones pasan debajo de cada tarea. Los botones y las casillas cambian de color al pasar el puntero o al pulsarlos. Tras filtrar, la primera tarea no puede subir ni la última bajar. Los botones desactivados se atenúan y conservan su lugar en el recorrido con Tab. Un borde rojo indica un error en el campo.

Para probar los [temas claro y oscuro](../README.md#light-and-dark-themes), abre la ventana de renderizado por software con `--theme=dark` o pulsa F6 mientras editas. El cambio conserva la selección, la composición de texto, el historial de deshacer y la posición de desplazamiento. Los colores definidos en el paquete tienen prioridad. El tema predeterminado de cada ventana es el claro.

Prueba la [entrada de texto y la búsqueda en tiempo real](../README.md#text-input-and-live-search) en Mirror y en la lista de tareas TSX. Cada campo admite una línea de hasta 512 bytes en UTF-8. Arrastra el ratón o pulsa Mayús y las flechas izquierda o derecha para seleccionar texto. Usa Ctrl+A/C/X/V para seleccionar todo, copiar, cortar o pegar. Solo el texto confirmado actualiza otros campos o filtra las tareas. La sesión privada de Wayland usa un método de entrada de prueba y `wl-clipboard`.

En **New task**, pulsa Enter para enviar el borrador cuando lo use un solo botón `push`. Durante la composición, el método de entrada procesa Enter. Si el borrador está vacío, solo contiene espacios o la lista está llena, aparece un aviso y se conserva el texto. Ctrl+Z deshace una edición de texto y Ctrl+Y o Ctrl+Shift+Z la rehace. Cada enlace guarda hasta 100 ediciones. Al enviar el borrador correctamente o pulsar el botón de borrado, se reinicia ese historial. Las tareas añadidas permanecen en la lista.

En cada envío y solicitud de incorporación de cambios, [GitHub Actions](../.github/workflows/headless.yml) ejecuta por separado las comprobaciones del código fuente y la regresión completa sin interfaz gráfica. Antes de extraer la [versión preliminar de las herramientas](https://github.com/RattleNative/rattle-native/releases/tag/ci-rattle-3237c1496bb7-1), verifica su SHA-256. Después ejecuta la batería anterior, las pruebas de Rust que requieren el compilador y las de integración de TSX. Las mediciones de rendimiento se ejecutan manualmente. Bazel puede reutilizar los resultados de una compilación tras un envío a `main` que haya superado las pruebas. Las solicitudes de incorporación de cambios solo leen la caché. Todas las pruebas se ejecutan incluso si se reutilizan los resultados de la compilación.

El archivo `results.txt` del primer directorio que muestra la ejecución completa contiene las rutas de cada etapa. El directorio indicado por `Retry evidence` contiene cinco archivos `recovery.csv` separados. Si las pruebas pasan, se genera `regression.json` con 30 casos de recuperación y tres controles. Para medir el rendimiento, ejecuta los comandos individuales anteriores, como `./tests/conformance/paged.sh --adaptive-retention-check`, cuando el equipo tenga poca carga.

Prepara [las herramientas](../README.md#quick-start) y [las dependencias del POC](../poc/pure-rattle/docs/es.md) en Linux x86-64, las dependencias de Node.js, Python 3 y la caché de Cargo para uso sin conexión. Ejecuta `./tests/conformance/run.sh --window` desde la raíz. Omite `--window` para las pruebas sin ventana. Asigna a `run` el primer directorio de salida y usa `./tests/conformance/window.sh "$run"` para repetir la prueba o abre las ventanas manualmente.

```sh
./runtime/rattle/build.sh
./out/rattle-window/desktop < "$run/counter.rshb"
./out/rattle-window/desktop < "$run/board.rshb"
./out/rattle-window/desktop < "$run/styled.rshb"
./out/rattle-window/desktop < "$run/mirror.rshb"
./out/rattle-window/desktop < "$run/form.rshb"
./out/rattle-window/desktop < "$run/tasks.rshb"
./out/rattle-window/desktop < "$run/queue.rshb"
```

Cada fuente se compila una vez. Ambos programas reciben los mismos bytes para comparar claves, padres, texto, botones y estados de Studio tally, la variante y Board. Cada uno compara internamente las actualizaciones parciales con el dibujo completo. El tamaño de letra y el espaciado pueden variar entre motores. La ventana empieza en 600 × 420 y rechaza desbordamientos, glifos ausentes y NUL. Se guardan versiones, hashes, JSON, capturas y registros de enlace.

SDL toma prestadas las filas de píxeles de la altura actual con el paso de Cairo y libera su superficie antes que la imagen. El texto incluye su longitud en bytes UTF-8. Se liberan la descripción de fuente, la composición y el contexto gráfico tras dibujar. El compilador incorpora AnTT compilado con Rust. Bazel comprueba los contratos del programa sin ventana. La ventana usa `--unproved` y las pruebas finitas no demuestran equivalencia completa.

Las pruebas de ventana requieren `wtype` y `wl-clipboard`. Tab y Mayús+Tab recorren los controles en orden. Intro o Espacio activa el botón y Escape borra el foco. El foco sigue la clave entre columnas. La ventana solicita un mínimo de 380 × 420. Las pruebas cubren 400 × 420, 600 × 420 y 800 × 520 a escala 1. Al cambiar el tamaño se reconstruyen el búfer y las zonas de clic.

## Edición y desplazamiento

Los dos campos de Mirror comparten el valor. La composición aparece subrayada solo en el campo activo y se comparte al confirmarla. Escape la cancela. Las flechas horizontales, Inicio, Fin, Retroceso y Suprimir respetan los límites de cursor de Pango. Cada línea admite 512 bytes UTF-8. Una edición con caracteres de control o que exceda ese límite conserva el valor anterior.

La rueda y Re Pág/Av Pág desplazan el formulario de lecturas. Tab lleva el control activo a la zona visible. La ventana omite el contenido de los campos en el registro de forma predeterminada. Usa `--trace-fields` solo con datos de prueba. Las pruebas en Wayland aislado comprueban la composición, la cancelación y la confirmación a través de SDL. No evalúan diccionarios de candidatos de un método de entrada concreto. Quedan fuera la edición multilínea y la persistencia.

Haz clic para colocar el cursor o arrastra para seleccionar. Mantén Mayús al hacer clic o pulsar las flechas horizontales, Inicio o Fin para ampliar la selección. Ctrl+A selecciona todo. Ctrl+C copia, Ctrl+X corta y Ctrl+V pega. El corte solo borra el texto si la copia tiene éxito. Un portapapeles vacío, un salto de línea o un resultado demasiado largo dejan intactos el texto y la selección. Durante la composición se ignoran los atajos del portapapeles. Al cancelarla se recupera la selección. Las pruebas solo usan el portapapeles del entorno Wayland aislado.

| Selector | Propiedades admitidas |
| --- | --- |
| canvas, marker | bg |
| title | color, weight, size |
| text, value, button | bg, color, weight, size, radius |
| row | gap |
| column | padding, gap, bg, radius |
