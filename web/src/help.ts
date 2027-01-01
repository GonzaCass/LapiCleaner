export type Help = { title: string; tech: string; targets: string; safe: string };

export const HELP: Record<string, Help> = {
  easy: {
    title: "Limpieza Rápida (Modo Fácil)",
    tech: "Ejecuta en paralelo (multi-hilo en Rust) las categorías seleccionadas: borra archivos temporales/cachés, compacta bases SQLite de navegadores cerrados, limpia claves obsoletas del Registro con backup automático y recorta memoria RAM ociosa.",
    targets: "Solo las tarjetas que dejes tildadas. Antes de borrar, 'Analizar' te muestra el listado real de archivos y tamaños.",
    safe: "Nunca borra documentos personales, fotos, descargas ni programas instalados. Si un programa abierto está usando archivos, te dice cuál es y vos elegís si cerrarlo. Nunca cierra nada que no marques."
  },
  card_windows_junk: {
    title: "Basura de Windows",
    tech: "Limpia directorios temporales, logs de sistema, informes de errores (WER), volcados BSOD (.dmp), caché de miniaturas, shaders DirectX, historial/logs de Windows Defender, caché de Microsoft Store/Winget/WebView2 y tabla DNS.",
    targets: "%TEMP%, C:\\Windows\\Temp, CrashDumps, C:\\Windows\\Logs (preserva PFRO.log), WER, D3DSCache, thumbcache_*.db, WindowsStore\\LocalCache y Temp\\WinGet.",
    safe: "No borra archivos de sistema activos, cuarentena/firmas de Defender, puntos de restauración ni tus documentos."
  },
  card_win_updates: {
    title: "Actualizaciones de Windows (Profundo)",
    tech: "1) Pausa brevemente wuauserv/bits/dosvc, borra SoftwareDistribution\\Download, PostRebootEventCache, DeliveryOptimization y USOShared\\Logs, y reinicia los servicios. 2) Ejecuta DISM /StartComponentCleanup /ResetBase sobre WinSxS (puede demorar). 3) Limpia versiones viejas duplicadas de drivers en DriverStore con pnputil (sin /force). 4) Limpia carpetas descomprimidas C:\\NVIDIA y C:\\AMD.",
    targets: "SoftwareDistribution\\Download, DeliveryOptimization\\Cache, WinSxS (paquetes reemplazados), DriverStore (solo OEM antiguos sin uso), C:\\NVIDIA, C:\\AMD y NVIDIA\\Downloader. (Windows.old está disponible por separado en Modo Pro → Updates).",
    safe: "100% seguro: nunca borra drivers en uso ni la versión más reciente, nunca toca Puntos de Restauración y reinicia siempre los servicios de Windows Update. Requiere Administrador para WinSxS y DriverStore."
  },
  card_recycle_bin: {
    title: "Papelera de Reciclaje",
    tech: "Invoca directamente la API nativa de Windows SHEmptyRecycleBinW (sin cuadros emergentes) para liberar los clusters ocupados por archivos que ya habías eliminado previamente.",
    targets: "Carpeta oculta $Recycle.Bin en todas las particiones locales montadas.",
    safe: "Vacía únicamente lo que ya enviaste a la Papelera. Una vez vaciada, esos archivos no se pueden restaurar desde la Papelera."
  },
  card_browser_cache: {
    title: "Caché de Navegadores",
    tech: "Elimina archivos temporales de páginas web (imágenes, scripts, Code Cache, GPUCache, Media Cache) y ejecuta SQLite VACUUM en navegadores cerrados para desfragmentar sus bases de datos internas.",
    targets: "Perfiles Default/Profile* de Chrome, Edge, Brave, Opera, Opera GX, Vivaldi y Firefox (Cache, Code Cache, GPUCache, ShaderCache).",
    safe: "NO borra contraseñas guardadas, marcadores, extensiones ni tus sesiones abiertas (cookies). Si el navegador está abierto, omite archivos bloqueados."
  },
  card_apps_gaming: {
    title: "Apps y Juegos",
    tech: "Limpia cachés de contenido descargado (imágenes, previsualizaciones, webcache y shaders compilados antiguos de GPU) que apps como Discord, Spotify, Steam, Epic y VS Code acumulan con los meses.",
    targets: "Discord (Cache/Code Cache/GPUCache), Spotify\\Storage, Steam\\htmlcache, Epic webcache, NVIDIA/AMD DXCache/GLCache y VS Code Cache.",
    safe: "NO borra tus juegos instalados, partidas guardadas, chats ni credenciales. Los drivers de video recompilan shaders nuevos automáticamente al jugar."
  },
  card_work_apps: {
    title: "Trabajo y Oficina",
    tech: "Limpia cachés WebView2, temporales de adjuntos, logs de diagnóstico y cachés de previews de aplicaciones laborales: Microsoft Office, Outlook (clásico y nuevo), Teams (clásico y nuevo), Amazon WorkSpaces, WhatsApp Desktop, Slack, Zoom, logs de OneDrive, Adobe Acrobat/CC, Notion, Telegram y Webex.",
    targets: "Office 16.0 (Wef/WebServiceCache/OTele), Content.Outlook, Olk\\EBWebView, MSTeams\\EBWebView y Logs, Amazon WorkSpaces (logs/cache/WebView2), WhatsAppDesktop\\LocalCache\\EBWebView y TempState, Slack, Zoom\\logs, OneDrive\\logs, Adobe Cache.",
    safe: "NO borra correos (.ost/.pst), ni documentos de Office/OneDrive, ni chats de WhatsApp/Teams/Slack, ni perfiles de Amazon WorkSpaces ni sesiones iniciadas."
  },
  card_browser_privacy: {
    title: "Cookies e Historial",
    tech: "Elimina las bases de datos de historial de navegación, enlaces visitados, autocompletado de URLs y archivos de cookies/tracking de tus navegadores.",
    targets: "History, Visited Links, Top Sites, Network\\Cookies y QuotaManager en tus perfiles de navegador.",
    safe: "Opcional y desmarcado por defecto: al borrar cookies deberás volver a iniciar sesión en tus sitios web (no borra contraseñas guardadas)."
  },
  card_registry: {
    title: "Limpieza del Registro",
    tech: "Escanea 8 zonas seguras del Registro de Windows buscando rutas que apuntan a archivos .exe/.dll/.wav/.ttf que ya no existen en el disco y elimina esas referencias huérfanas.",
    targets: "SharedDLLs, App Paths, MuiCache, Run roto, Fonts, FirewallRules huérfanas, Uninstall obsoletos y SoundEvents.",
    safe: "Antes de borrar una sola clave, genera un archivo .reg de respaldo automático en %LOCALAPPDATA%\\LapiCleaner\\backups\\ que podés restaurar en 1 clic."
  },
  card_ram_optimize: {
    title: "Liberar RAM (Working Set Trim)",
    tech: "Llama a la API Win32 EmptyWorkingSet() sobre procesos de usuario en segundo plano. Le indica al gestor de memoria de Windows que mueva las páginas de RAM que esas apps reservaron pero no están usando actualmente hacia la lista Standby/disponible.",
    targets: "Procesos de usuario abiertos (excluye automáticamente el kernel de Windows, dwm.exe, Defender y el propio LapiCleaner/WebView2).",
    safe: "NO cierra ningún programa ni hace perder datos no guardados. Si una app vuelve a necesitar esa memoria, Windows se la devuelve al instante."
  },
  cleaner: {
    title: "Limpieza Profunda (Modo Pro)",
    tech: "Motor modular basado en reglas individuales por categoría (Windows, Navegadores, Apps/Gaming y Cachés de Desarrollo como npm/pip/NuGet). Permite inspección granular de rutas exactas antes de ejecutar.",
    targets: "Solo las reglas individuales que marques. Cada tarjeta muestra el botón 'Ver qué borra' con los archivos más pesados detectados.",
    safe: "Muestra advertencias claras en reglas sensibles (Cookies o Prefetch) y salta archivos en uso."
  },
  registry: {
    title: "Limpiador de Registro + Backups .reg",
    tech: "Verifica en disco la existencia de cada archivo referenciado por claves del Registro (HKCU y HKLM). Exporta automáticamente en formato estándar Windows Registry 5.00 (.reg) los valores exactos antes de eliminarlos.",
    targets: "HKLM\\SOFTWARE\\...\\SharedDLLs, App Paths, Fonts, FirewallRules, Uninstall y HKCU\\...\\MuiCache, Run, AppEvents.",
    safe: "Solo marca referencias cuyo archivo destino no existe en disco. Incluye listado de backups con botón 'Restaurar' (reg import)."
  },
  optimizer: {
    title: "RAM, Procesos y Rendimiento",
    tech: "Combina recorte de Working Set (EmptyWorkingSet), gestión de procesos activos (OpenProcess/TerminateProcess), cambio de planes de energía vía powercfg y herramientas nativas de mantenimiento (DISM, netsh, ipconfig, winget).",
    targets: "Procesos no protegidos, esquemas de energía de Windows y componentes de red/imagen del sistema.",
    safe: "Los procesos críticos de Windows (csrss, lsass, dwm, svchost, explorer, etc.) están bloqueados contra cierre accidental."
  },
  power_plans: {
    title: "Planes de Energía de Windows",
    tech: "Consulta los GUIDs de energía del sistema con powercfg /list y activa el esquema elegido con powercfg /setactive. El botón 'Máximo Rendimiento' duplica el esquema oculto de Windows Workstation (e9a42b02-...).",
    targets: "Política de frecuencias de CPU, suspensión de USB/PCIe y estado de reposo del procesador.",
    safe: "100% reversible en cualquier momento. En notebooks enchufadas da máxima respuesta; en batería conviene 'Equilibrado'."
  },
  sys_utils: {
    title: "Utilidades Nativas de Sistema",
    tech: "Ejecuta comandos oficiales de Windows sin abrir consola: Flush DNS (ipconfig /flushdns), Winsock Reset (repara pila TCP/IP), DISM CheckHealth (verifica corrupción de Windows), WinSxS Cleanup (borra versiones viejas de actualizaciones) y Winget (lista apps desactualizadas).",
    targets: "Caché DNS, catálogo Winsock, almacén de componentes WinSxS e índice de paquetes winget.",
    safe: "Todas son utilidades oficiales integradas en Windows. DISM y Winsock requieren ejecutar como Administrador."
  },
  paging: {
    title: "Paginación, Hibernación y Memoria Virtual",
    tech: "Inspecciona y configura el archivo de paginación (pagefile.sys) mediante WMI/CIM (Win32_PageFileSetting), controla el archivo de hibernación (hiberfil.sys vía powercfg /hibernate) y la compresión de memoria en RAM (Get/Enable/Disable-MMAgent).",
    targets: "C:\\pagefile.sys, C:\\swapfile.sys, C:\\hiberfil.sys y HKLM\\...\\Memory Management\\ClearPageFileAtShutdown.",
    safe: "Desactivar hibernación en PC de escritorio puede liberar 6–32 GB al instante. Los cambios de tamaño de pagefile aplican tras reiniciar Windows."
  },
  defrag: {
    title: "Desfragmentación y SSD TRIM",
    tech: "Consulta Get-PhysicalDisk / Get-Volume para detectar si cada unidad es NVMe/SSD o HDD mecánico. En SSD ejecuta defrag /L (Re-TRIM, avisa a la controladora qué bloques están libres); en HDD ejecuta análisis (/A) y desfragmentación (/D).",
    targets: "Tabla de bloques libres en SSDs (TRIM) o reordenamiento secuencial de sectores en discos rígidos mecánicos (HDD).",
    safe: "Protección inteligente: jamás te sugiere desfragmentar un SSD (lo cual causaría escrituras innecesarias); usa exclusivamente Re-TRIM."
  },
  startup: {
    title: "Inicio y Servicios de Windows",
    tech: "Lee entradas Run/Run32 en HKCU/HKLM y carpetas Startup. Al desactivar, escribe el flag binario estándar de Windows en StartupApproved\\Run (exactamente igual que el Administrador de Tareas) y controla servicios vía sc.exe.",
    targets: "Claves Run / StartupApproved, carpetas shell:startup y servicios registrados en el Service Control Manager.",
    safe: "Desactivar apps al inicio es 100% reversible. Los servicios críticos del kernel/red/seguridad están protegidos contra detención."
  },
  disk: {
    title: "Analizador de Disco y Duplicados (BLAKE3)",
    tech: "Recorre la carpeta elegida para clasificar espacio por extensión y detectar archivos grandes. El buscador de duplicados usa 3 etapas: 1) agrupa por tamaño exacto en bytes, 2) hash parcial BLAKE3 (16 KB inicio+fin) y 3) hash BLAKE3 completo en paralelo.",
    targets: "Solo lectura durante el escaneo en la ruta que elijas.",
    safe: "Al eliminar desde esta pantalla, los archivos se envían de forma segura a la Papelera de Reciclaje (SHFileOperationW con FOF_ALLOWUNDO)."
  },
  uninstaller: {
    title: "Desinstalador y Apps Store (AppX)",
    tech: "Combina el inventario de programas Win32 (claves Uninstall de 64 y 32 bits) con paquetes UWP/Microsoft Store removibles (Get-AppxPackage) excluyendo frameworks y componentes críticos del sistema.",
    targets: "Lanza el desinstalador nativo del programa elegido o ejecuta Remove-AppxPackage para apps Store.",
    safe: "Filtra paquetes marcados como NonRemovable o System para no romper funciones base de Windows."
  },
  privacy: {
    title: "Privacidad y Trituradora Segura",
    tech: "Modifica claves de políticas oficiales de Windows (AdvertisingInfo, ContentDeliveryManager, DataCollection, DeliveryOptimization, GameBar y MenuShowDelay) y ofrece borrado seguro criptográfico.",
    targets: "Claves de privacidad en HKCU/HKLM y archivos que elijas manualmente en la Trituradora.",
    safe: "Todos los switches de privacidad son reversibles. En cambio, la Trituradora es irreversible por diseño."
  },
  shredder: {
    title: "Trituradora Segura de Archivos",
    tech: "Abre cada archivo en modo escritura, sobrescribe todos sus bytes en disco (1 pasada de ceros, 3 pasadas DoD 5220.22-M [0x00, 0xFF, aleatorio] o 7 pasadas), fuerza volcado físico (sync_all), renombra el archivo a un nombre aleatorio para limpiar la entrada MFT y luego lo elimina.",
    targets: "Únicamente los archivos que selecciones manualmente.",
    safe: "⚠️ Operación irreversible: los archivos destruidos NO pasan por la Papelera y no pueden recuperarse con herramientas forenses."
  },
  wipe_free: {
    title: "Limpiar Espacio Libre",
    tech: "Crea un archivo temporal relleno de ceros en bloques de 4 MB hasta el límite en MB que elijas (reservando siempre al menos 512 MB libres), fuerza escritura a disco y lo borra de inmediato para sobrescribir sectores marcados como libres de archivos borrados en el pasado.",
    targets: "Solo espacio libre no asignado en la unidad seleccionada.",
    safe: "No toca ningún archivo existente y mantiene siempre un margen mínimo de 512 MB libres para no trabar Windows."
  },
  status: {
    title: "Mi PC (Telemetría en Vivo)",
    tech: "Consulta en tiempo real contadores de CPU, uso de memoria física y virtual, tiempo de actividad del sistema y espacio disponible por partición mediante la librería nativa sysinfo.",
    targets: "Lectura pasiva de métricas del hardware y sistema operativo.",
    safe: "100% solo lectura; consume recursos mínimos y se actualiza cada 15 segundos."
  },
  updater: {
    title: "Actualizaciones Automáticas",
    tech: "Consulta por HTTPS el último release estable en GitHub (api.github.com/repos/GonzaCass/LapiCleaner/releases/latest) al iniciar y al pulsar el botón. Si hay una versión nueva, descarga el ejecutable oficial, valida su cabecera PE ('MZ'), reemplaza el binario actual y reinicia la app automáticamente.",
    targets: "Únicamente descargas firmadas desde github.com/GonzaCass/LapiCleaner/releases/download/.",
    safe: "No envía telemetría ni datos personales. Nunca actualiza sin tu confirmación en el modal."
  }
};
