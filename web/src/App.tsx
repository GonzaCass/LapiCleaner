import {
  Activity, ChartPie, Cpu, Disc3, Eraser, HardDrive, KeyRound, Laptop, MemoryStick, Package, Puzzle, RefreshCw, Rocket, ShieldCheck, Sparkles, X, Zap, type LucideIcon,
} from "lucide-react";
import { useCallback, useEffect, useRef, useState, type ComponentType } from "react";
import type { Overview, UpdateInfo } from "./api";
import { BrandIcon } from "./BrandIcon";
import { AppContext, HelpDot } from "./context";
import { HELP } from "./help";
import { Feedback, toast, toastError } from "./kit/feedback";
import { invoke } from "./kit/ipc";
import { cn, fmtBytes } from "./kit/lib";
import { Button, Modal, Tabs, Tag } from "./kit/ui";
import { ResizeEdges, useWindowChrome, WindowControls } from "./kit/window";
import { CleanerView } from "./views/Cleaner";
import { DiskView } from "./views/Disk";
import { EasyView } from "./views/Easy";
import { RegistryView } from "./views/Registry";
import { DefragView, OptimizerView, PagingView, StatusView } from "./views/System";
import { PrivacyView, StartupView, UninstallerView } from "./views/Tools";

type Tab = "easy" | "status" | "cleaner" | "registry" | "optimizer" | "paging" | "defrag" | "startup" | "disk" | "uninstaller" | "privacy";
const TABS: Record<Tab, { title: string; icon: LucideIcon; view: ComponentType }> = {
  easy: { title: "Limpieza rápida", icon: Sparkles, view: EasyView },
  cleaner: { title: "Limpieza profunda", icon: Eraser, view: CleanerView },
  registry: { title: "Registro y copias", icon: Puzzle, view: RegistryView },
  optimizer: { title: "RAM y procesos", icon: Rocket, view: OptimizerView },
  paging: { title: "Memoria virtual", icon: MemoryStick, view: PagingView },
  defrag: { title: "Desfragmentar y TRIM", icon: Disc3, view: DefragView },
  startup: { title: "Inicio y servicios", icon: Activity, view: StartupView },
  disk: { title: "Espacio en disco", icon: ChartPie, view: DiskView },
  uninstaller: { title: "Desinstalador", icon: Package, view: UninstallerView },
  privacy: { title: "Privacidad y trituradora", icon: ShieldCheck, view: PrivacyView },
  status: { title: "Mi PC", icon: Laptop, view: StatusView },
};
type Mode = "easy" | "pro";
const NAV: Record<Mode, { label?: string; tabs: Tab[] }[]> = {
  easy: [{ tabs: ["easy", "disk", "status"] }],
  pro: [
    { label: "Limpieza", tabs: ["easy", "cleaner", "registry"] },
    { label: "Sistema", tabs: ["optimizer", "paging", "defrag", "startup"] },
    { label: "Herramientas", tabs: ["disk", "uninstaller", "privacy", "status"] },
  ],
};

export function App() {
  const maximized = useWindowChrome();
  const [mode, setMode] = useState<Mode>("easy");
  const [tab, setTab] = useState<Tab>("easy");
  const [visited, setVisited] = useState<Tab[]>(["easy"]);
  const [overview, setOverview] = useState<Overview | null>(null);
  const [helpKey, setHelpKey] = useState<string | null>(null);
  const [bannerOff, setBannerOff] = useState(false);
  const scroller = useRef<HTMLDivElement>(null);

  const refresh = useCallback(() => { invoke<Overview>("GetSystemOverview").then(setOverview).catch(toastError); }, []);
  useEffect(() => {
    refresh();
    const timer = setInterval(refresh, 15000);
    return () => clearInterval(timer);
  }, [refresh]);

  const go = (next: Tab) => {
    setTab(next);
    setVisited(v => (v.includes(next) ? v : [...v, next]));
    scroller.current?.scrollTo(0, 0);
  };
  const changeMode = (next: Mode) => {
    setMode(next);
    if (!NAV[next].some(g => g.tabs.includes(tab))) go("easy");
  };

  const isAdmin = overview?.is_admin ?? false;
  const elevate = () => { invoke("RelaunchAsAdmin").catch(toastError); };
  const disk = overview?.drives.find(d => d.mount_point.toUpperCase().startsWith("C")) ?? overview?.drives[0];
  const help = helpKey ? (HELP[helpKey] ?? HELP.easy) : null;

  return (
    <AppContext value={{ overview, isAdmin, refresh, help: setHelpKey, elevate }}>
      <ResizeEdges maximized={maximized} />
      <div className="grid h-full grid-cols-[232px_minmax(0,1fr)] grid-rows-[minmax(0,1fr)]">
        <aside className="flex min-h-0 flex-col gap-3.5 overflow-y-auto border-r bg-rail p-3">
          <div data-drag className="flex items-center gap-3 px-1.5 pt-1.5">
            <BrandIcon className="size-8.5" />
            <div>
              <div className="font-display text-[15px] font-semibold tracking-tight">LapiCleaner</div>
              <div className="text-[11.5px] text-subtle">v{__APP_VERSION__}</div>
            </div>
          </div>
          <Tabs value={mode} onChange={changeMode} options={[{ value: "easy", label: <><Sparkles />Fácil</> }, { value: "pro", label: <><Zap />Pro</> }]} />
          <nav className="grid gap-0.5">
            {NAV[mode].map((group, i) => (
              <div key={i} className="grid gap-0.5">
                {group.label && <div className="px-2.5 pt-2.5 pb-1 text-[11.5px] font-medium text-subtle">{group.label}</div>}
                {group.tabs.map(id => {
                  const { icon: Icon, title } = TABS[id];
                  return (
                    <button
                      key={id} type="button" aria-current={tab === id ? "page" : undefined} onClick={() => go(id)}
                      className={cn("flex h-9 items-center gap-2.5 rounded-lg px-2.5 text-left text-[13.5px] text-muted transition-colors duration-150 hover:bg-hover hover:text-fg", tab === id && "bg-primary/14 font-medium text-fg hover:bg-primary/18 [&_svg]:text-accent")}
                    >
                      <Icon className="size-4 shrink-0" />{title}
                    </button>
                  );
                })}
              </div>
            ))}
          </nav>
          <div className="mt-auto grid gap-2 pt-2">
            <Updater />
            {overview && (isAdmin
              ? <Tag tone="ok" className="justify-center py-1.5"><ShieldCheck />Administrador</Tag>
              : <Button size="sm" className="w-full" icon={<KeyRound />} onClick={elevate}>Abrir como administrador</Button>)}
          </div>
        </aside>

        <main className="flex min-h-0 min-w-0 flex-col">
          <header data-drag className="flex h-14 shrink-0 items-center justify-between gap-4 border-b pr-2.5 pl-6">
            <div className="flex min-w-0 items-center gap-1.5">
              <h1 className="truncate text-[17px] font-semibold">{TABS[tab].title}</h1>
              <HelpDot topic={tab} />
            </div>
            <div className="flex items-center gap-1.5">
              <Metric icon={Cpu} label="CPU" value={overview?.cpu_usage_percent} />
              <Metric icon={MemoryStick} label="RAM" value={overview?.memory_usage_percent} />
              <Metric icon={HardDrive} label="Disco" value={disk?.usage_percent} />
              <WindowControls maximized={maximized} className="ml-2 border-l pl-2.5" />
            </div>
          </header>
          <div ref={scroller} className="min-h-0 flex-1 overflow-y-auto px-6 pt-5 pb-12">
            <div className="mx-auto max-w-6xl">
              {overview && !isAdmin && !bannerOff && (
                <div className="mb-4 flex items-center gap-4 rounded-xl border border-warn/30 bg-warn/6 px-4 py-3">
                  <div className="min-w-0 flex-1 text-[13px]">
                    <strong className="font-semibold">Conviene abrirlo como administrador</strong>
                    <p className="mt-0.5 text-muted">Sin ese permiso, Windows no deja borrar todos los restos de actualizaciones, C:\Windows\Temp ni parte del registro.</p>
                  </div>
                  <Button variant="warn" size="sm" icon={<KeyRound />} onClick={elevate}>Reiniciar como admin</Button>
                  <Button variant="ghost" size="icon" aria-label="Ocultar aviso" onClick={() => setBannerOff(true)}><X /></Button>
                </div>
              )}
              {visited.map(id => {
                const View = TABS[id].view;
                return <div key={id} hidden={id !== tab} className="animate-enter"><View /></div>;
              })}
            </div>
          </div>
        </main>
      </div>

      <Modal open={!!help} onClose={() => setHelpKey(null)} title={help?.title}>
        <dl className="grid gap-4 text-[13.5px] leading-relaxed">
          <div><dt className="mb-1 font-medium text-accent">Qué hace</dt><dd className="text-muted">{help?.tech}</dd></div>
          <div><dt className="mb-1 font-medium text-accent">Qué toca</dt><dd className="break-words text-muted">{help?.targets}</dd></div>
          <div className="rounded-lg bg-ok/7 p-3"><dt className="mb-1 font-medium text-ok">Qué no toca</dt><dd className="text-muted">{help?.safe}</dd></div>
        </dl>
      </Modal>
      <Feedback />
    </AppContext>
  );
}

function Metric({ icon: Icon, label, value }: { icon: LucideIcon; label: string; value?: number }) {
  return (
    <div className="flex h-7.5 items-center gap-1.5 rounded-lg border px-2.5 text-[12.5px]" title={label}>
      <Icon className="size-3.5 text-subtle" /><span className="text-subtle max-lg:hidden">{label}</span>
      <strong className="min-w-8 text-right font-medium tabular-nums">{value === undefined ? "–" : `${value.toFixed(0)}%`}</strong>
    </div>
  );
}

function Updater() {
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [open, setOpen] = useState(false);
  const check = useCallback(async (silent: boolean) => {
    setBusy(true);
    try {
      const next = await invoke<UpdateInfo>("CheckForUpdates");
      setInfo(next);
      if (next.update_available) { if (silent) toast(`Hay una versión nueva: ${next.latest_version}.`); else setOpen(true); }
      else if (!silent) toast(`Ya tenés la última versión (${next.current_version}).`);
    } catch (e) { if (!silent) toastError(e); } finally { setBusy(false); }
  }, []);
  useEffect(() => { const t = setTimeout(() => check(true), 2500); return () => clearTimeout(t); }, [check]);

  const install = async () => {
    setBusy(true);
    try {
      if (info?.download_url) toast((await invoke<{ message: string }>("InstallUpdate", { download_url: info.download_url })).message);
      else window.open(info?.release_url ?? "https://github.com/GonzaCass/LapiCleaner/releases/latest", "_blank");
    } catch (e) { toastError(e); } finally { setBusy(false); }
  };
  return (
    <>
      <div className="flex items-center gap-1">
        <Button
          size="sm" busy={busy} icon={<RefreshCw />} variant={info?.update_available ? "primary" : "outline"} className="min-w-0 flex-1"
          onClick={() => (info?.update_available ? setOpen(true) : check(false))}
        >
          {info?.update_available ? `Actualizar a ${info.latest_version}` : info ? "Estás al día" : "Buscar actualización"}
        </Button>
        <HelpDot topic="updater" />
      </div>
      <Modal
        open={open} onClose={() => setOpen(false)} title={`LapiCleaner ${info?.latest_version ?? ""}`}
        footer={<><Button onClick={() => setOpen(false)}>Más tarde</Button><Button variant="primary" busy={busy} onClick={install}>{info?.download_url ? "Descargar e instalar" : "Abrir página de descarga"}</Button></>}
      >
        <p className="mb-3 text-[13px] text-muted">Tenés la {info?.current_version}{info?.asset_size ? `. La descarga pesa ${fmtBytes(info.asset_size)}` : ""}.</p>
        <pre className="selectable max-h-72 overflow-y-auto rounded-lg bg-rail p-3.5 font-sans text-[13px] leading-relaxed whitespace-pre-wrap">{info?.notes || "Hay una versión nueva en GitHub."}</pre>
      </Modal>
    </>
  );
}
