# Contribuir a Rustimeter

[English](docs/CONTRIBUTING.en.md)

Para informar de un error, incluye la versión de Windows, la familia de CPU o GPU, el controlador si procede y los pasos para reproducirlo. Evita adjuntar volcados, capturas del escritorio o respuestas completas de servicios locales. Los informes pueden incluir datos de hardware.

Para proponer un cambio, crea una rama, añade una prueba y ejecuta las pruebas indicadas abajo. Documenta las condiciones de uso de cada nuevo sensor. Distingue siempre entre una medición de cero y un valor ausente.

## Compilación y pruebas

Usa Rust estable para Windows x64, las herramientas de C++ de Visual Studio y el SDK de Windows. Los siguientes comandos de PowerShell generan la variante MSVC con la biblioteca de ejecución enlazada estáticamente.

```powershell
$env:CARGO_BUILD_TARGET = 'x86_64-pc-windows-msvc'
$env:RUSTFLAGS = '-D warnings -C target-feature=+crt-static'
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
$exe = ".\target\x86_64-pc-windows-msvc\release\rustimeter.exe"
$p = Start-Process $exe -ArgumentList '--smoke-test' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "Falló la prueba de las ventanas" }
```

Las pruebas usan eventos sintéticos y una sección de memoria local de prueba independiente de HWiNFO. El modo `--smoke-test` crea ventanas ocultas y comprueba las 18 combinaciones de estilo y tema en ambos idiomas. Para validar juegos y sensores físicos, consulta las [comprobaciones manuales](#comprobaciones-manuales).

## Organización

- `window.rs` mantiene las ventanas, el bucle de mensajes y la petición explícita de elevación. `settings.rs` comparte geometría de dibujo y de interacción. `config.rs` gestiona preferencias e idioma. `shortcut.rs` valida y registra el atajo del sistema.
- `canvas.rs` contiene las primitivas GDI+. `hud.rs` gestiona historial y composición. Cada diseño vive en `hud/` y las paletas en `palette.rs`.
- `metrics.rs`, `nvidia.rs`, `sensors.rs` y `sensors/` suministran las lecturas. `fps.rs` mantiene la sesión ETW, filtra los eventos y calcula los intervalos.

## Reproducir las capturas

Después de compilar, ejecuta estos comandos desde la raíz del repositorio. Usan la variable `$exe` definida arriba. El modo de demostración usa valores fijos y deja intactas tus preferencias. Revisa los PNG antes de incluirlos en un cambio.

```powershell
Start-Process $exe -Wait -ArgumentList '--demo','--layout','Cards','--theme','Mint','--scale','2','--snapshot','docs\demo.png'
Start-Process $exe -Wait -ArgumentList '--demo','--layout','Vibrant','--theme','Amethyst','--scale','2','--snapshot','docs\vibrant.png'
Start-Process $exe -Wait -ArgumentList '--demo','--layout','Minimal','--theme','Amber','--scale','2','--snapshot','docs\minimal.png'
Start-Process $exe -Wait -ArgumentList '--demo','--settings','--scale','2','--snapshot','docs\settings.png'
```

Para las capturas en inglés, añade `'--lang','en'` y cambia el nombre de salida a `vibrant-en.png` o `settings-en.png`. Cards y Minimal comparten sus capturas entre idiomas.

## Comprobaciones manuales

- Con cada intervalo de actualización, arrastra el HUD durante varios segundos. Repite con Ajustes y deja abierto Diagnóstico durante varios intervalos. Comprueba que tras soltar el ratón o cerrar el cuadro vuelven a llegar lecturas nuevas.
- Comprueba que tanto el clic derecho como el botón de tres puntos abren Ajustes. Arrastra el HUD entre dos monitores y vuelve a abrirlo con una escala diferente.
- Prueba opacidades de 0, 50 y 100 %. Confirma que el texto sigue siendo legible y que se mantiene el arrastre.
- Cambia de estilo, paleta, intervalo y módulos. Cierra y abre el visor. Comprueba también Frametime sin FPS y viceversa.
- Oculta la cabecera y vuelve a abrir Ajustes con el botón derecho. Activa y desactiva el paso de clics con Ctrl + Alt + F8. Prueba un atajo distinto, una combinación ocupada, Esc y Restablecer. Comprueba que sigues teniendo acceso al HUD.
- Cambia de idioma con Ajustes abierto, comprueba los avisos y el diagnóstico y vuelve a abrir el visor. Confirma la persistencia del idioma y del atajo.
- Con HWiNFO compartiendo memoria y un proveedor WMI activo, comprueba que gana HWiNFO. Ciérralo, espera unos segundos y verifica el paso a WMI. Cierra también el proveedor WMI y confirma que quedan carga y frecuencia.
- En una cuenta sin permisos de registro, comprueba que cancelar UAC mantiene la aplicación abierta. Con permisos, verifica en Diagnóstico los proveedores activos y cierra normalmente la sesión.
- Para FPS, registra el juego, la API gráfica, el modo de pantalla y la duración de la muestra. Compara los tiempos con una herramienta de referencia. Comprueba Direct3D 9, DXGI y un juego Vulkan atribuido por DxgKrnl al proceso en primer plano.

Al contribuir aceptas distribuir tus cambios bajo la licencia MIT del repositorio.
