<p align="center">
  <img src="assets/obss_256.png" alt="OBSSOptimizer Logo" width="128" height="128">
</p>

<h1 align="center">OBSSOptimizer</h1>

<p align="center">
  <strong>Analizador, estimador de recursos y optimizador nativo de OBS Studio y Windows para stream y multistream en equipos de bajos recursos (parte de SSuite).</strong>
</p>

---

## Características principales

- **Escaneo completo de OBS Studio y Windows:**
  - Lee `%APPDATA%\obs-studio` (`user.ini`, `global.ini`, `basic.ini`, `plugin_config/vertical-canvas/config.json`, `plugin_manager/modules.json`, colecciones de escenas y el último log).
  - Detecta plugins duplicados o archivos `.old`, además de errores de prioridad GPU D3D11, *rendering/encoding lag* y picos de *audio buffering*.
  - Audita únicamente los ajustes de **Windows** que afectan a OBS: `RUNASADMIN` (prioridad GPU D3D11), Game DVR / AppCapture, MMCSS (`NetworkThrottlingIndex`, `SystemResponsiveness`), suspensión selectiva de USB, exclusiones de Windows Defender y `pagefile.sys`.
- **Estimación de consumo de recursos del PC:**
  - Calcula el uso estimado de **CPU (%)**, **RAM (MB y % del equipo)**, **GPU / VRAM (MB)** y **subida (Mbps)** a partir de la configuración escaneada, con desglose por componente (OBS base + lienzo, Aitum Vertical, capturas/webcams, Chromium/docks, videos/overlays).
- **Recomendaciones priorizadas y aplicables en 1 clic:**
  - Calcula un **Score (0–100)** ponderado por severidad (`CRÍTICO`, `ALTO`, `MEDIO`, `OPCIONAL`).
  - Aplica cambios directos en OBS y `HKCU`, y genera/ejecuta vía **UAC** un script PowerShell verificado para los ajustes que requieren Administrador.
  - Gestor integrado para quitar **docks de navegador personalizados** duplicados.
- **Optimizador completo de escenas:**
  - Permite **sobreescribir la colección actual** (con respaldo automático) o **crear una nueva colección** `<NombreOriginal> (OBSSOptimizer)` sin tocar la original.
  - Configura resoluciones, desactivación automática al ocultarse (`deactivate_when_not_showing`), `shutdown` y límite de FPS en fuentes web, `close_when_inactive` en multimedia, compresión de videos/WebM con alfa (vía **FFmpeg** con `-c:v libvpx` + `-auto-alt-ref 0`) y optimización nativa de imágenes pesadas (`PNG`/`JPG`/`BMP`).
- **Salida protegida y respaldos automáticos:**
  - Muestra la configuración de salida (horizontal y Aitum Vertical) en modo **solo lectura** para no alterar tus bitrates, resoluciones o encoders por accidente.
  - Crea respaldos con `manifest.txt` en `%APPDATA%\OBSSOptimizer\backups` antes de modificar archivos, con restauración en un clic.

## Requisitos

- Windows 10 / 11 (x64)
- Rust toolchain (`rustc` + `cargo`) y `windres` (MinGW-w64) para compilar el ícono nativo `.ico`
- **Opcional:** [FFmpeg](https://ffmpeg.org/) (detectado en `PATH`, `C:\ffmpeg\bin`, `C:\Program Files\ffmpeg\bin` o paquetes de WinGet; también instalable desde la propia app con `winget`).

## Compilación y ejecución

```powershell
# Compilar en modo release
cargo build --release

# Ejecutar la interfaz gráfica
.\target\release\OBSSOptimizer.exe

# Modo diagnóstico en consola (sin modificar archivos)
.\target\release\OBSSOptimizer.exe --scan

# Ejecutar pruebas de integración
cargo test
```

## Estructura del proyecto

```text
obss-optimizer/
├── assets/          # Logo y recursos SSuite (obss_256.png, obss_1024.png, obss.ico, obss.rc)
├── src/
│   ├── main.rs          # Punto de entrada GUI / modo --scan
│   ├── models.rs        # Estructuras de escaneo, recomendaciones y estimación
│   ├── scanner.rs       # Escáner de OBS Studio, logs, plugins y ajustes de Windows
│   ├── recommendations.rs # Motor de recomendaciones, score y estimador de recursos
│   ├── optimizer.rs     # Parcheo seguro de INI/JSON, respaldos, FFmpeg, UAC y tests
│   └── ui.rs            # Interfaz nativa egui/eframe con estética SSuite
├── build.rs         # Compilación de obss.rc (ícono de Windows)
├── Cargo.toml
├── LICENSE
└── README.md
```

---

## Licencia, marcas y transparencia

- **Licencia**: [MIT License](LICENSE).
- **Aviso de marcas**: Este proyecto es independiente y **no está afiliado, patrocinado ni respaldado por OBS Project, Aitum ni Microsoft Corporation**. Todos los nombres de productos pertenecen a sus respectivos propietarios.
- **Transparencia de desarrollo**: Desarrollado como parte de la **SSuite** con asistencia de IA (Google Antigravity) y probado localmente en Windows.
