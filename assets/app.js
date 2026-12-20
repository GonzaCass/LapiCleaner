// ==================== IPC BRIDGE ====================
let _nextId = 1;
const _pending = new Map();

window.__lapiReceive = function (env) {
  const entry = _pending.get(env.id);
  if (!entry) return;
  _pending.delete(env.id);
  if (env.ok) entry.resolve(env.data);
  else entry.reject(new Error(env.error || "Error"));
};

window.__lapiProgress = function (ev) {
  const fill = document.getElementById("animBarFill");
  const status = document.getElementById("animStatusText");
  if (fill && typeof ev.pct === "number") fill.style.width = `${Math.min(100, Math.max(5, ev.pct))}%`;
  if (status && ev.text) status.textContent = ev.text;
};

function invoke(cmd, payload) {
  return new Promise((resolve, reject) => {
    const id = _nextId++;
    _pending.set(id, { resolve, reject });
    const msg = payload !== undefined ? { id, cmd, payload } : { id, cmd };
    window.ipc.postMessage(JSON.stringify(msg));
  });
}

// ==================== UTILS ====================
function fmtBytes(bytes) {
  if (!bytes || bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let i = 0, val = bytes;
  while (val >= 1024 && i < units.length - 1) { val /= 1024; i++; }
  return `${val.toFixed(i === 0 ? 0 : 1)} ${units[i]}`;
}

function fmtUptime(sec) {
  const d = Math.floor(sec / 86400);
  const h = Math.floor((sec % 86400) / 3600);
  const m = Math.floor((sec % 3600) / 60);
  return d > 0 ? `${d}d ${h}h ${m}m` : `${h}h ${m}m`;
}

function esc(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function toast(msg, type = "ok") {
  const box = document.getElementById("toastContainer");
  const el = document.createElement("div");
  el.className = `toast ${type}`;
  el.textContent = msg;
  box.appendChild(el);
  setTimeout(() => el.remove(), 3800);
}

// ==================== TECHNICAL HELP (?) ====================
const TECH_HELP = {
  easy: {
    title: "Limpieza Rápida (Modo Fácil)",
    tech: "Ejecuta en paralelo (multi-hilo en Rust) las categorías seleccionadas: borra archivos temporales/cachés, compacta bases SQLite de navegadores cerrados, limpia claves obsoletas del Registro con backup automático y recorta memoria RAM ociosa.",
    targets: "Solo las tarjetas que dejes tildadas. Antes de borrar, 'Analizar' te muestra el listado real de archivos y tamaños.",
    safe: "Nunca borra documentos personales, fotos, descargas ni programas instalados. Los archivos en uso por Windows se omiten sin error."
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

function openHelp(key) {
  const info = TECH_HELP[key] || TECH_HELP.easy;
  document.getElementById("helpModalTitle").textContent = info.title;
  document.getElementById("helpModalTech").textContent = info.tech;
  document.getElementById("helpModalTargets").textContent = info.targets;
  document.getElementById("helpModalSafe").textContent = info.safe;
  document.getElementById("helpModal").classList.remove("hidden");
}

function openCardHelp(ev, key) {
  ev.preventDefault();
  ev.stopPropagation();
  openHelp(key);
}

function closeHelpModal() {
  document.getElementById("helpModal").classList.add("hidden");
}

document.addEventListener("keydown", e => {
  if (e.key === "Escape") {
    closeHelpModal();
    closeDetailModal();
    closeUpdateModal();
  }
});

// ==================== AUTOMATIC UPDATES ====================
let latestUpdateInfo = null;

async function checkForUpdates(silent = false) {
  const btn = document.getElementById("btnCheckUpdate");
  if (!silent && btn) { btn.disabled = true; btn.textContent = "⏳ Buscando..."; }
  try {
    const info = await invoke("CheckForUpdates");
    latestUpdateInfo = info;
    if (info.current_version) {
      const lbl = document.getElementById("appVersionLabel");
      if (lbl) lbl.textContent = info.current_version;
    }
    if (info.update_available) {
      if (btn) {
        btn.classList.add("has-update");
        btn.textContent = `⬆️ Nueva ${info.latest_version}`;
      }
      if (!silent) openUpdateModal(info);
      else toast(`Nueva versión ${info.latest_version} disponible.`, "ok");
    } else {
      if (btn) {
        btn.classList.remove("has-update");
        btn.textContent = "✓ Al día";
      }
      if (!silent) toast(`Ya tenés la última versión (${info.current_version}).`, "ok");
    }
  } catch (e) {
    if (btn) btn.textContent = "↻ Buscar actualización";
    if (!silent) toast(e.message, "err");
  } finally {
    if (btn) btn.disabled = false;
  }
}

function handleUpdateClick() {
  if (latestUpdateInfo && latestUpdateInfo.update_available) {
    openUpdateModal(latestUpdateInfo);
  } else {
    checkForUpdates(false);
  }
}

function openUpdateModal(info) {
  document.getElementById("updModalTitle").textContent = `Actualización ${info.latest_version}`;
  document.getElementById("updModalMeta").textContent =
    `Versión actual: ${info.current_version} → Nueva: ${info.latest_version}` +
    (info.asset_size ? ` (${fmtBytes(info.asset_size)})` : "");
  document.getElementById("updModalNotes").textContent = info.notes || "Nueva versión estable disponible en GitHub.";
  const installBtn = document.getElementById("btnInstallUpdate");
  if (installBtn) {
    installBtn.textContent = info.download_url ? "⬇️ Descargar e instalar" : "🌐 Abrir página de descarga";
  }
  document.getElementById("updateModal").classList.remove("hidden");
}

function closeUpdateModal() {
  document.getElementById("updateModal").classList.add("hidden");
}

async function installAvailableUpdate() {
  if (!latestUpdateInfo) return;
  if (!latestUpdateInfo.download_url) {
    window.open(latestUpdateInfo.release_url || "https://github.com/GonzaCass/LapiCleaner/releases/latest", "_blank");
    return;
  }
  const btn = document.getElementById("btnInstallUpdate");
  btn.disabled = true; btn.textContent = "⏳ Descargando...";
  try {
    const r = await invoke("InstallUpdate", { download_url: latestUpdateInfo.download_url });
    toast(r.message, "ok");
  } catch (e) {
    toast(e.message, "err");
    btn.disabled = false; btn.textContent = "⬇️ Descargar e instalar";
  }
}

// ==================== EASY / PRO MODE & NAVIGATION ====================
const TAB_TITLES = {
  easy: "Limpieza Rápida",
  status: "Mi PC",
  cleaner: "Limpieza Profunda",
  registry: "Registro + Backup",
  optimizer: "RAM y Procesos",
  paging: "Paginación y Swap",
  defrag: "Desfrag y TRIM",
  startup: "Inicio y Servicios",
  disk: "Disco y Duplicados",
  uninstaller: "Desinstalador",
  privacy: "Privacidad y Trituradora",
};

const loadedTabs = new Set();
let currentMode = "easy";
let currentTab = "easy";

function setAppMode(mode) {
  currentMode = mode;
  document.getElementById("btnModeEasy").classList.toggle("active", mode === "easy");
  document.getElementById("btnModePro").classList.toggle("active", mode === "pro");
  document.querySelector(".nav-easy").classList.toggle("hidden", mode !== "easy");
  document.querySelector(".nav-pro").classList.toggle("hidden", mode !== "pro");

  if (mode === "easy" && !["easy", "disk", "status"].includes(currentTab)) {
    switchTab("easy");
  } else {
    highlightNav(currentTab);
  }
}

function highlightNav(tab) {
  document.querySelectorAll(".nav-item").forEach(b => b.classList.toggle("active", b.dataset.tab === tab));
}

function switchTab(tab) {
  currentTab = tab;
  highlightNav(tab);
  document.querySelectorAll(".view").forEach(v => v.classList.toggle("active", v.id === `view-${tab}`));
  document.getElementById("pageTitle").textContent = TAB_TITLES[tab] || "LapiCleaner";

  if (!loadedTabs.has(tab)) {
    loadedTabs.add(tab);
    if (tab === "cleaner") loadCleanerRules();
    if (tab === "registry") loadRegistryBackups();
    if (tab === "optimizer") { loadPowerPlans(); loadProcesses(); }
    if (tab === "paging") loadPagingStatus();
    if (tab === "defrag") loadDefragDrives();
    if (tab === "startup") loadStartupItems();
    if (tab === "uninstaller") loadSoftwareList();
    if (tab === "privacy") loadPrivacyTweaks();
  }
}

document.querySelectorAll(".nav-item").forEach(btn => {
  btn.addEventListener("click", () => switchTab(btn.dataset.tab));
});

// ==================== OVERVIEW & ADMIN ====================
let appIsAdmin = false;
let adminBannerDismissed = false;

function dismissAdminBanner() {
  adminBannerDismissed = true;
  const b = document.getElementById("adminRecommendBanner");
  if (b) b.classList.add("hidden");
}

function syncAdminIndicators(isAdmin) {
  appIsAdmin = !!isAdmin;
  const banner = document.getElementById("adminRecommendBanner");
  if (banner) {
    banner.classList.toggle("hidden", appIsAdmin || adminBannerDismissed);
  }
  document.querySelectorAll(".ec-admin-pill").forEach(el => {
    el.classList.toggle("hidden", appIsAdmin);
  });
  if (allCleanerRules.length) renderCleanerRules();
}

async function refreshOverview() {
  try {
    const info = await invoke("GetSystemOverview");
    document.getElementById("topCpu").textContent = `${info.cpu_usage_percent.toFixed(0)}%`;
    document.getElementById("topRam").textContent = `${info.memory_usage_percent.toFixed(0)}%`;
    const cDrive = info.drives.find(d => d.mount_point.toUpperCase().startsWith("C")) || info.drives[0];
    if (cDrive) document.getElementById("topDisk").textContent = `${cDrive.usage_percent.toFixed(0)}%`;

    document.getElementById("sysHostname").textContent = info.hostname;
    document.getElementById("stRam").textContent = `${fmtBytes(info.used_memory_bytes)} / ${fmtBytes(info.total_memory_bytes)}`;
    document.getElementById("stCpu").textContent = `${info.cpu_usage_percent.toFixed(0)}% (${info.cpu_cores} hilos)`;
    document.getElementById("stCpuBrand").textContent = info.cpu_brand;
    document.getElementById("stUptime").textContent = fmtUptime(info.uptime_seconds);
    document.getElementById("stOs").textContent = info.os_name;

    const badge = document.getElementById("adminBadge");
    const badgeText = document.getElementById("adminBadgeText");
    const btnEl = document.getElementById("btnElevate");
    if (info.is_admin) {
      badge.className = "admin-badge elevated";
      badgeText.textContent = "Administrador";
      btnEl.classList.add("hidden");
    } else {
      badge.className = "admin-badge standard";
      badgeText.textContent = "Estándar";
      btnEl.classList.remove("hidden");
    }
    syncAdminIndicators(info.is_admin);

    document.getElementById("dashboardDrives").innerHTML = info.drives.map(d => `
      <div class="drive-row">
        <div class="drive-head">
          <strong>${esc(d.mount_point)} ${esc(d.name)} <span class="tag cyan">${esc(d.file_system)}</span></strong>
          <span>${fmtBytes(d.available_bytes)} libres de ${fmtBytes(d.total_bytes)} (${d.usage_percent.toFixed(0)}%)</span>
        </div>
        <div class="progress-track">
          <div class="progress-fill" style="width:${Math.min(100, d.usage_percent)}%; ${d.usage_percent > 85 ? 'background:linear-gradient(90deg,#f59e0b,#f43f5e)' : ''}"></div>
        </div>
      </div>
    `).join("") || "<p class='muted'>Sin unidades.</p>";
  } catch (e) {
    toast(e.message, "err");
  }
}

async function elevateAdmin() {
  try { await invoke("RelaunchAsAdmin"); } catch (e) { toast(e.message, "err"); }
}

// ==================== EASY MODE: CHECKS, ANIMATIONS & PREVIEW ====================
let animTimer = null;
let sparkleTimer = null;

function getEasyOptions() {
  return {
    windows_junk: document.getElementById("opt_windows_junk").checked,
    win_updates: document.getElementById("opt_win_updates").checked,
    recycle_bin: document.getElementById("opt_recycle_bin").checked,
    browser_cache: document.getElementById("opt_browser_cache").checked,
    browser_privacy: document.getElementById("opt_browser_privacy").checked,
    apps_gaming: document.getElementById("opt_apps_gaming").checked,
    work_apps: document.getElementById("opt_work_apps").checked,
    registry: document.getElementById("opt_registry").checked,
    ram_optimize: document.getElementById("opt_ram_optimize").checked,
  };
}

function syncEasyCard(checkbox) {
  const card = checkbox.closest(".easy-card");
  if (card) card.classList.toggle("checked", checkbox.checked);
  invalidateEasyScan();
}

// Último análisis del Modo Fácil. Limpiar exige siempre un análisis de las mismas opciones
// y pasar por el resumen de confirmación.
let easyScan = null;
const EASY_INFO = {
  windows_junk:    { icon: "🗑️", title: "Basura de Windows", plain: "Archivos temporales y registros que Windows ya no necesita." },
  win_updates:     { icon: "🔄", title: "Restos de actualizaciones", plain: "Copias viejas que quedan después de instalar updates." },
  recycle_bin:     { icon: "♻️", title: "Papelera", plain: "Se vacía la papelera: lo que ya habías borrado." },
  browser_cache:   { icon: "🌐", title: "Caché de navegadores", plain: "Imágenes y archivos temporales de páginas. Las contraseñas y sesiones quedan." },
  browser_privacy: { icon: "🍪", title: "Cookies e historial", plain: "Borra cookies e historial: vas a tener que volver a iniciar sesión en las páginas." },
  apps_gaming:     { icon: "🎮", title: "Apps y juegos", plain: "Caché de Discord, Steam y de la placa de video. Se regenera sola." },
  work_apps:       { icon: "💼", title: "Trabajo y oficina", plain: "Caché de Office, Teams y WhatsApp. Tus archivos y chats no se tocan." },
  registry:        { icon: "🧩", title: "Registro", plain: "Entradas que apuntan a programas que ya no existen. Antes se guarda una copia." },
};

function setEasyStep(n) {
  document.querySelectorAll("#easySteps .easy-step").forEach(el => {
    const k = Number(el.dataset.step);
    el.classList.toggle("active", k === n);
    el.classList.toggle("done", k < n);
  });
}

function invalidateEasyScan() {
  if (!easyScan) return;
  easyScan = null;
  setEasyStep(1);
  document.getElementById("btnEasyClean").classList.add("hidden");
  document.getElementById("btnEasyScan").textContent = "🔍 Revisar qué se puede borrar";
  document.getElementById("easyHeadline").textContent = "Cambiaste la selección";
  document.getElementById("easySubstat").textContent = "Tocá Revisar de nuevo para ver qué se va a borrar con lo que marcaste.";
}

function easyPreset(mode) {
  const defaults = {
    windows_junk: true, win_updates: true, recycle_bin: true, browser_cache: true,
    apps_gaming: true, work_apps: true, browser_privacy: false, registry: true, ram_optimize: true,
  };
  Object.keys(defaults).forEach(k => {
    const el = document.getElementById("opt_" + k);
    el.checked = mode === "all" ? true : mode === "none" ? false : defaults[k];
    syncEasyCard(el);
  });
}

function setHealthRing(score, label) {
  const circ = 389.5;
  const offset = circ - (circ * Math.max(0, Math.min(100, score))) / 100;
  document.getElementById("healthRingCircle").style.strokeDashoffset = offset;
  document.getElementById("healthScoreValue").textContent = score;
  if (label) document.getElementById("healthScoreLabel").textContent = label;
}

function spawnSparkles() {
  const layer = document.getElementById("sparkleLayer");
  if (!layer) return;
  const colors = ["#00e5ff", "#fde047", "#ec4899", "#10b981", "#c084fc", "#ffffff"];
  for (let i = 0; i < 4; i++) {
    const s = document.createElement("div");
    s.className = "px-sparkle";
    s.style.left = `${10 + Math.random() * 80}%`;
    s.style.top = `${10 + Math.random() * 65}%`;
    s.style.background = colors[Math.floor(Math.random() * colors.length)];
    s.style.setProperty("--dx", `${(Math.random() - 0.5) * 60}px`);
    s.style.setProperty("--dy", `${-15 - Math.random() * 30}px`);
    layer.appendChild(s);
    setTimeout(() => s.remove(), 900);
  }
}

function startAnim(mode) {
  const orb = document.getElementById("easyOrbWrap");
  const stage = document.getElementById("animStage");
  const fill = document.getElementById("animBarFill");
  const status = document.getElementById("animStatusText");

  orb.classList.remove("scanning", "cleaning");
  orb.classList.add(mode === "scan" ? "scanning" : "cleaning");
  stage.classList.remove("hidden");

  const steps = mode === "scan"
    ? ["Escaneando temporales de Windows...", "Revisando cachés de navegadores...", "Inspeccionando apps, juegos y registro..."]
    : ["Barriendo archivos temporales...", "Limpiando cachés y compactando bases...", "Optimizando memoria RAM..."];

  let pct = 15, stepIdx = 0;
  fill.style.width = "15%";
  status.textContent = steps[0];

  clearInterval(animTimer);
  clearInterval(sparkleTimer);
  if (mode === "scan") {
    animTimer = setInterval(() => {
      pct = Math.min(90, pct + 12);
      fill.style.width = `${pct}%`;
      stepIdx = Math.min(steps.length - 1, Math.floor(pct / 33));
      status.textContent = steps[stepIdx];
    }, 420);
  }
  sparkleTimer = setInterval(spawnSparkles, 200);
}

function stopAnim(doneText) {
  clearInterval(animTimer);
  clearInterval(sparkleTimer);
  const orb = document.getElementById("easyOrbWrap");
  orb.classList.remove("scanning", "cleaning");
  document.getElementById("animBarFill").style.width = "100%";
  document.getElementById("animStatusText").textContent = doneText;
  for (let i = 0; i < 3; i++) setTimeout(spawnSparkles, i * 120);
  setTimeout(() => document.getElementById("animStage").classList.add("hidden"), 900);
}

async function runEasyScan() {
  const options = getEasyOptions();
  const anyChecked = Object.values(options).some(Boolean);
  if (!anyChecked) return toast("Marcá al menos una opción para analizar.", "err");

  const btn = document.getElementById("btnEasyScan");
  btn.disabled = true;
  document.getElementById("btnEasyClean").disabled = true;
  document.getElementById("easyDoneCard").classList.add("hidden");
  startAnim("scan");

  try {
    const r = await invoke("EasyScan", { options });
    easyScan = { key: JSON.stringify(options), options, r };
    stopAnim("Análisis completado");
    setEasyStep(2);
    setHealthRing(r.score, "SALUD PC");

    document.getElementById("easyHeadline").textContent =
      r.total_bytes > 0 || r.registry_issues > 0
        ? `Podés liberar ${fmtBytes(r.total_bytes)}`
        : "¡Tu PC ya está súper limpia!";
    document.getElementById("easySubstat").textContent =
      r.total_bytes > 0 || r.registry_issues > 0
        ? `Encontramos ${r.total_files.toLocaleString()} elementos. Abajo tenés el detalle; al tocar Limpiar te mostramos el resumen para confirmar.`
        : "No hay nada importante para borrar con lo que marcaste.";

    const cleanBtn = document.getElementById("btnEasyClean");
    const hasWork = r.total_bytes > 0 || r.registry_issues > 0 || options.ram_optimize;
    cleanBtn.classList.toggle("hidden", !hasWork);
    cleanBtn.textContent = r.total_bytes > 0 ? `✨ Limpiar ${fmtBytes(r.total_bytes)}` : "✨ Ver resumen y limpiar";
    btn.textContent = "🔄 Revisar de nuevo";

    // Update each easy card badge
    ["windows_junk", "win_updates", "recycle_bin", "browser_cache", "browser_privacy", "apps_gaming", "work_apps", "registry"].forEach(k => {
      const el = document.getElementById("found_" + k);
      if (el) el.textContent = options[k] ? "0 B" : "Desmarcado";
    });
    r.groups.forEach(g => {
      const el = document.getElementById("found_" + g.key);
      if (el) {
        el.textContent = g.key === "registry"
          ? `${g.files} claves`
          : `${fmtBytes(g.bytes)} (${g.files})`;
      }
    });

    // Render transparent "Qué se va a borrar exactamente"
    const previewCard = document.getElementById("easyPreviewCard");
    const previewBox = document.getElementById("easyPreviewGroups");
    document.getElementById("easyPreviewTotal").textContent = `${fmtBytes(r.total_bytes)} • ${r.total_files.toLocaleString()} ítems`;

    const nonEmpty = r.groups.filter(g => g.files > 0 || g.bytes > 0);
    if (nonEmpty.length) {
      previewCard.classList.remove("hidden");
      previewBox.innerHTML = nonEmpty.map((g, idx) => `
        <div class="preview-group">
          <div class="pg-head" onclick="document.getElementById('pg_body_${idx}').classList.toggle('hidden')">
            <div>
              <strong>${esc(g.label)}</strong>
              ${g.admin_limited_items && g.admin_limited_items.length ? `<span class="tag amber" style="margin-left:8px">🔒 Requiere Admin (${g.admin_limited_items.length})</span>` : ""}
              ${g.running_warnings.length ? `<span class="tag amber" style="margin-left:8px">Abierto: ${esc(g.running_warnings.join(", "))}</span>` : ""}
            </div>
            <div style="display:flex;align-items:center;gap:10px">
              <span class="tag cyan">${g.key === "registry" ? g.files + " claves" : fmtBytes(g.bytes) + " • " + g.files + " archivos"}</span>
              <span class="muted">▾ Ver detalle</span>
            </div>
          </div>
          <div id="pg_body_${idx}" class="pg-files ${idx === 0 ? '' : 'hidden'}">
            ${g.admin_limited_items && g.admin_limited_items.length ? `
              <div class="pg-admin-note">
                <span>🔒 <strong>No se borrará completo sin Admin:</strong> ${esc(g.admin_limited_items.join(" • "))}</span>
                <button class="btn-sm" onclick="elevateAdmin()">🔑 Reiniciar como Admin</button>
              </div>
            ` : ""}
            ${g.samples.map(s => `
              <div class="pg-file-row">
                <span class="pg-file-path" title="${esc(s.path)}">${esc(s.path)}</span>
                <span class="pg-file-size">${s.bytes > 0 ? fmtBytes(s.bytes) : '—'}</span>
              </div>
            `).join("")}
            ${g.files > g.samples.length ? `<div class="muted" style="margin-top:4px">... y ${(g.files - g.samples.length).toLocaleString()} elementos más en las mismas carpetas.</div>` : ""}
          </div>
        </div>
      `).join("");
    } else {
      previewCard.classList.add("hidden");
    }

    toast(`Análisis listo: ${fmtBytes(r.total_bytes)} encontrados.`, "ok");
    return r;
  } catch (e) {
    stopAnim("Error");
    toast(e.message, "err");
    return null;
  } finally {
    btn.disabled = false;
    document.getElementById("btnEasyClean").disabled = false;
  }
}

// Paso 3: nunca se limpia sin mostrar antes el resumen de lo que se va a borrar.
async function runEasyClean() {
  const options = getEasyOptions();
  if (!Object.values(options).some(Boolean)) return toast("Marcá al menos una opción para limpiar.", "err");
  if (!easyScan || easyScan.key !== JSON.stringify(options)) {
    if (!(await runEasyScan())) return;
  }
  openEasyConfirm();
}

function openEasyConfirm() {
  const { options, r } = easyScan;
  const groups = r.groups.filter(g => options[g.key] && (g.files > 0 || g.bytes > 0));
  document.getElementById("easyConfirmTotal").textContent = fmtBytes(r.total_bytes);
  document.getElementById("easyConfirmCount").textContent =
    `${r.total_files.toLocaleString()} elementos en ${groups.length} ${groups.length === 1 ? "categoría" : "categorías"}`;
  let html = groups.map(g => {
    const info = EASY_INFO[g.key] || { icon: "🧹", title: g.label, plain: "" };
    const warns = [];
    if (g.running_warnings && g.running_warnings.length)
      warns.push(`Está abierto: ${g.running_warnings.join(", ")}. Lo que esté en uso se saltea; conviene cerrarlo antes.`);
    if (g.admin_limited_items && g.admin_limited_items.length)
      warns.push(`Sin permisos de administrador se omite: ${g.admin_limited_items.join(", ")}.`);
    const size = g.key === "registry"
      ? `${g.files} entradas`
      : `${fmtBytes(g.bytes)}<small>${g.files.toLocaleString()} archivos</small>`;
    const samples = (g.samples || []).slice(0, 8).map(sm =>
      `<div><span title="${esc(sm.path)}">${esc(sm.path)}</span><span>${sm.bytes > 0 ? fmtBytes(sm.bytes) : ""}</span></div>`).join("");
    const more = g.files > (g.samples || []).length
      ? `<div><span>… y ${(g.files - g.samples.length).toLocaleString()} más en las mismas carpetas</span></div>` : "";
    return `
      <details class="confirm-item">
        <summary>
          <span class="ci-icon">${info.icon}</span>
          <span><div class="ci-title">${esc(info.title)}</div><div class="ci-plain">${esc(info.plain)}</div></span>
          <span class="ci-size">${size}</span>
        </summary>
        ${warns.map(w => `<div class="ci-warn">⚠️ ${esc(w)}</div>`).join("")}
        <div class="ci-files">${samples}${more}</div>
      </details>`;
  }).join("");
  if (options.ram_optimize) {
    html += `
      <details class="confirm-item">
        <summary>
          <span class="ci-icon">⚡</span>
          <span><div class="ci-title">Liberar memoria</div><div class="ci-plain">Vacía la memoria que los programas no están usando. No borra archivos.</div></span>
          <span class="ci-size">RAM</span>
        </summary>
      </details>`;
  }
  document.getElementById("easyConfirmList").innerHTML =
    html || `<p class="muted">No hay nada para borrar con lo que marcaste.</p>`;
  const go = document.getElementById("btnEasyConfirm");
  go.textContent = r.total_bytes > 0 ? `✨ Sí, limpiar ${fmtBytes(r.total_bytes)}` : "✨ Sí, limpiar";
  go.disabled = !html;
  setEasyStep(3);
  document.getElementById("easyConfirmModal").classList.remove("hidden");
}

function closeEasyConfirm() {
  document.getElementById("easyConfirmModal").classList.add("hidden");
  if (easyScan) setEasyStep(2);
}

async function confirmEasyClean() {
  const options = easyScan ? easyScan.options : getEasyOptions();
  document.getElementById("easyConfirmModal").classList.add("hidden");

  const btn = document.getElementById("btnEasyClean");
  btn.disabled = true;
  document.getElementById("easyPreviewCard").classList.add("hidden");
  startAnim("clean");

  try {
    const r = await invoke("EasyClean", { options });
    stopAnim("¡Limpieza terminada!");
    setHealthRing(r.new_score, "IMPECABLE");

    document.getElementById("easyHeadline").textContent = `¡Liberaste ${fmtBytes(r.freed_bytes)}!`;
    document.getElementById("easySubstat").textContent =
      `${r.deleted_files.toLocaleString()} elementos borrados${r.ram_freed_mb > 0 ? ` • ${r.ram_freed_mb.toFixed(0)} MB de RAM liberados` : ""}`;
    easyScan = null;
    btn.classList.add("hidden");
    document.getElementById("btnEasyScan").textContent = "🔍 Revisar qué se puede borrar";
    setEasyStep(1);

    const doneCard = document.getElementById("easyDoneCard");
    doneCard.classList.remove("hidden");
    document.getElementById("easyDoneTotal").textContent = `+${fmtBytes(r.freed_bytes)} libres`;
    let chipsHtml = (r.summary_lines.length ? r.summary_lines : ["Limpieza aplicada."])
      .map(l => `<div class="done-chip">✅ ${esc(l)}</div>`).join("");
    if (!r.is_admin && (r.skipped_locked > 0 || r.registry_failed > 0)) {
      chipsHtml += `
        <div class="done-chip warn">
          🔒 Se omitieron ${r.skipped_locked + r.registry_failed} elementos por falta de permisos de Administrador o por estar en uso.
          <button class="btn-sm" style="margin-left:8px" onclick="elevateAdmin()">🔑 Reiniciar como Admin</button>
        </div>`;
    } else if (r.skipped_locked > 0) {
      chipsHtml += `<div class="done-chip warn">ℹ️ ${r.skipped_locked} archivo(s) omitidos porque estaban abiertos por Windows o alguna app.</div>`;
    }
    document.getElementById("easyDoneLines").innerHTML = chipsHtml;

    toast(`¡Limpieza completa! ${fmtBytes(r.freed_bytes)} liberados.`, "ok");
    refreshOverview();
  } catch (e) {
    stopAnim("Error");
    toast(e.message, "err");
  } finally {
    btn.disabled = false;
  }
}

// ==================== PRO DEEP CLEANER ====================
const CAT_COLORS = { windows: "#00e5ff", updates: "#2dd4bf", browsers: "#38bdf8", work: "#60a5fa", apps: "#a855f7", dev: "#f59e0b" };
let allCleanerRules = [];
let selectedCleanerIds = new Set();
let cleanerScanMap = new Map();
let activeCleanerCat = "all";

async function loadCleanerRules() {
  allCleanerRules = await invoke("GetCleanerRules");
  selectedCleanerIds = new Set(allCleanerRules.filter(r => r.default_enabled).map(r => r.id));
  renderCleanerRules();
}

document.querySelectorAll("#cleanerCatTabs .pill-tab").forEach(btn => {
  btn.addEventListener("click", () => {
    document.querySelectorAll("#cleanerCatTabs .pill-tab").forEach(b => b.classList.remove("active"));
    btn.classList.add("active");
    activeCleanerCat = btn.dataset.cat;
    renderCleanerRules();
  });
});

function selectCleanerPreset(mode) {
  if (mode === "none") selectedCleanerIds.clear();
  else selectedCleanerIds = new Set(allCleanerRules.filter(r => mode === "safe" ? r.default_enabled : true).map(r => r.id));
  renderCleanerRules();
}

function toggleRule(id) {
  if (selectedCleanerIds.has(id)) selectedCleanerIds.delete(id);
  else selectedCleanerIds.add(id);
  renderCleanerRules();
}

function openRuleDetail(id) {
  const stat = cleanerScanMap.get(id);
  if (!stat) return;
  document.getElementById("detailModalTitle").textContent = stat.name;
  document.getElementById("detailModalSub").textContent =
    `${stat.files_found.toLocaleString()} elementos (${fmtBytes(stat.bytes_found)})` +
    (stat.target_locations.length ? ` • Ubicaciones: ${stat.target_locations.join(", ")}` : "");
  document.getElementById("detailModalList").innerHTML = stat.sample_items.length
    ? stat.sample_items.map(s => `
        <div class="pg-file-row">
          <span class="pg-file-path" title="${esc(s.path)}">${esc(s.path)}</span>
          <span class="pg-file-size">${s.bytes > 0 ? fmtBytes(s.bytes) : "—"}</span>
        </div>
      `).join("")
    : "<p class='muted'>Sin archivos pendientes.</p>";
  document.getElementById("detailModal").classList.remove("hidden");
}

function closeDetailModal() {
  document.getElementById("detailModal").classList.add("hidden");
}

function renderCleanerRules() {
  const list = allCleanerRules.filter(r => activeCleanerCat === "all" || r.category === activeCleanerCat);
  document.getElementById("cleanerRulesGrid").innerHTML = list.map(r => {
    const checked = selectedCleanerIds.has(r.id);
    const stat = cleanerScanMap.get(r.id);
    const color = CAT_COLORS[r.category] || "#00e5ff";
    return `
      <div class="rule-card ${checked ? 'selected' : ''}" style="--rc:${color}">
        <input type="checkbox" ${checked ? 'checked' : ''} onchange="toggleRule('${esc(r.id)}')"/>
        <div class="rule-body">
          <div class="rule-top">
            <span class="rule-title">${esc(r.name)}</span>
            ${r.requires_admin && !appIsAdmin ? `<span class="tag amber" title="Sin permisos de Administrador esta regla se omite o limpia solo parcialmente">🔒 Sin Admin</span>` : ""}
          </div>
          <div class="rule-desc">${esc(r.description)}</div>
          ${r.requires_admin && !appIsAdmin ? `<div class="rule-warn">🔒 No se borrará completo sin ejecutar como Administrador.</div>` : ""}
          ${r.warning ? `<div class="rule-warn">⚠️ ${esc(r.warning)}</div>` : ""}
          ${stat && stat.running_processes.length ? `<div class="rule-warn">⚠️ Abierto: ${esc(stat.running_processes.join(", "))}</div>` : ""}
          ${stat ? `
            <div class="rule-footer">
              <span class="rule-stat">${stat.files_found} • ${fmtBytes(stat.bytes_found)}</span>
              ${stat.sample_items.length ? `<button class="btn-sm" onclick="openRuleDetail('${esc(r.id)}')">🔎 Ver qué borra</button>` : ""}
            </div>
          ` : ""}
        </div>
      </div>
    `;
  }).join("");
}

async function runCleanerScan() {
  const ids = Array.from(selectedCleanerIds);
  if (!ids.length) return toast("Marcá al menos una regla.", "err");
  const btn = document.getElementById("btnCleanerScan");
  btn.disabled = true; btn.textContent = "⏳ Analizando...";
  try {
    const res = await invoke("CleanerScan", { rule_ids: ids });
    cleanerScanMap.clear();
    res.results.forEach(r => cleanerScanMap.set(r.id, r));
    renderCleanerRules();
    const bar = document.getElementById("cleanerSummaryBar");
    bar.classList.remove("hidden");
    document.getElementById("cleanerSummaryTitle").textContent = `${res.total_files.toLocaleString()} elementos detectados`;
    document.getElementById("cleanerSummarySub").textContent = ` (${res.duration_ms} ms) — Tocá "Ver qué borra" en cada tarjeta.`;
    document.getElementById("cleanerSummarySize").textContent = fmtBytes(res.total_bytes);
    document.getElementById("btnCleanerClean").textContent = `🧹 Limpiar ${fmtBytes(res.total_bytes)}`;
    toast(`Detectados ${fmtBytes(res.total_bytes)}.`, "ok");
  } catch (e) { toast(e.message, "err"); }
  finally { btn.disabled = false; btn.textContent = "🔍 Analizar"; }
}

async function runCleanerClean() {
  const ids = Array.from(selectedCleanerIds);
  if (!ids.length) return toast("Marcá al menos una regla.", "err");
  const btn = document.getElementById("btnCleanerClean");
  btn.disabled = true; btn.textContent = "⏳ Limpiando...";
  try {
    const res = await invoke("CleanerClean", { rule_ids: ids });
    const bar = document.getElementById("cleanerSummaryBar");
    bar.classList.remove("hidden");
    document.getElementById("cleanerSummaryTitle").textContent = `Limpieza lista (${res.duration_ms} ms)`;
    document.getElementById("cleanerSummarySub").textContent = ` — ${res.total_deleted_files} borrados (${res.skipped_locked} en uso).`;
    document.getElementById("cleanerSummarySize").textContent = fmtBytes(res.total_freed_bytes);
    cleanerScanMap.clear();
    renderCleanerRules();
    toast(`¡Liberados ${fmtBytes(res.total_freed_bytes)}!`, "ok");
    refreshOverview();
  } catch (e) { toast(e.message, "err"); }
  finally { btn.disabled = false; btn.textContent = "🧹 Limpiar Marcados"; }
}

// ==================== REGISTRY ====================
let regIssues = [];
async function runRegistryScan() {
  const cats = Array.from(document.querySelectorAll("#regCatChips input:checked")).map(i => i.value);
  const btn = document.getElementById("btnRegScan");
  btn.disabled = true; btn.textContent = "⏳...";
  try {
    regIssues = await invoke("RegistryScan", { categories: cats });
    document.getElementById("regCount").textContent = regIssues.length;
    const tbody = document.getElementById("regTableBody");
    tbody.innerHTML = !regIssues.length
      ? `<tr><td colspan="4" class="empty-cell">🎉 Sin problemas en el registro.</td></tr>`
      : regIssues.map(i => `
          <tr>
            <td><input type="checkbox" class="reg-chk" value="${esc(i.id)}" checked/></td>
            <td><span class="tag violet">${esc(i.category)}</span></td>
            <td class="mono">${esc(i.hive)}\\${esc(i.key_path)}${i.value_name ? ' → ' + esc(i.value_name) : ''}<div class="muted">${esc(i.data_preview)}</div></td>
            <td>${esc(i.reason)}</td>
          </tr>
        `).join("");
    toast(`${regIssues.length} claves detectadas.`, "ok");
  } catch (e) { toast(e.message, "err"); }
  finally { btn.disabled = false; btn.textContent = "🔍 Buscar"; }
}

function toggleAllReg(state) { document.querySelectorAll(".reg-chk").forEach(c => c.checked = state); }

async function runRegistryFix() {
  const ids = Array.from(document.querySelectorAll(".reg-chk:checked")).map(c => c.value);
  if (!ids.length) return toast("Seleccioná al menos una clave.", "err");
  const btn = document.getElementById("btnRegFix");
  btn.disabled = true; btn.textContent = "⏳...";
  try {
    const res = await invoke("RegistryFix", { issue_ids: ids });
    toast(`Reparadas: ${res.fixed_count} | Fallidas: ${res.failed_count}`, res.failed_count ? "err" : "ok");
    loadRegistryBackups(); runRegistryScan();
  } catch (e) { toast(e.message, "err"); }
  finally { btn.disabled = false; btn.textContent = "🛡️ Reparar (+ Backup)"; }
}

async function loadRegistryBackups() {
  try {
    const list = await invoke("RegistryListBackups");
    const box = document.getElementById("regBackupsList");
    box.innerHTML = !list.length
      ? `<p class="muted">Sin backups .reg todavía.</p>`
      : list.map(b => `
          <div class="simple-row">
            <div><strong class="mono">${esc(b.filename)}</strong><div class="muted">${esc(b.modified)} • ${fmtBytes(b.size_bytes)}</div></div>
            <div class="action-btns">
              <button class="btn-sm" onclick="openPath('${esc(b.path.replace(/\\/g, '\\\\'))}')">📁</button>
              <button class="btn-sm ok" onclick="restoreRegBackup('${esc(b.path.replace(/\\/g, '\\\\'))}')">↩️ Restaurar</button>
            </div>
          </div>
        `).join("");
  } catch {}
}

async function restoreRegBackup(path) {
  try { const r = await invoke("RegistryRestoreBackup", { path }); toast(r.message, "ok"); }
  catch (e) { toast(e.message, "err"); }
}

// ==================== OPTIMIZER, RAM, PROCESSES, POWER ====================
async function quickOptimizeRam() {
  try {
    const r = await invoke("OptimizeRam");
    const el = document.getElementById("ramOptResult");
    if (el) el.textContent = `-${r.freed_mb.toFixed(0)} MB`;
    toast(`RAM liberada: ${r.freed_mb.toFixed(1)} MB (${r.processes_trimmed} procesos).`, "ok");
    refreshOverview();
  } catch (e) { toast(e.message, "err"); }
}

async function loadPowerPlans() {
  try {
    const plans = await invoke("PowerPlansList");
    document.getElementById("powerPlansList").innerHTML = plans.map(p => `
      <button class="power-btn ${p.active ? 'active' : ''}" onclick="setPowerPlan('${esc(p.guid)}')">
        <span>${esc(p.name)}</span><span>${p.active ? '✓' : 'Activar'}</span>
      </button>
    `).join("") || "<p class='muted'>Sin planes.</p>";
  } catch {}
}

async function setPowerPlan(guid) {
  try { const r = await invoke("PowerPlanSet", { guid }); toast(r.message, "ok"); loadPowerPlans(); }
  catch (e) { toast(e.message, "err"); }
}

async function loadProcesses() {
  try {
    const list = await invoke("ProcessList");
    document.getElementById("procTableBody").innerHTML = list.map(p => `
      <tr>
        <td><strong>${esc(p.name)}</strong> ${p.is_protected ? '<span class="tag cyan">Sistema</span>' : ''}</td>
        <td class="mono">${p.pid}</td>
        <td class="mono">${p.memory_mb.toFixed(1)} MB</td>
        <td class="mono">${p.cpu_percent.toFixed(1)}%</td>
        <td style="text-align:right">${p.is_protected ? '<span class="muted">Protegido</span>' : `<button class="btn-sm danger" onclick="killProc(${p.pid})">Cerrar</button>`}</td>
      </tr>
    `).join("");
  } catch (e) { toast(e.message, "err"); }
}

async function killProc(pid) {
  try { const r = await invoke("ProcessKill", { pid }); toast(r.message, "ok"); loadProcesses(); }
  catch (e) { toast(e.message, "err"); }
}

async function runSysUtil(action) {
  const card = document.getElementById("sysUtilConsoleCard");
  const pre = document.getElementById("sysUtilConsole");
  card.classList.remove("hidden"); pre.textContent = "Ejecutando...";
  try { const r = await invoke("RunSystemUtility", { action }); pre.textContent = r.output; toast("Listo.", "ok"); }
  catch (e) { pre.textContent = e.message; toast("Error (verificá Admin).", "err"); }
}

// ==================== PAGING & HIBERNATION ====================
let lastPagingStatus = null;
async function loadPagingStatus() {
  try {
    const s = await invoke("PagingGetStatus");
    lastPagingStatus = s;
    document.getElementById("pgRam").textContent = `${(s.physical_ram_mb / 1024).toFixed(1)} GB`;
    document.getElementById("pgRec").textContent = `Óptimo: ${s.recommended_min_mb} – ${s.recommended_max_mb} MB`;
    const alloc = s.active_pagefiles.reduce((a, p) => a + p.allocated_mb, 0);
    const used = s.active_pagefiles.reduce((a, p) => a + p.current_usage_mb, 0);
    const peak = s.active_pagefiles.reduce((a, p) => a + p.peak_usage_mb, 0);
    document.getElementById("pgAllocated").textContent = alloc ? `${alloc} MB` : "Inactivo";
    document.getElementById("pgUsage").textContent = `Uso: ${used} MB | Pico: ${peak} MB`;
    document.getElementById("pgHiberSize").textContent = s.hibernation_enabled ? `${(s.hiberfil_size_mb / 1024).toFixed(1)} GB` : "Apagada";
    document.getElementById("pgSwapSize").textContent = `swapfile.sys: ${s.swapfile_size_mb} MB`;
    document.getElementById("pgModeBadge").textContent = s.auto_managed ? "Automático" : "Manual";
    document.getElementById("pgAutoCheck").checked = s.auto_managed;
    document.getElementById("pgHiberToggle").checked = s.hibernation_enabled;
    document.getElementById("pgClearToggle").checked = s.clear_pagefile_at_shutdown;
    if (s.memory_compression_enabled !== null) document.getElementById("pgMemCompToggle").checked = s.memory_compression_enabled;
    togglePagingInputs();
  } catch (e) { toast(e.message, "err"); }
}

function togglePagingInputs() {
  const auto = document.getElementById("pgAutoCheck").checked;
  document.getElementById("pgManualFields").style.opacity = auto ? "0.4" : "1";
  document.querySelectorAll("#pgManualFields input").forEach(i => i.disabled = auto);
}

function applyRecommendedPaging() {
  if (!lastPagingStatus) return;
  document.getElementById("pgAutoCheck").checked = false; togglePagingInputs();
  document.getElementById("pgInitMb").value = lastPagingStatus.recommended_min_mb;
  document.getElementById("pgMaxMb").value = lastPagingStatus.recommended_max_mb;
  toast("Valores óptimos cargados.", "ok");
}

async function savePagingConfig() {
  try {
    const r = await invoke("PagingSetConfig", {
      auto_managed: document.getElementById("pgAutoCheck").checked,
      drive: document.getElementById("pgDrive").value || "C",
      initial_mb: parseInt(document.getElementById("pgInitMb").value, 10) || 4096,
      max_mb: parseInt(document.getElementById("pgMaxMb").value, 10) || 16384,
    });
    toast(r.message, "ok"); loadPagingStatus();
  } catch (e) { toast(e.message, "err"); }
}

async function toggleHibernation(enable) {
  try { const r = await invoke("HibernationSet", { enable }); toast(r.message, "ok"); loadPagingStatus(); refreshOverview(); }
  catch (e) { toast(e.message, "err"); loadPagingStatus(); }
}

async function toggleMemCompression(enable) {
  try { const r = await invoke("MemoryCompressionSet", { enable }); toast(r.message, "ok"); }
  catch (e) { toast(e.message, "err"); loadPagingStatus(); }
}

async function toggleClearPagefile(enable) {
  try { const r = await invoke("PagingSetClearOnShutdown", { enable }); toast(r.message, "ok"); }
  catch (e) { toast(e.message, "err"); loadPagingStatus(); }
}

// ==================== DEFRAG & TRIM ====================
async function loadDefragDrives() {
  try {
    const drives = await invoke("DefragListDrives");
    document.getElementById("defragDrivesGrid").innerHTML = drives.map(d => {
      const isSsd = d.media_type.includes("SSD");
      const usedPct = d.total_gb > 0 ? ((d.total_gb - d.free_gb) / d.total_gb * 100) : 0;
      return `
        <div class="defrag-card">
          <div class="card-header" style="margin-bottom:2px">
            <h3>${esc(d.letter)}:\\ ${esc(d.label)}</h3>
            <span class="tag ${isSsd ? 'cyan' : 'amber'}">${esc(d.media_type)}</span>
          </div>
          <div class="muted">${esc(d.file_system)} • ${d.free_gb} GB libres de ${d.total_gb} GB</div>
          <div class="progress-track"><div class="progress-fill" style="width:${usedPct.toFixed(0)}%"></div></div>
          <div class="action-btns" style="margin-top:4px">
            <button class="btn-sm" onclick="runDefrag('${esc(d.letter)}','analyze')">🔍 Analizar</button>
            <button class="btn-sm ok" onclick="runDefrag('${esc(d.letter)}','optimize')">⚡ Optimizar</button>
            ${isSsd
              ? `<button class="btn-sm" onclick="runDefrag('${esc(d.letter)}','trim')">✨ Re-TRIM</button>`
              : `<button class="btn-sm" onclick="runDefrag('${esc(d.letter)}','defrag')">🧩 Desfrag</button>`}
          </div>
        </div>
      `;
    }).join("") || "<p class='muted'>Sin unidades.</p>";
  } catch (e) { toast(e.message, "err"); }
}

async function runDefrag(drive, mode) {
  const pre = document.getElementById("defragConsole");
  pre.textContent = `Ejecutando ${mode.toUpperCase()} en ${drive}:\\...`;
  try {
    const r = await invoke("DefragRun", { drive, mode });
    pre.textContent = r.output;
    toast(r.success ? `${r.drive} optimizado.` : `Error en ${r.drive} (¿Admin?).`, r.success ? "ok" : "err");
  } catch (e) { pre.textContent = e.message; toast(e.message, "err"); }
}

// ==================== STARTUP & SERVICES ====================
let startupItems = [], servicesItems = [], activeStartupSub = "startup";

function switchStartupSub(sub) {
  activeStartupSub = sub;
  document.getElementById("tabBtnStartup").classList.toggle("active", sub === "startup");
  document.getElementById("tabBtnServices").classList.toggle("active", sub === "services");
  document.getElementById("subStartup").classList.toggle("hidden", sub !== "startup");
  document.getElementById("subServices").classList.toggle("hidden", sub !== "services");
  if (sub === "services" && !servicesItems.length) loadServicesList();
}

async function loadStartupItems() { startupItems = await invoke("StartupList"); renderStartupTable(); }

function renderStartupTable() {
  const q = (document.getElementById("startupSearch").value || "").toLowerCase();
  const list = startupItems.filter(i => i.name.toLowerCase().includes(q) || i.command.toLowerCase().includes(q));
  document.getElementById("startupTableBody").innerHTML = list.map(i => `
    <tr>
      <td><strong>${esc(i.name)}</strong><div class="muted mono" style="max-width:360px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${esc(i.command)}</div></td>
      <td><span class="tag">${esc(i.source)}</span></td>
      <td><span class="tag ${i.impact === 'Alto' ? 'rose' : i.impact === 'Medio' ? 'amber' : 'green'}">${esc(i.impact)}</span></td>
      <td><span class="tag ${i.enabled ? 'green' : 'rose'}">${i.enabled ? 'Activo' : 'Off'}</span></td>
      <td style="text-align:right">
        <button class="btn-sm" onclick="toggleStartup('${esc(i.id.replace(/\\/g,'\\\\').replace(/'/g,"\\'"))}', ${!i.enabled})">${i.enabled ? 'Desactivar' : 'Activar'}</button>
        <button class="btn-sm danger" onclick="deleteStartup('${esc(i.id.replace(/\\/g,'\\\\').replace(/'/g,"\\'"))}')">✕</button>
      </td>
    </tr>
  `).join("") || `<tr><td colspan="5" class="empty-cell">Sin elementos.</td></tr>`;
}

async function toggleStartup(id, enable) {
  try { const r = await invoke("StartupToggle", { id, enable }); toast(r.message, "ok"); loadStartupItems(); }
  catch (e) { toast(e.message, "err"); }
}
async function deleteStartup(id) {
  try { const r = await invoke("StartupDelete", { id }); toast(r.message, "ok"); loadStartupItems(); }
  catch (e) { toast(e.message, "err"); }
}

async function loadServicesList() {
  document.getElementById("servicesTableBody").innerHTML = `<tr><td colspan="4" class="empty-cell">Cargando...</td></tr>`;
  servicesItems = await invoke("ServicesList"); renderServicesTable();
}

function renderServicesTable() {
  const q = (document.getElementById("startupSearch").value || "").toLowerCase();
  const list = servicesItems.filter(s => s.name.toLowerCase().includes(q) || s.display_name.toLowerCase().includes(q)).slice(0, 150);
  document.getElementById("servicesTableBody").innerHTML = list.map(s => `
    <tr>
      <td><strong>${esc(s.display_name)}</strong><div class="muted mono">${esc(s.name)} ${s.is_protected ? '• 🔒' : ''}</div></td>
      <td><span class="tag ${s.status === 'Running' ? 'green' : ''}">${esc(s.status)}</span></td>
      <td><span class="tag">${esc(s.start_type)}</span></td>
      <td style="text-align:right">
        ${s.status === 'Running'
          ? (s.is_protected ? '<span class="muted">Protegido</span>' : `<button class="btn-sm danger" onclick="ctrlService('${esc(s.name)}','stop')">Detener</button>`)
          : `<button class="btn-sm ok" onclick="ctrlService('${esc(s.name)}','start')">Iniciar</button>`}
      </td>
    </tr>
  `).join("");
}

function filterStartupOrServices() { activeStartupSub === "startup" ? renderStartupTable() : renderServicesTable(); }
async function ctrlService(name, action) {
  try { const r = await invoke("ServiceControl", { name, action }); toast(r.message, "ok"); loadServicesList(); }
  catch (e) { toast(e.message, "err"); }
}

// ==================== DISK & DUPLICATES ====================
async function pickFolderFor(target) {
  try { const r = await invoke("PickFolder", { target }); if (r.path) document.getElementById("diskPathInput").value = r.path; }
  catch (e) { toast(e.message, "err"); }
}
async function openPath(path) {
  try { await invoke("OpenInExplorer", { path }); } catch (e) { toast(e.message, "err"); }
}

async function runDiskAnalyze() {
  const path = document.getElementById("diskPathInput").value.trim();
  const btn = document.getElementById("btnDiskAnalyze");
  btn.disabled = true; btn.textContent = "⏳...";
  try {
    const r = await invoke("DiskAnalyze", { path });
    document.getElementById("diskResultsArea").classList.remove("hidden");
    document.getElementById("diskTotalSummary").textContent = `${fmtBytes(r.total_bytes)} (${r.total_files.toLocaleString()} archivos)`;
    document.getElementById("diskStackedBar").innerHTML = r.categories
      .map(c => `<div style="width:${c.percent}%;background:${c.color}" title="${esc(c.name)}: ${fmtBytes(c.bytes)}"></div>`).join("");
    document.getElementById("diskCatLegend").innerHTML = r.categories
      .map(c => `<div class="cat-pill"><span class="cat-swatch" style="background:${c.color}"></span><b>${esc(c.name)}</b> ${fmtBytes(c.bytes)}</div>`).join("");

    const maxF = r.top_folders[0]?.bytes || 1;
    document.getElementById("diskTopFolders").innerHTML = r.top_folders.map(f => `
      <div class="bar-item">
        <div class="bar-item-top"><strong>📁 ${esc(f.name)}</strong><div><b>${fmtBytes(f.bytes)}</b> <button class="btn-sm" onclick="openPath('${esc(f.path.replace(/\\/g,'\\\\'))}')">Abrir</button></div></div>
        <div class="progress-track"><div class="progress-fill" style="width:${(f.bytes/maxF*100).toFixed(1)}%"></div></div>
      </div>
    `).join("") || "<p class='muted'>Sin carpetas.</p>";

    const maxFile = r.top_files[0]?.bytes || 1;
    document.getElementById("diskTopFiles").innerHTML = r.top_files.map(f => `
      <div class="bar-item">
        <div class="bar-item-top">
          <strong>${esc(f.name)}</strong>
          <div><b>${fmtBytes(f.bytes)}</b> <button class="btn-sm" onclick="openPath('${esc(f.path.replace(/\\/g,'\\\\'))}')">Ver</button> <button class="btn-sm danger" onclick="recycleSingle('${esc(f.path.replace(/\\/g,'\\\\'))}')">🗑️</button></div>
        </div>
        <div class="bar-item-path">${esc(f.path)}</div>
        <div class="progress-track"><div class="progress-fill" style="width:${(f.bytes/maxFile*100).toFixed(1)}%;background:linear-gradient(90deg,#f59e0b,#f43f5e)"></div></div>
      </div>
    `).join("");
    toast("Espacio analizado.", "ok");
  } catch (e) { toast(e.message, "err"); }
  finally { btn.disabled = false; btn.textContent = "📊 Analizar Espacio"; }
}

async function runDuplicateScan() {
  const path = document.getElementById("diskPathInput").value.trim();
  const btn = document.getElementById("btnDupScan");
  btn.disabled = true; btn.textContent = "⏳...";
  try {
    const r = await invoke("DuplicateScan", { path, min_size_kb: 100 });
    document.getElementById("dupResultsArea").classList.remove("hidden");
    document.getElementById("dupSummary").textContent = `${r.group_count} grupos • ${fmtBytes(r.total_wasted_bytes)}`;
    document.getElementById("dupGroupsList").innerHTML = r.groups.map(g => `
      <div class="dup-group">
        <div style="display:flex;justify-content:space-between;margin-bottom:6px">
          <span class="tag violet">${esc(g.hash)}</span>
          <strong>${fmtBytes(g.file_size)} c/u — Extra: <span style="color:#fb7185">${fmtBytes(g.wasted_bytes)}</span></strong>
        </div>
        ${g.paths.map((p, idx) => `
          <div class="dup-path-row">
            <span class="mono" style="word-break:break-all">${idx === 0 ? '⭐ ' : '📄 '}${esc(p)}</span>
            <div class="action-btns">
              <button class="btn-sm" onclick="openPath('${esc(p.replace(/\\/g,'\\\\'))}')">Ver</button>
              ${idx > 0 ? `<button class="btn-sm danger" onclick="recycleSingle('${esc(p.replace(/\\/g,'\\\\'))}')">Papelera</button>` : '<span class="tag green">Original</span>'}
            </div>
          </div>
        `).join("")}
      </div>
    `).join("") || "<p class='muted'>🎉 Sin duplicados mayores a 100 KB.</p>";
  } catch (e) { toast(e.message, "err"); }
  finally { btn.disabled = false; btn.textContent = "👯 Duplicados"; }
}

async function recycleSingle(path) {
  try {
    const r = await invoke("DeletePaths", { paths: [path], recycle: true });
    toast(r.deleted > 0 ? "Enviado a la Papelera." : (r.errors[0] || "Error"), r.deleted > 0 ? "ok" : "err");
  } catch (e) { toast(e.message, "err"); }
}

// ==================== SOFTWARE UNINSTALLER ====================
let allSoftware = [], softFilter = "all";
async function loadSoftwareList() {
  document.getElementById("softTableBody").innerHTML = `<tr><td colspan="5" class="empty-cell">Cargando...</td></tr>`;
  allSoftware = await invoke("SoftwareList"); renderSoftwareTable();
}
function setSoftFilter(f, btn) {
  softFilter = f;
  document.querySelectorAll("#softFilterTabs .pill-tab").forEach(b => b.classList.remove("active"));
  btn.classList.add("active"); renderSoftwareTable();
}
function renderSoftwareTable() {
  const q = (document.getElementById("softSearch").value || "").toLowerCase();
  const list = allSoftware.filter(s => {
    if (softFilter === "win32" && s.is_appx) return false;
    if (softFilter === "appx" && !s.is_appx) return false;
    return s.name.toLowerCase().includes(q) || s.publisher.toLowerCase().includes(q);
  });
  document.getElementById("softTableBody").innerHTML = list.map(s => `
    <tr>
      <td><strong>${esc(s.name)}</strong> ${s.is_appx ? '<span class="tag violet">AppX</span>' : ''}</td>
      <td class="muted">${esc(s.publisher)}</td>
      <td class="mono">${esc(s.version)}</td>
      <td class="mono">${s.size_mb > 0 ? s.size_mb.toFixed(1) + ' MB' : '—'}</td>
      <td style="text-align:right"><button class="btn-sm danger" onclick="uninstallItem(${allSoftware.indexOf(s)})">Desinstalar</button></td>
    </tr>
  `).join("") || `<tr><td colspan="5" class="empty-cell">Sin resultados.</td></tr>`;
}
async function uninstallItem(idx) {
  const s = allSoftware[idx]; if (!s) return;
  try {
    const r = await invoke("SoftwareUninstall", { uninstall_string: s.uninstall_string, is_appx: s.is_appx, package_name: s.package_name });
    toast(r.message, "ok"); if (s.is_appx) loadSoftwareList();
  } catch (e) { toast(e.message, "err"); }
}

// ==================== PRIVACY & SHREDDER ====================
let shredPaths = [];
async function loadPrivacyTweaks() {
  const list = await invoke("PrivacyTweaksGet");
  document.getElementById("privacyTweaksList").innerHTML = list.map(t => `
    <div class="tweak-row">
      <div><strong>${esc(t.name)} ${t.requires_admin ? '<span class="tag amber">Admin</span>' : ''}</strong><p>${esc(t.description)}</p></div>
      <label class="switch"><input type="checkbox" ${t.enabled ? 'checked' : ''} onchange="setPrivacyTweak('${esc(t.id)}', this.checked)"/><span class="slider"></span></label>
    </div>
  `).join("");
}
async function setPrivacyTweak(id, enable) {
  try { const r = await invoke("PrivacyTweakSet", { id, enable }); toast(r.message, "ok"); }
  catch (e) { toast(e.message, "err"); loadPrivacyTweaks(); }
}
async function pickFilesForShred() {
  try {
    const r = await invoke("PickFiles", { target: "shred" });
    if (r.paths && r.paths.length) {
      shredPaths = r.paths;
      document.getElementById("shredSelectedList").innerHTML = shredPaths.map(p => `<div class="simple-row"><span class="mono">${esc(p)}</span></div>`).join("");
    }
  } catch (e) { toast(e.message, "err"); }
}
async function runShredFiles() {
  if (!shredPaths.length) return toast("Elegí archivos primero.", "err");
  const passes = parseInt(document.getElementById("shredPasses").value, 10) || 3;
  try {
    const r = await invoke("ShredFiles", { paths: shredPaths, passes });
    toast(`🔥 ${r.shredded_files} archivo(s) destruidos (${r.passes} pasadas).`, r.errors.length ? "err" : "ok");
    shredPaths = []; document.getElementById("shredSelectedList").textContent = "Sin archivos elegidos.";
  } catch (e) { toast(e.message, "err"); }
}
async function runWipeFreeSpace() {
  const drive = document.getElementById("wipeDrive").value || "C";
  const max_mb = parseInt(document.getElementById("wipeMaxMb").value, 10) || 1024;
  toast(`Limpiando espacio libre en ${drive}:\\...`, "ok");
  try { const r = await invoke("WipeFreeSpace", { drive, max_mb }); toast(r.message, "ok"); }
  catch (e) { toast(e.message, "err"); }
}

// ==================== BOOT ====================
setAppMode("easy");
refreshOverview();
setInterval(refreshOverview, 15000);
setTimeout(() => checkForUpdates(true), 2500);
