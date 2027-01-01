[English](README.md) | **Español**

# LapiCleaner

Herramienta liviana y portable de limpieza, optimización y mantenimiento para Windows, escrita en **Rust** (menos de 3 MB, sin servicios en segundo plano).

![LapiCleaner](docs/screenshot.png)

## Modos de uso

- **Modo Fácil**: seleccionar con casillas qué incluir (*Basura de Windows*, *Updates Windows*, *Papelera*, *Caché de Navegadores*, *Apps y Juegos*, *Trabajo y Oficina*, *Cookies e Historial*, *Registro* y *Liberar RAM*), revisar **exactamente qué archivos y tamaños se van a eliminar** antes de confirmar y limpiar en un clic.
- **Programas abiertos**: el análisis dice qué programas están usando archivos y elegís con una casilla cuáles cerrar antes de limpiar. Al terminar muestra qué quedó sin borrar y quién lo estaba usando.
- **Modo Pro**: habilita el conjunto completo de 10 herramientas avanzadas.
- **Guía técnica `?` integrada**: cada sección y tarjeta incluye un botón `?` que detalla las APIs de Windows, rutas, claves de registro y garantías de seguridad.

## Funciones incluidas

- **Limpieza Profunda**: archivos temporales de Windows, Papelera nativa (`SHEmptyRecycleBinW`), volcados BSOD/CrashDumps, caché de miniaturas e iconos, logs de Windows (preservando `PFRO.log`), WER, DirectX Shader Cache, historial/logs de Windows Defender, caché de Microsoft Store/Winget/WebView2, **limpieza profunda de Windows Update** (pausa/limpieza/reinicio seguro de `wuauserv`/`bits`/`dosvc` para `SoftwareDistribution\Download` y `DeliveryOptimization`, `DISM /StartComponentCleanup /ResetBase` sobre WinSxS, `Windows.old` / `$WINDOWS.~BT` opcional, drivers OEM antiguos sin uso vía `pnputil` y carpetas descomprimidas `C:\NVIDIA` y `C:\AMD`), navegadores (Chrome, Edge, Brave, Firefox, Opera, Opera GX, Vivaldi) con compactación **SQLite `VACUUM`**, **programas de trabajo y oficina** (Microsoft Office, Outlook clásico/nuevo, Teams clásico/nuevo, Amazon WorkSpaces, WhatsApp Desktop, Slack, Zoom, logs de OneDrive, Adobe, Notion, Telegram y Webex — sin tocar correos, chats ni sesiones), cachés de apps/juegos (Discord, Spotify, Steam, Epic, shaders NVIDIA/AMD, VS Code) y cachés de desarrollo (npm, pip, NuGet, Yarn, pnpm, uv y Go).
- **Limpiador de Registro con respaldo `.reg` automático**: escanea 8 categorías de referencias huérfanas y genera un archivo `.reg` de respaldo antes de modificar claves, con restauración en un clic.
- **RAM, Procesos y Energía**: recorte de Working Set (`EmptyWorkingSet`) sin cerrar aplicaciones activas, monitor de procesos, cambio de planes de energía (`powercfg`) y utilidades nativas (Flush DNS, Reset Winsock, DISM, limpieza WinSxS y Winget).
- **Paginación y Memoria Virtual**: inspección y ajuste de `pagefile.sys`, control de hibernación (`hiberfil.sys`), compresión de memoria y limpieza de pagefile al apagar.
- **Desfragmentación y SSD TRIM**: detecta automáticamente unidades **NVMe/SSD** frente a **HDD** — ejecuta **Re-TRIM** en SSDs (sin desgaste innecesario) y análisis o desfragmentación en discos rígidos mecánicos.
- **Inicio y Servicios de Windows**: habilitación y deshabilitación reversible de programas de inicio (`StartupApproved\Run`) y control de servicios protegiendo los críticos del sistema.
- **Analizador de Disco y Duplicados**: desglose por tipo de archivo, carpetas y archivos más pesados, y detección de duplicados exactos en 3 etapas con hash paralelo **BLAKE3**.
- **Desinstalador**: programas Win32 clásicos y paquetes removibles de Microsoft Store (`AppX`).
- **Privacidad y Trituradora Segura**: ajustes de privacidad de Windows, borrado seguro multipasada (1 pasada de ceros, 3 pasadas DoD 5220.22-M o 7 pasadas con renombrado MFT) y limpieza segura de espacio libre.
- **Actualizaciones Automáticas**: verifica GitHub Releases al iniciar y, en un clic, baja el instalador nuevo y lo aplica en silencio; LapiCleaner se vuelve a abrir solo.

## Descarga

Descargar el instalador `LapiCleaner-Setup-1.6.0.exe` desde [Releases](https://github.com/GonzaCass/LapiCleaner/releases/latest). Se instala para tu usuario en `%LOCALAPPDATA%\Programs\LapiCleaner`, sin pedir administrador, y se desinstala desde Configuración de Windows. También está la versión portable `LapiCleaner-1.6.0-portable-windows-x64.exe`.

- **Requisitos**: Windows 10 / 11 (x64) con WebView2 (incluido por defecto en Windows).
- Para funciones administrativas (Paginación, TRIM/Desfrag, Registro HKLM, Servicios), utilizar el botón **Modo Administrador** dentro de la aplicación.

## Android

LapiCleaner para Android (8.0 o más nuevo) está en [`android/`](android). Bajá `LapiCleaner-1.6.0-android.apk` desde [Releases](https://github.com/GonzaCass/LapiCleaner/releases/latest) y abrilo en el celular. Usa la misma interfaz en React y nunca borra nada sin mostrártelo antes.

- **Limpiar**: temporales, descargas cortadas, miniaturas, estados de WhatsApp ya vistos, carpetas vacías, instaladores APK y la papelera de fotos.
- **Caché de las apps**: vacía la de las apps que elijas. Sin root, Android solo lo permite desde los Ajustes de cada app: un servicio de accesibilidad opcional abre esas pantallas y toca «Borrar caché» por vos, con el botón Detener siempre a la vista. El espacio liberado se mide, no se estima.
- **Bases de datos**: compacta las bases SQLite del almacenamiento compartido. Las dañadas o en uso no se tocan.
- **Archivos y apps**: archivos más grandes, duplicados exactos, tamaño y último uso de cada app, y desinstalar.

Android no deja que una app abra los datos privados de otra sin root, así que esas bases no se pueden compactar.

```bash
cd android
./gradlew assembleRelease
```

Hace falta JDK 17 y el SDK de Android. Sin `android/keystore.properties`, el APK se firma con tu clave de pruebas.

## Compilar desde el código fuente

```powershell
cargo build --release
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" installer\lapicleaner.iss
```

El binario optimizado se genera en `target/release/lapicleaner.exe`.

La interfaz está hecha con React y Tailwind en `web/`. El resultado ya viene en el repo, así que Node solo hace falta para cambiarla: `cd web && npm install && npm run build`.
