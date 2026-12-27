# OBSSOptimizer — v0.1 (Lanzamiento inicial)

Aplicación de escritorio nativa escrita en **Rust** (`egui`/`eframe`) como parte de la **SSuite**, enfocada en escanear, estimar el consumo de recursos y optimizar **OBS Studio** y los **ajustes de Windows que afectan a OBS** para exprimir la máxima calidad posible en **stream** y **multistream** en equipos de bajos recursos.

## ¿Qué incluye esta versión v0.1?

### Escáner completo de OBS y Windows
- Inspecciona automáticamente `%APPDATA%\obs-studio`: `global.ini`, `user.ini`, `basic.ini`, `plugin_config/vertical-canvas/config.json` (**Aitum Vertical**), `plugin_manager/modules.json`, colecciones de escenas y el último log de OBS.
- Detecta plugins duplicados o archivos `.old`, fallos de prioridad GPU D3D11, *rendering/encoding lag* y picos de *audio buffering*.
- Audita los ajustes de **Windows** relevantes para OBS: `RUNASADMIN` (prioridad GPU D3D11), Game DVR / AppCapture, MMCSS (`NetworkThrottlingIndex`, `SystemResponsiveness`), suspensión selectiva de USB, exclusiones de Windows Defender y `pagefile.sys`.
- Incluye modo diagnóstico por consola: `OBSSOptimizer.exe --scan`.

### Estimación de consumo de recursos del PC
- Calcula el consumo aproximado de la configuración escaneada con barras visuales y etiqueta global (**`LIGERO`**, **`MODERADO`**, **`EXIGENTE`**):
  - **CPU estimada (%)** según hilos del equipo, encoder, FPS y fuentes activas.
  - **RAM estimada (MB y % del PC)**.
  - **GPU / VRAM estimada**.
  - **Subida estimada (Mbps)** (horizontal + vertical).
- Desglose por componente: OBS base + lienzo/encoder, Aitum Vertical (+ Backtrack), capturas/webcams, fuentes web y docks Chromium, y videos/overlays.

### Recomendaciones aplicables en 1 clic
- **Score (0–100)** ponderado por severidad (`CRÍTICO`, `ALTO`, `MEDIO`, `OPCIONAL`) y filtros por categoría.
- Aplicación directa de ajustes de OBS (`ProcessPriority`, `BrowserHWAccel`, `SaveProjectors`, `backtrack` de Aitum Vertical en raíz y `canvas[0]`, deshabilitación de `win-capture-audio`, `deactivate_when_not_showing`, `shutdown` y límite de FPS en navegadores) y ajustes `HKCU` de Windows.
- **Gestor inline de docks web personalizados:** permite quitar docks duplicados directamente desde la tarjeta.
- **Ejecución elevada vía UAC verificada:** genera y ejecuta un script PowerShell para ajustes de Administrador (limpieza de DLLs duplicadas/`.old`, MMCSS, USB, exclusiones de Windows Defender y pagefile) y confirma el estado en `%APPDATA%\OBSSOptimizer\admin_status.json`.
- **Seguimiento real de videos/WebM:** detecta y registra en `optimized_media.json` los archivos ya aligerados (incluye soporte de instalación de FFmpeg vía `winget` desde la app).

### Optimizador completo de escenas
- Pestaña **«Optimizar Escenas»** para ajustar resoluciones, FPS, formatos y compresión de toda una colección o de todas las colecciones encontradas:
  - **Crear nueva colección** `<NombreOriginal> (OBSSOptimizer)` dejando intacta la original y sus archivos.
  - **Sobreescribir la colección actual** con respaldo automático previo (`_original.<ext>` para medios).
- Recomprime videos/WebM con **FFmpeg** preservando el canal alfa en VP8 (`-c:v libvpx` antes de `-i` + `-auto-alt-ref 0` + `alpha_mode=1`) y optimiza imágenes pesadas (`PNG`/`JPG`/`BMP`) de forma nativa en Windows (`System.Drawing`).

### Salida protegida, respaldos e identidad SSuite
- La configuración de **salida** (horizontal y vertical) se muestra en modo **solo lectura** para no alterar bitrates, resoluciones ni encoders por accidente.
- Respaldo automático con `manifest.txt` en `%APPDATA%\OBSSOptimizer\backups` antes de cada cambio y restauración en un clic.
- Logo e ícono nativo `.ico` diseñados sobre la misma línea visual de la **SSuite** (`#FF5468` sobre squircle oscuro topográfico).

## Instalación sencilla (Windows x64)
1. **Recomendado (instalador automático `.exe`):** descarga **`OBSSOptimizer-setup-v0.1.exe`**, ejecútalo y sigue el asistente (no requiere permisos de Administrador, crea acceso directo en Menú Inicio/Escritorio e incluye desinstalador en *Aplicaciones instaladas*).
2. **Alternativa portable (`.zip`):** descarga **`OBSSOptimizer-v0.1-windows-x64.zip`**, descomprímelo y ejecuta `OBSSOptimizer.exe`.

## Requisitos
- Windows 10 / 11 (64-bit)
- OBS Studio (x64)
- **Opcional:** FFmpeg (para compresión de videos y WebM; instalable desde la propia app con `winget`).

## Transparencia y licencia
- **Licencia:** MIT (`LICENSE`).
- Proyecto independiente no afiliado con OBS Project, Aitum ni Microsoft Corporation.
- Desarrollado con asistencia de IA (Google Antigravity) y probado localmente en Windows con `cargo test` (`5/5` pruebas de integración aprobadas).
