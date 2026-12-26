<p align="center"><img src="assets/logo.svg" width="96" alt="Rustimeter"></p>

<h1 align="center">Rustimeter</h1>

<p align="center"><strong>Español</strong> · <a href="README.en.md">English</a></p>

<p align="center">
  <strong>Tu partida y el rendimiento de tu PC, de un vistazo.</strong><br>
  HUD portátil para Windows x64 escrito en Rust con Win32 y GDI+.
</p>

<p align="center">
  <a href="https://github.com/Nigiriidesalmon/Rustimeter/actions/workflows/windows.yml"><img alt="Pruebas en Windows" src="https://github.com/Nigiriidesalmon/Rustimeter/actions/workflows/windows.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/Nigiriidesalmon/Rustimeter/releases/latest"><img alt="Última versión" src="https://img.shields.io/github/v/release/Nigiriidesalmon/Rustimeter?color=32b991"></a>
  <a href="LICENSE"><img alt="Licencia MIT" src="https://img.shields.io/badge/license-MIT-607484"></a>
</p>

<p align="center">
  <a href="https://github.com/Nigiriidesalmon/Rustimeter/releases/latest"><strong>Descargar para Windows</strong></a> ·
  <a href="docs/GUIA.md">Guía de uso</a> ·
  <a href="CONTRIBUTING.md">Contribuir</a>
</p>

<table>
  <tr>
    <td align="center" width="49%">
      <strong>Cards · Mint</strong><br><br>
      <img src="docs/demo.png" width="428" alt="Tarjetas con FPS, 1% low, tiempo por fotograma, CPU, GPU y RAM">
      <br><br><strong>Vibrant · Amethyst</strong><br><br>
      <img src="docs/vibrant.png" width="464" alt="Evolución de FPS, CPU, GPU, RAM y tiempo por fotograma en Vibrant">
    </td>
    <td align="center" width="51%">
      <strong>Ajustes</strong><br><br>
      <img src="docs/settings.png" width="494" alt="Panel de estilos, paletas, tamaño, opacidad, intervalo y módulos">
    </td>
  </tr>
  <tr>
    <td colspan="2" align="center">
      <strong>Minimal · Amber</strong><br><br>
      <img src="docs/minimal.png" width="798" alt="Barra horizontal Minimal en ámbar">
    </td>
  </tr>
</table>

*Capturas del ejecutable en modo DEMO con valores simulados. Pulsa una imagen para verla a tamaño completo.*

## Primeros pasos

El instalador `Rustimeter-Setup-vX.Y.Z-win64.exe` instala Rustimeter para tu usuario y conserva tus preferencias. **Buscar actualizaciones** consulta GitHub al iniciar. Puedes desactivarlo en Ajustes. **Actualizar** verifica el SHA-256 y ejecuta el instalador. Para seguir en modo portátil, usa el ZIP.

En Ajustes, pulsa «Elegir métricas» para elegir qué datos muestra cada módulo. Por ejemplo, en CPU deja solo °C y W. «Restablecer métricas» recupera las vistas automáticas. «Buscar ahora» consulta GitHub incluso si desactivas la búsqueda al iniciar.

1. Descarga el archivo que termina en `-win64.zip` desde [Releases](https://github.com/Nigiriidesalmon/Rustimeter/releases/latest), extráelo y abre `rustimeter.exe`. El ejecutable portátil se distribuye sin firma digital. Puedes usarlo sin instalar Rust.
2. Arrastra la cabecera o las etiquetas para colocar el HUD. En juegos, prueba el modo **ventana sin bordes**. La pantalla completa exclusiva puede ocultarlo.
3. Haz clic derecho o pulsa **…** para elegir los módulos, el estilo, una de las seis paletas y el intervalo de actualización (250, 500 o 1000 ms).
4. En la parte superior de **Ajustes**, elige **Español** o **English**. Rustimeter aplica y guarda el idioma al instante.
5. Pulsa **Ctrl + Alt + F8** para activar o desactivar **Dejar pasar clics**. Para cambiar la combinación, pulsa el botón con el lápiz en **Atajo de clics** y presiona las teclas nuevas. **Esc** cancela la edición y **Restablecer** recupera el atajo original.

## Inicio con Windows y bandeja del sistema

Guarda la carpeta extraída en una ubicación estable y activa **Ajustes → Iniciar con Windows**. Rustimeter abre el HUD al iniciar sesión con tu usuario, sin solicitar elevación automática. Para desactivarlo, desmarca la casilla antes de eliminar el programa. Si mueves el ejecutable, vuelve a activar la opción desde la nueva ubicación.

El icono de pulso aparece junto al reloj o dentro de la flecha de iconos ocultos. Un clic abre Ajustes. Con el botón derecho puedes cambiar el paso de clics o elegir **Salir de Rustimeter**. Salir guarda las preferencias y mantiene el inicio automático que hayas elegido.

## Qué puedes medir

| Métrica | Fuente y requisitos |
| --- | --- |
| FPS, 1% low y tiempo por fotograma | Eventos ETW del proceso en primer plano. El 1% low requiere al menos 100 intervalos. La cobertura de Vulkan depende del controlador. |
| Carga y frecuencia de CPU | Carga y frecuencia media estimada con los contadores de Windows. Diagnóstico identifica la lectura de respaldo. |
| Temperatura y potencia de CPU | PawnIO si está instalado y accesible, HWiNFO con memoria compartida, LibreHardwareMonitor u OpenHardwareMonitor. Si los proveedores externos no devuelven datos, Windows puede ofrecer una zona ACPI con nombre de CPU. Su temperatura es orientativa y puede diferir de la del paquete. |
| Carga, VRAM, temperatura y potencia de GPU | Primera GPU NVIDIA disponible mediante NVML. Las lecturas dependen del modelo y del controlador. |
| RAM | Memoria física utilizada y total en GiB, según Windows. |

Cuando Windows deniega la captura de FPS, **Ajustes → Reiniciar con permisos (Admin)** permite solicitar acceso. Puedes seguir utilizando las demás métricas sin elevar permisos. Consulta la [guía de captura](docs/GUIA.md#captura-de-fps) y el [diagnóstico rápido](docs/GUIA.md#diagnóstico-rápido) si faltan datos.

## Desarrollo en Rust

La interfaz usa ventanas nativas y transparencia por píxel. Las métricas se leen fuera del hilo de la interfaz. Rustimeter funciona sin Electron, WebView ni inyección de código en juegos. El visor no instala controladores ni envía telemetría.

Con Rust estable para MSVC, las herramientas de C++ de Visual Studio y el SDK de Windows, ejecuta en PowerShell lo siguiente.

```powershell
git clone https://github.com/Nigiriidesalmon/Rustimeter.git
cd Rustimeter
$env:CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
$env:RUSTFLAGS = '-D warnings -C target-feature=+crt-static'
cargo build --locked --release
.\target\x86_64-pc-windows-msvc\release\rustimeter.exe --demo --layout Vibrant --theme Amethyst
```

La [guía de contribución](CONTRIBUTING.md) explica cómo se organiza el código, cómo ejecutar las pruebas y cómo reproducir las capturas. También puedes [informar de un fallo](https://github.com/Nigiriidesalmon/Rustimeter/issues/new) o [consultar las opciones de la línea de comandos](docs/GUIA.md#línea-de-comandos).

## Licencia

[MIT](LICENSE) · [Avisos de las dependencias](THIRD-PARTY-NOTICES.txt)
