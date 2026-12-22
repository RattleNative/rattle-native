# Pure Rattle Desktop

Este experimento independiente muestra un saludo multilingüe y un contador en una ventana de 600 × 420. Cada clic en **Add one** suma una unidad. El valor se descarta al cerrar la ventana. La aplicación prescinde de TSX y del entorno de ejecución de Rust y no accede a los datos de otras aplicaciones.

En un escritorio Linux x86-64, instala Bash, un compilador de C, pkg-config, los archivos de desarrollo de SDL3, PangoCairo y Cairo, y las fuentes Noto Sans CJK. Se espera una compilación completa de Rattle en `../rattle/rattle` con `build/rattle` y `build/stage5`. Para usar otra ubicación, asigna su ruta absoluta a `RATTLE_ROOT`. Ejecuta estos comandos desde la raíz del repositorio.

```sh
./poc/pure-rattle/build.sh
./out/pure-rattle/desktop
```

Ejecuta `./poc/pure-rattle/test.sh` para iniciar una sesión aislada de Wayland. Necesitas también Sway, grim, wayland-scanner, los archivos de desarrollo del cliente Wayland, binutils, Python 3 e ImageMagick 7. Si falta el protocolo, asigna a `POINTER_XML` la ruta absoluta de `wlr-virtual-pointer-unstable-v1.xml`.

La prueba comprueba los glifos, un clic fuera del botón, dos incrementos y el cierre normal. Las capturas, los registros y los datos de enlace quedan en `out/pure-rattle/test.*`. Solo deben cambiar píxeles del contador de 452 × 114, aunque SDL puede actualizar una zona mayor internamente.

El compilador incorpora AnTT compilado con Rust. La aplicación usa la biblioteca estándar de Rattle y la ABI de C. El código C solo lee la unión de eventos de SDL. El enlace independiente requiere `--unproved` y el experimento carece de prueba formal. Los símbolos no permiten determinar el lenguaje de todas las dependencias indirectas.
