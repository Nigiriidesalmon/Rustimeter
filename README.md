# Ferrite HUD

Panel de rendimiento para Windows x64, escrito en Rust. Se mantiene encima de otras ventanas y actualiza las lecturas cada medio segundo. La interfaz se dibuja con Win32 y GDI+.

![Ferrite HUD en modo de demostración, con valores simulados](docs/demo.png)

*La captura utiliza `--demo`. En el modo normal las lecturas que faltan aparecen como guiones o como una opción de configuración.*

## Probar la versión portátil

1. Extrae el ZIP de Windows y abre `ferrite-hud.exe`. No necesitas instalar Rust.
2. Arrastra la cabecera o las etiquetas de la izquierda para mover el panel. Las flechas de la cabecera activan el modo compacto.
3. Pulsa el botón derecho en cualquier parte del panel para volver a la vista completa, cambiar el tamaño o ajustar la opacidad. **Diagnóstico** muestra las lecturas y el estado de cada conexión.
4. Si activas **Dejar pasar clics**, recupera el control con **Ctrl + Alt + F8**. Si otro programa ya usa esa combinación, Ferrite mantiene la interacción habilitada.
5. Cierra el visor desde la X o desde el menú. Los ajustes duran hasta que cierras la aplicación.

Funciona como ventana superpuesta. Para juegos, prueba primero en ventana sin bordes. En pantalla completa exclusiva puede quedar oculto. No se inyecta código en el juego.

## Qué mide

| Indicador | Fuente | Disponibilidad |
| --- | --- | --- |
| CPU | Diferencias de tiempo de kernel, usuario e inactividad mediante `GetSystemTimes` | Uso global. En equipos con más de 64 procesadores lógicos, Windows limita la lectura al grupo del hilo. |
| RAM | `GlobalMemoryStatusEx` | Memoria física utilizada, total y porcentaje. |
| GPU | NVML del controlador NVIDIA | Primer dispositivo NVIDIA. Uso, temperatura, VRAM y potencia según el modelo y el controlador. |
| Temperatura y potencia de CPU | Servidor local de LibreHardwareMonitor | Opcionales. Requieren que el programa externo detecte los sensores. |
| FPS, 1% low y tiempo por fotograma | Eventos DXGI mediante ETW | Función experimental y opcional para la aplicación en primer plano. |

Toda la memoria se expresa en GiB, con 1 GiB igual a 1.073.741.824 bytes. Los gráficos de CPU y FPS muestran hasta 24 muestras recientes. Las barras y los anillos representan uso, salvo el de temperatura, que toma 100 °C como referencia gráfica.

### Sensores de CPU

Si quieres ver grados y vatios, comprueba primero si [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) muestra esas dos lecturas. El visor no puede recuperar un valor que el proveedor no tenga. El proveedor puede tener sus propios requisitos de permisos y controladores.

En LibreHardwareMonitor, configura el servidor web para escuchar solo en `127.0.0.1`, puerto `8085`, y actívalo. Comprueba en tu equipo que `http://127.0.0.1:8085/data.json` devuelve datos. En Ferrite, haz clic en **+ Sensores CPU** y acepta la consulta local. Si usas otro puerto, inicia Ferrite con `--lhm PUERTO`. Esta versión admite HTTP local sin autenticación.

El lector selecciona la primera CPU AMD o Intel y prioriza Tctl/Tdie o Package para temperatura y Package para potencia. El inglés de los nombres de los sensores importa. Solo se conservan las dos medidas. Los fallos de lectura no bloquean la interfaz.

### FPS y 1% low

Activa **Medir FPS con DXGI** en el menú y vuelve al juego. La captura es local y opcional. Se abre una sesión ETW propia llamada `FerriteHUD.DXGI`. Se detiene al desactivar la opción o cerrar normalmente la aplicación. El visor no detiene sesiones de otras aplicaciones.

- El **error 5** indica que Windows ha denegado la sesión. Las sesiones ETW pueden requerir pertenecer a *Performance Log Users* o disponer de permisos de administrador. El visor no modifica permisos ni solicita elevación automática.
- El **error 183** indica que el nombre de la sesión ya está ocupado. Comprueba si hay otra instancia activa.
- El visor cuenta llamadas `Present_Start` de DXGI, descarta `DXGI_PRESENT_TEST` y elige la cadena de presentación más activa del proceso en primer plano. La cifra estima el ritmo de presentación de la aplicación. Puede diferir de los fotogramas que llegan al monitor, especialmente con generación de fotogramas o múltiples ventanas. No hay captura específica para Vulkan, OpenGL o Direct3D 9.
- FPS y ms son la frecuencia y el intervalo medio del último segundo. El **1% low** es el inverso de la media del 1 % de los intervalos más largos de los últimos diez segundos, con al menos cien intervalos y un límite de veinte mil. Los periodos sin eventos de más de dos segundos reinician la muestra.

## Línea de comandos

Desde PowerShell, dentro de la carpeta de la aplicación.

```powershell
.\ferrite-hud.exe --compact --scale 1.25
.\ferrite-hud.exe --lhm 8085 --fps
.\ferrite-hud.exe --report informe.txt --snapshot captura.png
.\ferrite-hud.exe --demo --snapshot demo.png --scale 2
```

`--demo` usa datos fijos identificados como DEMO. `--scale` admite valores de 0.75 a 3. Con `--snapshot` o `--report` se escriben los archivos indicados y el programa termina. El PNG solo contiene el panel. Estas opciones reemplazan el archivo de destino si ya existe.

## Compilar

Usa Windows x64 con [Rust estable](https://rustup.rs/) y las herramientas de compilación de la plataforma. Para el destino MSVC se necesitan las herramientas de C++ y el SDK de Windows.

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
.\target\release\ferrite-hud.exe
```

La comprobación `--smoke-test` crea la ventana oculta, recibe una muestra, cambia la escala, la opacidad y la vista, y cierra el proceso. Devuelve un código distinto de cero ante un fallo. Las pruebas unitarias no requieren una GPU NVIDIA, permisos ETW ni LibreHardwareMonitor. La prueba HTTP utiliza un puerto local temporal.

## Privacidad y alcance

No incluye anuncios, telemetría ni actualizador. La única conexión de la aplicación es la consulta opcional al servidor de bucle local. No incluye controladores, no abre puertos de escucha durante su uso normal y no escribe un historial en disco. No se distribuye ningún componente de NVIDIA, LibreHardwareMonitor ni PresentMon.

La primera versión está dirigida a Windows de 64 bits con GPU NVIDIA. En otros equipos las lecturas independientes de CPU y RAM siguen disponibles. Las funciones pendientes incluyen compatibilidad de GPU con AMD e Intel y validación de FPS frente a capturas de referencia.

## Desarrollo

- `src/metrics.rs`, `src/nvidia.rs` y `src/sensors.rs` obtienen y normalizan los datos.
- `src/fps.rs` gestiona la sesión ETW y los cálculos de fotogramas.
- `src/hud.rs`, `src/canvas.rs` y `src/window.rs` dibujan el panel y gestionan los controles.
- `src/main.rs` gestiona los argumentos, el diagnóstico y la exportación.

Consulta [CONTRIBUTING.md](CONTRIBUTING.md) para probar cambios. Licencia [MIT](LICENSE). Las licencias de las dependencias se recogen en [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

### Referencias técnicas

- [Microsoft · GetSystemTimes](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes)
- [Microsoft · Inicio de sesiones ETW](https://learn.microsoft.com/windows/win32/api/evntrace/nf-evntrace-starttracew)
- [NVIDIA · Consultas NVML](https://docs.nvidia.com/deploy/nvml-api/latest/api/group__nvmlDeviceQueries.html)
- [PresentMon · Identificadores de eventos DXGI](https://github.com/GameTechDev/PresentMon/blob/main/PresentData/ETW/Microsoft_Windows_DXGI.h)
- [LibreHardwareMonitor · Servidor de sensores](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitor.Windows.Forms/Utilities/HttpServer.cs)
