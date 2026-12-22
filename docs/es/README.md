# Rattle Native · Primeros pasos

[English (US)](../en-us/README.md) · [Español](../es/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md) · [简体中文](../zh-cn/README.md) · [繁體中文](../zh-tw/README.md)

Rattle Native es un framework experimental para aplicaciones de escritorio nativas. Escribe la interfaz en TSX, compílala con Rattle y ejecuta el archivo `.rshb` con Rust. El compilador resuelve `@rattlenative/core` y `@rattlenative/ui` localmente. Los proyectos existentes pueden seguir usando `./rsh`, `rsh` y `rsh/ui`.

Puedes abreviar `./rattle-native` como `./rtn`. Ambos comandos aceptan los mismos argumentos. Las variables `RTN_*` tienen prioridad. Por ejemplo, solo se usa `RSH_RENDERER` si no se ha definido `RTN_RENDERER`.

[TSX, componentes y datos](tsx.md)

## Preparar el entorno

En Linux x86-64, compila primero Rattle en `../rattle/rattle`. Instala Bazel 9.3.1, una versión de Rust compatible con la edición 2024, Node.js, npm, `pkg-config` y los paquetes de desarrollo de SDL3, Pango, Cairo y SQLite. Ejecuta los comandos desde la raíz del repositorio.

```sh
pkg-config --modversion sdl3 pangocairo sqlite3
npm ci
```

El script de inicio da prioridad a `../rattle/rattle/build/bazel`. Para usar otra ruta, configura `BAZEL`. La primera compilación puede tardar varios minutos. Solo TSX requiere paquetes de npm. Para abrir una ventana necesitas un entorno gráfico y fuentes compatibles con los idiomas que quieras mostrar.

## Ejecutar la primera pantalla

Usa `./rattle-native` para ejecutar el script del proyecto. Si no tienes un entorno gráfico, basta con el primer comando para ver el estado inicial y el resultado de cada acción.

```sh
./rtn inspect examples/board.rsh @toggle @toggle
./rattle-native run examples/board.rsh
```

![Tablero de diseño con una tarjeta en curso](../board.png)

Abre el [tablero](../../examples/board.rsh) y haz clic en **Finish**. La tarjeta pasa a la columna de tareas terminadas. La segunda acción `@toggle` la devuelve a la posición inicial.

## Editar una pantalla en TSX

El primer comando suma dos puntos a Violet y uno a Mint en el [marcador](../../examples/tailwind.tsx). El segundo abre una ventana nueva y detecta los cambios en los archivos.

```sh
./rattle-native inspect examples/tailwind.tsx @violet.add @violet.add @mint.add
./rattle-native dev examples/tailwind.tsx
```

Suma un punto, cambia `bg-violet-100` por `bg-amber-100` y guarda el archivo. El color cambia y la puntuación se conserva. Si hay un error de tipos, puedes seguir usando la última versión que se compiló correctamente.

## Explorar 100 000 libros

Instala Python 3 y ejecuta cualquiera de los dos comandos. Cada uno crea su propia base de datos temporal de SQLite y la elimina al salir. El primero abre el [catálogo](../../examples/paged.tsx). El segundo se ejecuta en la terminal sin abrir una ventana.

```sh
./rattle-native demo-paging
./rattle-native demo-paging @catalog:scroll:99999 @catalog:select:100000 @catalog:sort:pages @filter=099999
```

Sitúa el foco en la tabla y pulsa Fin (End) para ver las últimas ocho filas. En la terminal, busca `page 99992..100000 of 100000 (8 resident)`. Al ordenar por número de páginas, el ID 100000 sigue seleccionado. Si después buscas `099999`, solo queda un título.

![Los últimos ocho libros con el ID 100000 seleccionado](../paged.png)

## Dependencias de Cargo y Bazel

El paquete de Cargo y el módulo de Bazel se llaman `rattle_native`. Para conservar las importaciones `use rsh::…`, añade `package = "rattle_native"` a la dependencia `rsh` de `Cargo.toml`. Para conservar las etiquetas `@rsh//…`, usa `bazel_dep(name = "rattle_native", repo_name = "rsh")` y actualiza el nombre del módulo en las anulaciones.

El lanzador usa `//compiler:rtnc`. Los scripts existentes pueden seguir compilando `//compiler:rshc` para obtener el mismo compilador en `bazel-bin/compiler/rshc`.

[Ejemplos de configuración](../../README.md#cargo-and-bazel-dependencies)

## Verificar los cambios

El primer comando prueba el compilador y el motor de ejecución. El segundo comprueba los tipos de TypeScript, los dos motores de TSX y los ejemplos.

```sh
./rattle-native test
npm test
```

Para comprobar el recorte del texto sin abrir una ventana, ejecuta `cargo test --locked --no-default-features --features software-drawing`. La [prueba de rendimiento de dibujo](../software-drawing.md) mide cuánto tarda en redibujarse una franja de 18 píxeles tras el primer renderizado, sin cambiar la posición de desplazamiento.

La [demostración de las actualizaciones del árbol](../../diff/proofs/Lib.antt) establece que al aplicar los cambios se reconstruye el árbol de destino. El manejo de eventos en Rust, el dibujo y las consultas de SQLite se prueban por separado.

[TSX, componentes y datos](tsx.md)

## Licencia

Rattle Native se distribuye bajo la [licencia Apache, versión 2.0](../../LICENSE).
