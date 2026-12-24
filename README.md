# Ferrite HUD · 0.2.1

Visor de rendimiento para Windows x64, escrito en Rust. Utiliza ventanas Win32 y GDI+ con transparencia por píxel. Las métricas se obtienen fuera del hilo de la interfaz.

![Cards con paleta Mint y valores de demostración](docs/demo.png)

## Corrección de la actualización de métricas

La versión 0.2.1 corrige un bloqueo de las cifras al mover el visor o consultar Diagnóstico. La ventana conserva la última muestra disponible y recupera las actualizaciones aunque Windows haya consumido el aviso anterior. Al actualizar, cierra la instancia anterior y abre el nuevo ejecutable. Se conservan las preferencias.

## Primer uso

Extrae el paquete portátil y abre `ferrite-hud.exe`. No necesitas instalar Rust. Los paquetes locales de desarrollo no están firmados.

- Arrastra la cabecera o las etiquetas para mover el HUD libremente. En juegos, prueba primero la ventana sin bordes. El modo exclusivo puede ocultarlo.
- El botón **…** o un clic derecho abre **Ajustes**. El panel tiene su propia escala. Puedes moverlo desde el título y cerrarlo con **Listo**, **Esc** o la X.
- Las flechas de la cabecera ocultan los controles. El clic derecho sigue disponible. Si ocultas todos los módulos, el HUD conserva un acceso a los ajustes.
- **Dejar pasar clics** permite interactuar con la aplicación que queda debajo. Pulsa **Ctrl + Alt + F8** para recuperar el control. Si la combinación está ocupada, el bloqueo no se activa.
- **Diagnóstico** muestra las lecturas, la fuente de sensores y los proveedores de eventos disponibles. **Cerrar HUD** finaliza la aplicación.

## Apariencia

| Estilo | Qué muestra |
| --- | --- |
| Cards | Tarjetas verticales, anillos y minigráficas. FPS y tiempo por fotograma comparten tarjeta cuando ambos están visibles. |
| Minimal | Barra horizontal con separadores y un botón de ajustes a la derecha. |
| Vibrant | Tarjetas detalladas con series de uso de CPU y GPU, FPS, intervalos individuales y una barra segmentada para RAM. |

![Barra Minimal en Amber](docs/minimal.png)

![Vibrant en Amethyst](docs/vibrant.png)

*Las imágenes del repositorio usan datos simulados identificados como DEMO.*

Combina cada estilo con **Mint**, **Amethyst**, **Amber**, **Cyan**, **Monochrome** o **Thermal**. Thermal interpola verde, amarillo y rojo. Para temperatura los puntos de referencia son 45, 72 y 90 °C. Para carga son 35, 70 y 95 %. Son referencias visuales comunes a todos los dispositivos.

El deslizador de opacidad ajusta el fondo de 0 a 100 % y mantiene legibles los datos. El tamaño va del 75 al 300 % de la escala del monitor. Puedes seleccionar lecturas cada 250, 500 o 1000 ms, y mostrar u ocultar FPS, CPU, GPU, RAM y Frametime por separado. El proveedor de origen puede renovar los datos con menor frecuencia.

![Panel de ajustes con datos de demostración](docs/settings.png)

Se guardan el aspecto, los módulos, el intervalo, la captura, la posición de la ventana y el paso de clics en `%APPDATA%\FerriteHUD\config.json`. Si APPDATA no está definido, se intenta guardar junto al ejecutable. Las escrituras sustituyen el archivo mediante un temporal. El modo demo, las pruebas automáticas y las exportaciones no escriben preferencias. Para cambiar un ajuste con el teclado, usa **Tab**, **Mayús + Tab**, **Espacio** o las flechas en un deslizador.

## Sensores

El visor busca datos válidos en este orden y vuelve a comprobar la disponibilidad en segundo plano.

1. **HWiNFO**. Abre los sensores y activa *Shared Memory Support*. Ferrite lee `Global\HWiNFO_SENS_SM2` en modo de solo lectura y descarta cabeceras inválidas o muestras antiguas. Si el programa deja de compartir lecturas, comprueba el estado de la opción en HWiNFO.
2. **LibreHardwareMonitor** y después **OpenHardwareMonitor**. Mantén abierto uno de ellos y comprueba que detecta la CPU. El lector consulta la clase Sensor en `root\LibreHardwareMonitor` o `root\OpenHardwareMonitor` mediante COM y WMI. No necesitas activar un servidor web.
3. **Windows**. PDH proporciona carga y frecuencia. Si la carga no está disponible, se usa la diferencia de tiempos de procesador de `GetSystemTimes`. La frecuencia publicada por Windows puede coincidir con la nominal y no refleja necesariamente el turbo de cada núcleo.

Se prioriza Tctl/Tdie o la lectura del paquete de CPU y la potencia del paquete. Si solo existe una medida, la otra queda sin valor. Cada proveedor externo gestiona su propio acceso al hardware. Ferrite no instala controladores y no pide permisos de administrador para leer sensores.

Se conserva el argumento opcional `--lhm 8085` para equipos ya configurados con el servidor web local de LibreHardwareMonitor. Solo se consulta `127.0.0.1` si has usado este argumento y no hay resultados de los proveedores anteriores. El puerto solo se usa durante esa ejecución.

Para la RAM se usa `GlobalMemoryStatusEx`. GPU, VRAM, consumo y temperatura gráfica proceden de NVML en la primera GPU NVIDIA disponible. El controlador y el modelo determinan qué campos se pueden leer. Los tamaños de memoria se expresan en GiB.

## Captura de FPS

La captura ETW se inicia si está habilitada y hay algún módulo de fotogramas visible. Ocultar a la vez FPS y Frametime o desactivar la casilla de captura detiene la sesión. La aplicación no solicita elevación automáticamente.

- Si Windows deniega la sesión con el código 5, abre **Ajustes → Reiniciar con permisos (Admin)**. Windows mostrará la solicitud de UAC para el propio ejecutable. Si se cancela, la instancia actual permanece abierta. El programa no cambia la pertenencia a grupos de usuarios. Una cuenta con los permisos de registro adecuados puede iniciar la sesión directamente.
- Si aparece el código 183, comprueba si otra instancia utiliza la sesión `FerriteHUD.DXGI` y pulsa **Reintentar captura**. Ferrite solo detiene su propia sesión al cerrar normalmente.
- Después de aplicar cambios, vuelve al juego. La captura se limita al proceso de la ventana en primer plano. DXGI cubre rutas habituales de Direct3D 10, 11 y 12. Direct3D 9 tiene su propio proveedor. Para rutas sin eventos de presentación de estas API, incluidos juegos Vulkan compatibles, se emplea `DxgKrnl/Present_Info` como alternativa. El controlador debe atribuir esos eventos al proceso en primer plano. Esta ruta no identifica de forma inequívoca la API del juego.
- Se aísla cada cadena de presentación y se elige la más activa. Los eventos del núcleo se contabilizan aparte para evitar duplicados. Las cifras estiman las presentaciones de la aplicación. La generación de fotogramas, las colas de presentación y la composición del escritorio pueden causar diferencias frente a la salida física del monitor.
- **FPS** y **ms** se calculan sobre los intervalos del último segundo. El **1% low** es el inverso de la media del 1 % de intervalos más lentos en los últimos 10 segundos, con al menos 100 intervalos y un máximo de 20 000. La gráfica de Frametime usa los últimos 32 intervalos individuales. Los periodos sin eventos de más de dos segundos reinician la muestra.

## Línea de comandos

```powershell
.\ferrite-hud.exe --settings
.\ferrite-hud.exe --layout Minimal --theme Cyan --opacity 65 --scale 1.25
.\ferrite-hud.exe --compact --no-fps
.\ferrite-hud.exe --fps --report informe.txt --snapshot captura.png
.\ferrite-hud.exe --demo --layout Vibrant --theme Amethyst --snapshot demo.png
```

`--snapshot` exporta únicamente la interfaz de Ferrite. Añade `--settings` para exportar Ajustes. `--report` escribe un diagnóstico local. Estas operaciones reemplazan el destino indicado y terminan el proceso. Los datos de `--demo` son fijos.

## Compilación y pruebas

Usa Rust estable para Windows x64, las herramientas de C++ de Visual Studio y el SDK de Windows. Los siguientes comandos de PowerShell generan la variante MSVC con la biblioteca de ejecución enlazada estáticamente.

```powershell
$env:CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
$env:RUSTFLAGS = '-D warnings -C target-feature=+crt-static'
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
.\target\x86_64-pc-windows-msvc\release\ferrite-hud.exe --smoke-test
```

Las pruebas usan eventos sintéticos y una sección de memoria local de prueba independiente de HWiNFO. El modo `--smoke-test` crea ventanas ocultas y comprueba las 18 combinaciones de estilo y tema. Para validar juegos y sensores físicos, consulta [CONTRIBUTING.md](CONTRIBUTING.md).

## Organización

- `window.rs` mantiene las ventanas, el bucle de mensajes y la petición explícita de elevación. `settings.rs` comparte geometría de dibujo y de interacción. `config.rs` gestiona preferencias.
- `canvas.rs` contiene las primitivas GDI+. `hud.rs` gestiona historial y composición. Cada diseño vive en `hud/` y las paletas en `palette.rs`.
- `metrics.rs`, `nvidia.rs`, `sensors.rs` y `sensors/` suministran las lecturas. `fps.rs` mantiene la sesión ETW, filtra los eventos y calcula los intervalos.

No se inyecta código en juegos, no se escriben trazas ETW en disco y no hay telemetría ni actualizador. El ejecutable no incluye software de terceros de monitorización.

Licencia [MIT](LICENSE). Consulta [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt) para las dependencias.

### Referencias técnicas

- [Microsoft · Sesiones ETW](https://learn.microsoft.com/windows/win32/etw/configuring-and-starting-an-event-tracing-session)
- [Microsoft · ShellExecuteW y runas](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shellexecutew)
- [Microsoft · Contadores de rendimiento de Windows](https://learn.microsoft.com/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw)
- [PresentMon · Identificadores de eventos](https://github.com/GameTechDev/PresentMon/tree/main/PresentData/ETW)
- [HWiNFO](https://www.hwinfo.com/) · [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) · [OpenHardwareMonitor](https://github.com/openhardwaremonitor/openhardwaremonitor)
- [NVIDIA · NVML](https://docs.nvidia.com/deploy/nvml-api/latest/api/group__nvmlDeviceQueries.html)
