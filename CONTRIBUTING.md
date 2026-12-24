# Contribuir a Ferrite HUD

Para informar de un error, incluye la versión de Windows, la familia de CPU o GPU, el controlador si procede y los pasos para reproducirlo. Evita adjuntar volcados, capturas del escritorio o respuestas completas de servicios locales. Los informes pueden incluir datos de hardware.

Para proponer un cambio, crea una rama, añade una prueba y ejecuta la secuencia de compilación del README. Documenta las condiciones de uso de cada nuevo sensor. Distingue siempre entre una medición de cero y un valor ausente.

## Comprobaciones manuales

- Con cada intervalo de actualización, arrastra el HUD durante varios segundos. Repite con Ajustes y deja abierto Diagnóstico durante varios intervalos. Comprueba que tras soltar el ratón o cerrar el cuadro vuelven a llegar lecturas nuevas.
- Comprueba que tanto el clic derecho como el botón de tres puntos abren Ajustes. Arrastra el HUD entre dos monitores y vuelve a abrirlo con una escala diferente.
- Prueba opacidades de 0, 50 y 100 %. Confirma que el texto sigue siendo legible y que se mantiene el arrastre.
- Cambia de estilo, paleta, intervalo y módulos. Cierra y abre el visor. Comprueba también Frametime sin FPS y viceversa.
- Oculta la cabecera y vuelve a abrir Ajustes con el botón derecho. Prueba el bloqueo y la recuperación con Ctrl + Alt + F8.
- Con HWiNFO compartiendo memoria y un proveedor WMI activo, comprueba que gana HWiNFO. Ciérralo, espera unos segundos y verifica el paso a WMI. Cierra también el proveedor WMI y confirma que quedan carga y frecuencia.
- En una cuenta sin permisos de registro, comprueba que cancelar UAC mantiene la aplicación abierta. Con permisos, verifica en Diagnóstico los proveedores activos y cierra normalmente la sesión.
- Para FPS, registra el juego, la API gráfica, el modo de pantalla y la duración de la muestra. Compara los tiempos con una herramienta de referencia. Comprueba Direct3D 9, DXGI y un juego Vulkan atribuido por DxgKrnl al proceso en primer plano.

Al contribuir aceptas distribuir tus cambios bajo la licencia MIT del repositorio.
