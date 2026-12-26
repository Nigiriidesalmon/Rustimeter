# Guía de Rustimeter

[Volver al proyecto](../README.md) · [Descargas](https://github.com/Nigiriidesalmon/Rustimeter/releases/latest) · [Cómo contribuir](../CONTRIBUTING.md)

[English guide](GUIDE.md)

## Primer uso

Extrae el paquete portátil y abre `rustimeter.exe`. No necesitas instalar Rust. El ejecutable portátil se distribuye sin firma digital.

- Arrastra la cabecera o las etiquetas para mover el HUD libremente. En juegos, prueba primero la ventana sin bordes. El modo exclusivo puede ocultarlo.
- El botón **…** o un clic derecho abre **Ajustes**. El panel tiene su propia escala. Puedes moverlo desde el título y cerrarlo con **Listo**, **Esc** o la X.
- Las flechas de la cabecera ocultan los controles. El clic derecho sigue disponible. Si ocultas todos los módulos, el HUD conserva un acceso a los ajustes.
- **Dejar pasar clics** permite interactuar con la aplicación que queda debajo del HUD. El panel de Ajustes sigue respondiendo al ratón.
- **Diagnóstico** muestra las lecturas, la fuente de sensores y los proveedores de eventos disponibles. **Cerrar HUD** finaliza la aplicación.

## Inicio con Windows y bandeja del sistema

Guarda la carpeta extraída en una ubicación estable y activa **Ajustes → Iniciar con Windows**. Rustimeter abre el HUD al iniciar sesión con tu usuario, sin solicitar elevación automática. Para desactivarlo, desmarca la casilla antes de eliminar el programa. Si mueves el ejecutable, vuelve a activar la opción desde la nueva ubicación.

El icono de pulso aparece junto al reloj o dentro de la flecha de iconos ocultos. Un clic abre Ajustes. Con el botón derecho puedes cambiar el paso de clics o elegir **Salir de Rustimeter**. Salir guarda las preferencias y mantiene el inicio automático que hayas elegido.

## Idioma y atajo de clics

En la parte superior de **Ajustes** puedes elegir **Español** o **English**. También puedes iniciar el visor con `rustimeter.exe --lang en --settings` o `--lang es`.

**Ctrl + Alt + F8** activa y desactiva el paso de clics incluso cuando estás en otra aplicación. Para personalizarlo, pulsa el botón con el lápiz en **Atajo de clics** y presiona tu combinación. Pulsa **Esc** para cancelar o usa **Restablecer** para recuperar el valor inicial.

- Usa una tecla de función de F1 a F24 salvo F12. Para letras, números y teclas como Insert o Inicio, añade al menos un modificador entre Ctrl, Alt y Mayús. Prueba, por ejemplo, **Ctrl + Mayús + G**.
- Evita las combinaciones que uses para jugar. Windows reserva el atajo global mientras Rustimeter está abierto. Si rechaza la combinación nueva, el atajo anterior sigue activo. Si el atajo guardado no se puede registrar al abrir, el HUD conserva el control del ratón.
- Si olvidas tu atajo, consulta el campo `shortcut` en `%APPDATA%\Rustimeter\config.json`. También puedes cerrar el visor y ejecutarlo con `--settings`.
- En modo DEMO, el selector permite probar la edición sin registrar el atajo del sistema ni guardar preferencias.

## Apariencia

| Estilo | Qué muestra |
| --- | --- |
| Cards | Tarjetas verticales, anillos y minigráficas. FPS y tiempo por fotograma comparten tarjeta cuando ambos están visibles. |
| Minimal | Barra horizontal con separadores y un botón de ajustes a la derecha. |
| Vibrant | Tarjetas detalladas con series de uso de CPU y GPU, FPS, intervalos individuales y una barra segmentada para RAM. |

<img src="minimal.png" alt="Barra Minimal en Amber" width="798">

<img src="vibrant.png" alt="Vibrant en Amethyst" width="464">

*Las imágenes del repositorio usan datos simulados identificados como DEMO.*

Combina cada estilo con **Mint**, **Amethyst**, **Amber**, **Cyan**, **Monochrome** o **Thermal**. Thermal interpola verde, amarillo y rojo. Para temperatura los puntos de referencia son 45, 72 y 90 °C. Para carga son 35, 70 y 95 %. Son referencias visuales comunes a todos los dispositivos.

El deslizador de opacidad ajusta el fondo de 0 a 100 % y mantiene legibles los datos. El tamaño va del 75 al 300 % de la escala del monitor. Puedes seleccionar lecturas cada 250, 500 o 1000 ms, y mostrar u ocultar FPS, CPU, GPU, RAM y Frametime por separado. El proveedor de origen puede renovar los datos con menor frecuencia.

<img src="settings.png" alt="Ajustes en modo de demostración" width="494">

Se guardan el idioma, el atajo, el aspecto, los módulos, el intervalo, la captura, la posición de la ventana y el paso de clics en `%APPDATA%\Rustimeter\config.json`. Si APPDATA no está definido, se intenta guardar junto al ejecutable. Las escrituras sustituyen el archivo mediante un temporal. El modo demo, las pruebas automáticas y las exportaciones no escriben preferencias. Para cambiar un ajuste con el teclado, usa **Tab**, **Mayús + Tab**, **Espacio** o las flechas en un deslizador.

## Sensores

El visor busca datos válidos en este orden y vuelve a comprobar la disponibilidad en segundo plano.

1. **PawnIO**. Rustimeter usa los módulos oficiales para AMD Zen e Intel compatibles. Si el acceso está denegado, pulsa **Reiniciar (Admin)** en el panel de CPU. La potencia se calcula entre dos lecturas del contador de energía. No se instala ningún controlador.
2. **HWiNFO**. Abre los sensores y activa *Shared Memory Support*. Rustimeter lee `Global\HWiNFO_SENS_SM2` en modo de solo lectura y descarta cabeceras inválidas o muestras antiguas. Si el programa deja de compartir lecturas, comprueba el estado de la opción en HWiNFO.
3. **LibreHardwareMonitor** y después **OpenHardwareMonitor**. Mantén abierto uno de ellos y comprueba que detecta la CPU. El lector consulta la clase Sensor en `root\LibreHardwareMonitor` o `root\OpenHardwareMonitor` mediante COM y WMI. No necesitas activar un servidor web.
4. **Windows**. PDH proporciona carga y frecuencia. Si la carga no está disponible, se usa la diferencia de tiempos de procesador de `GetSystemTimes`. El HUD estima la frecuencia media durante la actividad de la CPU con la referencia de Windows (`~MHz`) y el contador `% Processor Performance` sin limitarlo al 100 %. Así puede reflejar el turbo. La cifra resume el intervalo de muestreo y puede diferir del pico de un núcleo. Si falta una de esas lecturas, Diagnóstico indica que se usa `Processor Frequency`, que puede quedarse en la frecuencia nominal.

Se prioriza Tctl/Tdie o la lectura del paquete de CPU y la potencia del paquete. Si solo existe una medida, la otra queda sin valor. Cada proveedor externo gestiona su propio acceso al hardware. Rustimeter lee los sensores sin instalar controladores ni pedir permisos de administrador.

Se conserva el argumento opcional `--lhm 8085` para equipos ya configurados con el servidor web local de LibreHardwareMonitor. Solo se consulta `127.0.0.1` si has usado este argumento y no hay resultados de los proveedores anteriores. El puerto solo se usa durante esa ejecución.

Si los proveedores externos no devuelven datos, Windows puede ofrecer una zona ACPI con nombre de CPU. Su temperatura es orientativa y puede diferir de la del paquete. Se ignoran las zonas genéricas. En Ajustes, «Frecuencia CPU» permite ocultar la frecuencia de respaldo (--no-clock) o volver a mostrarla (--clock).

Para la RAM se usa `GlobalMemoryStatusEx`. GPU, VRAM, consumo y temperatura gráfica proceden de NVML en la primera GPU NVIDIA disponible. El controlador y el modelo determinan qué campos se pueden leer. Los tamaños de memoria se expresan en GiB.

## Captura de FPS

La captura ETW se inicia si está habilitada y hay algún módulo de fotogramas visible. Ocultar a la vez FPS y Frametime o desactivar la casilla de captura detiene la sesión. La aplicación no solicita elevación automáticamente.

- Si Windows deniega la sesión con el código 5, abre **Ajustes → Reiniciar con permisos (Admin)**. Windows mostrará la solicitud de UAC para el propio ejecutable. Si se cancela, la instancia actual permanece abierta. El programa no cambia la pertenencia a grupos de usuarios. Una cuenta con los permisos de registro adecuados puede iniciar la sesión directamente.
- Si aparece el código 183, comprueba si otra instancia utiliza la sesión `Rustimeter.DXGI` y pulsa **Reintentar captura**. Rustimeter solo detiene su propia sesión al cerrar normalmente.
- Después de aplicar cambios, vuelve al juego. La captura se limita al proceso de la ventana en primer plano. DXGI cubre rutas habituales de Direct3D 10, 11 y 12. Direct3D 9 tiene su propio proveedor. Para rutas sin eventos de presentación de estas API, incluidos juegos Vulkan compatibles, se emplea `DxgKrnl/Present_Info` como alternativa. El controlador debe atribuir esos eventos al proceso en primer plano. Esta ruta no identifica de forma inequívoca la API del juego.
- Se aísla cada cadena de presentación y se elige la más activa. Los eventos del núcleo se contabilizan aparte para evitar duplicados. Las cifras estiman las presentaciones de la aplicación. La generación de fotogramas, las colas de presentación y la composición del escritorio pueden causar diferencias frente a la salida física del monitor.
- **FPS** y **ms** se calculan sobre los intervalos del último segundo. El **1% low** es el inverso de la media del 1 % de intervalos más lentos en los últimos 10 segundos, con al menos 100 intervalos y un máximo de 20 000. La gráfica de Frametime usa los últimos 32 intervalos individuales. Los periodos sin eventos de más de dos segundos reinician la muestra.

## Línea de comandos

```powershell
.\rustimeter.exe --settings
.\rustimeter.exe --lang en --settings
.\rustimeter.exe --layout Minimal --theme Cyan --opacity 65 --scale 1.25
.\rustimeter.exe --compact --no-fps
.\rustimeter.exe --fps --report informe.txt --snapshot captura.png
.\rustimeter.exe --demo --layout Vibrant --theme Amethyst --snapshot demo.png
```

`--snapshot` exporta únicamente la interfaz de Rustimeter. Añade `--settings` para exportar Ajustes. `--report` escribe un diagnóstico local. Estas operaciones reemplazan el destino indicado y terminan el proceso. Los datos de `--demo` son fijos.

## Diagnóstico rápido

| Síntoma | Qué comprobar |
| --- | --- |
| El HUD se mueve pero todas las cifras parecen fijas | Si ves **DEMO**, vuelve a abrir el ejecutable sin `--demo`. En modo normal, cierra las versiones anteriores y prueba un intervalo de 250 ms. Al cerrar Diagnóstico o soltar el ratón deben volver a llegar muestras. |
| Los FPS desaparecen al cambiar de ventana | Devuelve el foco al juego. Si sigue vacío, mira el estado de la captura en **Ajustes** y los proveedores disponibles en **Diagnóstico**. |
| Aparecen FPS pero falta el 1% low | Espera a que se acumulen 100 intervalos de presentación del mismo proceso. |
| Solo aparecen el uso y la frecuencia de la CPU | Comprueba los proveedores de [sensores](#sensores) y si alguno muestra datos de temperatura o potencia del paquete. |
| No puedes pulsar el HUD | Pulsa tu atajo de clics (de forma predeterminada, **Ctrl + Alt + F8**). |

Si el problema persiste, [abre una incidencia](https://github.com/Nigiriidesalmon/Rustimeter/issues/new) con la versión de Windows, la versión de Rustimeter y los pasos para reproducirlo. Revisa los informes y recorta cualquier dato personal de las capturas antes de compartirlas.

## Referencias técnicas

- [Microsoft · Sesiones ETW](https://learn.microsoft.com/windows/win32/etw/configuring-and-starting-an-event-tracing-session)
- [Microsoft · ShellExecuteW y runas](https://learn.microsoft.com/windows/win32/api/shellapi/nf-shellapi-shellexecutew)
- [Microsoft · Contadores de rendimiento de Windows](https://learn.microsoft.com/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw)
- [PresentMon · Identificadores de eventos](https://github.com/GameTechDev/PresentMon/tree/main/PresentData/ETW)
- [HWiNFO](https://www.hwinfo.com/) · [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) · [OpenHardwareMonitor](https://github.com/openhardwaremonitor/openhardwaremonitor)
- [NVIDIA · NVML](https://docs.nvidia.com/deploy/nvml-api/latest/api/group__nvmlDeviceQueries.html)
