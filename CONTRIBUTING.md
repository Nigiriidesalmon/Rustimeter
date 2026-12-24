# Contribuir a Ferrite HUD

Para informar de un error, incluye la versión de Windows, la familia de CPU o GPU, la versión del controlador si procede y los pasos para reproducirlo. Antes de compartir un diagnóstico, comprueba que deseas publicar esas lecturas. Evita adjuntar volcados completos, capturas del escritorio o respuestas completas de servicios locales.

Para proponer un cambio, crea una rama, añade una prueba para el comportamiento nuevo y ejecuta los comandos de la sección de compilación del README. Documenta las condiciones de uso de cada nuevo sensor. Una lectura ausente debe seguir siendo distinta de cero.

## Comprobaciones manuales

- Inicia el visor con los proveedores opcionales desactivados. Mueve la ventana, abre el menú y prueba las escalas de 80 % y 150 %.
- Cambia a modo compacto y vuelve mediante el menú contextual. Prueba el bloqueo y la recuperación con Ctrl + Alt + F8.
- Si trabajas con sensores, comprueba la desconexión del proveedor y su recuperación.
- Para FPS, registra el juego, la API gráfica, el modo de pantalla y la duración de la muestra. Compara los tiempos con una herramienta de referencia y documenta las diferencias.

Al contribuir aceptas distribuir tus cambios bajo la licencia MIT del repositorio.
