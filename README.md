# LapiCleaner

Herramienta liviana y portable de limpieza, optimización y mantenimiento para Windows, escrita en **Rust** (~2.2 MB, sin instalador ni servicios en segundo plano).

![LapiCleaner](docs/screenshot.png)

## Modos de uso

- **Modo Fácil**: seleccionás con checkboxes qué querés incluir (*Basura de Windows*, *Papelera*, *Caché de Navegadores*, *Apps y Juegos*, *Cookies e Historial*, *Registro* y *Liberar RAM*), ves **exactamente qué archivos se van a borrar** antes de confirmar y limpiás en 1 clic.
- **Modo Pro**: desbloquea la suite completa de herramientas avanzadas.
- **Botón `?` en cada sección y tarjeta**: explicación técnica de qué hace cada función, qué rutas o APIs utiliza y qué mantiene intacto.

## Funciones incluidas

- **Limpieza Profunda**: temporales de Windows, Papelera nativa (`SHEmptyRecycleBinW`), volcados BSOD/CrashDumps, miniaturas, logs, WER, DirectX Shader Cache, caché de Windows Update, navegadores (Chrome, Edge, Brave, Firefox, Opera, Opera GX, Vivaldi) con compactación **SQLite `VACUUM`**, apps/juegos (Discord, Spotify, Steam, Epic, shaders NVIDIA/AMD, VS Code) y cachés de desarrollo (npm, pip, NuGet).
- **Limpiador de Registro con backup `.reg` automático**: escanea 8 categorías de referencias huérfanas y genera un respaldo `.reg` antes de modificar nada, con restauración en 1 clic.
- **RAM, Procesos y Energía**: recorte de Working Set (`EmptyWorkingSet`) sin cerrar tus aplicaciones, monitor de procesos, cambio de planes de energía (`powercfg`) y utilidades nativas (Flush DNS, Reset Winsock, DISM, WinSxS, Winget).
- **Paginación y Memoria Virtual**: inspección y ajuste de `pagefile.sys`, control de hibernación (`hiberfil.sys`), compresión de memoria y borrado de pagefile al apagar.
- **Desfragmentación y SSD TRIM**: detecta automáticamente si cada unidad es **NVMe/SSD** (aplica **Re-TRIM** sin desgaste innecesario) o **HDD** (análisis y desfragmentación).
- **Inicio y Servicios de Windows**: activa o desactiva programas de inicio de forma reversible (`StartupApproved\Run`) y controla servicios protegiendo los críticos del sistema.
- **Analizador de Disco y Duplicados**: desglose visual por tipo de archivo, carpetas/archivos más pesados y buscador de duplicados exactos en 3 etapas con hash **BLAKE3**.
- **Desinstalador**: programas Win32 clásicos y aplicaciones removibles de Microsoft Store (`AppX`).
- **Privacidad y Trituradora Segura**: ajustes de privacidad de Windows, borrado seguro multi-pasada (1, 3 pasadas DoD 5220.22-M o 7 pasadas) y limpieza segura de espacio libre.

## Descarga

Descargá el ejecutable portable `LapiCleaner-v1.0.0-windows-x64.exe` desde [Releases](https://github.com/GonzaCass/LapiCleaner/releases/latest).

- **Requisitos**: Windows 10 / 11 (x64) con WebView2 (incluido por defecto en Windows).
- Para funciones de sistema (Paginación, TRIM/Desfrag, Registro HKLM, Servicios), podés usar el botón **Modo Administrador** dentro de la misma app.

## Compilar desde el código fuente

```powershell
cargo build --release
```

El binario optimizado se genera en `target/release/lapicleaner.exe`.
