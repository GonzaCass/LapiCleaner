import {
  AppWindow, ArrowDownWideNarrow, BatteryMedium, ChevronDown, Clock, Database, Copy, Download, ExternalLink, File, FileClock, Folder, FolderOpen, FolderX, HardDrive, Image, Info, MemoryStick, MessageCircle, Package,
  PackageX, ScanSearch, Search, ShieldCheck, Smartphone, Sparkles, Trash2, type LucideIcon,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { BrandIcon } from "../BrandIcon";
import { confirm, Feedback, toast, toastError } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { cn, fmtBytes, num, plural } from "../kit/lib";
import { Button, Card, Empty, Input, Loading, Modal, Progress, Tabs, Tag } from "../kit/ui";

type Overview = {
  model: string; android: string; storageTotal: number; storageFree: number; ramTotal: number; ramFree: number; uptime: number; battery: number; batteryTemp: number;
  charging: boolean; batteryHealth: number; files: boolean; usage: boolean; cacheService: boolean; version: string; cache: number | null;
};
type FileItem = { path: string; bytes: number };
type Junk = { key: string; bytes: number; count: number; samples: FileItem[] };
type Deleted = { count: number; bytes: number; failed: number };
type Report = { total: number; files: number; categories: { name: string; bytes: number; files: number }[]; folders: FileItem[]; largest: FileItem[] };
type Dup = { size: number; paths: string[] };
type AppItem = { package: string; name: string; system: boolean; size: number; cache: number; lastUsed: number | null };
type CacheApp = { package: string; name: string; cache: number };
type CacheResult = { bytes: number; count: number; failed: number; stopped: boolean };
type Hooks = { __lapiResume?: () => void; __lapiBack?: () => boolean; __lapiCacheCleared?: (r: CacheResult) => void };
const hooks = window as unknown as Hooks;

const fileName = (p: string) => p.split("/").pop()!;
const folderOf = (p: string) => p.replace(/^\/storage\/emulated\/\d+\/?/, "").split("/").slice(0, -1).join("/") || "Almacenamiento interno";

const TABS = { clean: ["Limpiar", Sparkles], files: ["Archivos", Folder], apps: ["Apps", AppWindow], phone: ["Teléfono", Smartphone] } as const;
type Tab = keyof typeof TABS;

export function App() {
  const [tab, setTab] = useState<Tab>("clean");
  const [visited, setVisited] = useState<Tab[]>(["clean"]);
  const [o, setOverview] = useState<Overview | null>(null);
  const [resumes, setResumes] = useState(0);
  const refresh = useCallback(() => { invoke<Overview>("Overview").then(setOverview).catch(toastError); }, []);
  const [cache, setCache] = useState<CacheApp[] | null>(null);
  const openCache = () => { invoke<CacheApp[]>("CacheApps").then(list => (list.length ? setCache(list) : toast("La caché ya está vacía."))).catch(toastError); };
  useEffect(() => {
    hooks.__lapiCacheCleared = r => {
      setCache(null); refresh(); setResumes(n => n + 1);
      toast(`${r.stopped ? "Lo frenaste. " : ""}Se liberaron ${fmtBytes(r.bytes)} de ${plural(r.count, "app", "apps")}.${r.failed ? ` ${plural(r.failed, "app no se pudo", "apps no se pudieron")} vaciar.` : ""}`, r.failed && !r.count ? "err" : "ok");
    };
  }, [refresh]);
  const go = (t: Tab) => { setTab(t); setVisited(v => (v.includes(t) ? v : [...v, t])); };

  // Al volver de Ajustes o de desinstalar, se releen los permisos y las listas.
  useEffect(() => { refresh(); hooks.__lapiResume = () => { refresh(); setResumes(n => n + 1); }; }, [refresh]);
  useEffect(() => {
    hooks.__lapiBack = () => {
      const dialog = document.querySelector("dialog[open]");
      if (dialog) { dialog.dispatchEvent(new Event("cancel", { cancelable: true })); return true; }
      if (tab === "clean") return false;
      setTab("clean");
      return true;
    };
  }, [tab]);

  if (!o) return <Loading />;
  const needsFiles = !o.files && (tab === "clean" || tab === "files");
  return (
    <div className="flex h-full flex-col">
      <header className="flex h-14 shrink-0 items-center gap-3 px-4"><BrandIcon className="size-8" /><h1 className="text-[18px] font-semibold">{tab === "clean" ? "LapiCleaner" : TABS[tab][0]}</h1></header>
      <main className="min-h-0 flex-1 overflow-y-auto px-4 pb-6">
        {needsFiles && <FilesPermission />}
        {visited.map(t => (
          <div key={t} hidden={t !== tab || needsFiles} className="animate-enter">
            {t === "clean" && <Clean o={o} refresh={refresh} openCache={openCache} />}
            {t === "files" && o.files && <Files refresh={refresh} />}
            {t === "apps" && <Apps usage={o.usage} resumes={resumes} openCache={openCache} />}
            {t === "phone" && <Phone o={o} />}
          </div>
        ))}
      </main>
      <nav className="grid shrink-0 grid-cols-4 border-t bg-rail px-1 py-1.5">
        {(Object.keys(TABS) as Tab[]).map(t => {
          const [label, Icon] = TABS[t];
          return (
            <button key={t} type="button" aria-current={t === tab ? "page" : undefined} onClick={() => go(t)} className={cn("flex min-h-13 flex-col items-center justify-center gap-1 rounded-xl text-[12px] text-muted", t === tab && "font-medium text-fg")}>
              <span className={cn("grid h-7 w-14 place-items-center rounded-full transition-colors", t === tab && "bg-primary/20 text-accent")}><Icon className="size-5" /></span>{label}
            </button>
          );
        })}
      </nav>
      <CacheDialog apps={cache} ready={o.cacheService} onClose={() => setCache(null)} />
      <Feedback className="bottom-22" />
    </div>
  );
}

function FilesPermission() {
  return (
    <section className="mt-2 rounded-2xl border bg-surface p-5">
      <FolderOpen className="size-9 text-accent" strokeWidth={1.5} />
      <h2 className="mt-3 text-xl font-semibold text-balance">Necesita ver tus archivos</h2>
      <p className="mt-2 text-[14.5px] leading-relaxed text-muted">Con ese permiso puede buscar basura, archivos pesados y duplicados. Nada sale de tu teléfono y siempre vas a ver la lista antes de borrar.</p>
      <Button variant="primary" size="lg" className="mt-5 w-full" onClick={() => invoke("RequestFiles").catch(toastError)}>Dar permiso</Button>
      <p className="mt-3 text-[13px] text-subtle">En la pantalla que se abre, activá el acceso para LapiCleaner y volvé.</p>
    </section>
  );
}

// ---------------------------------------------------------------- Limpiar
const JUNK: Record<string, { icon: LucideIcon; title: string; plain: string; on: boolean }> = {
  temp: { icon: FileClock, title: "Temporales", plain: "Archivos .tmp, registros y descargas cortadas de hace días.", on: true },
  thumbs: { icon: Image, title: "Miniaturas", plain: "Vistas previas de fotos. Android las vuelve a crear.", on: true },
  statuses: { icon: MessageCircle, title: "Estados de WhatsApp", plain: "Copias de los estados que ya viste. Tus chats no se tocan.", on: true },
  empty: { icon: FolderX, title: "Carpetas vacías", plain: "Quedan de apps que ya no usás.", on: true },
  apk: { icon: Package, title: "Instaladores APK", plain: "Los archivos para instalar apps. Las apps instaladas quedan.", on: false },
  trash: { icon: Trash2, title: "Papelera de fotos", plain: "Fotos y videos que ya borraste. Después no se pueden recuperar.", on: false },
};

function Clean({ o, refresh, openCache }: { o: Overview; refresh: () => void; openCache: () => void }) {
  const [junk, setJunk] = useState<Junk[] | null>(null);
  const [selected, setSelected] = useState(() => new Set(Object.keys(JUNK).filter(k => JUNK[k].on)));
  const [work, setWork] = useState<"scan" | "clean" | null>(null);
  const [review, setReview] = useState(false);
  const [done, setDone] = useState<Deleted | null>(null);

  const chosen = junk?.filter(g => g.count > 0 && selected.has(g.key)) ?? [];
  const bytes = chosen.reduce((a, g) => a + g.bytes, 0);
  const count = chosen.reduce((a, g) => a + g.count, 0);
  const scan = async () => { setWork("scan"); setDone(null); try { setJunk(await invoke("JunkScan")); } catch (e) { toastError(e); } finally { setWork(null); } };
  const clean = async () => {
    setReview(false); setWork("clean");
    try { setDone(await invoke<Deleted>("JunkClean", { keys: chosen.map(g => g.key) })); setJunk(null); refresh(); } catch (e) { toastError(e); } finally { setWork(null); }
  };
  const toggle = (key: string) => setSelected(prev => { const next = new Set(prev); if (!next.delete(key)) next.add(key); return next; });
  const used = 100 - (o.storageFree / o.storageTotal) * 100;

  return (
    <div className="grid gap-4">
      <section className="rounded-2xl border bg-surface p-5">
        <h2 className="text-2xl font-semibold text-balance">
          {work === "scan" ? "Buscando basura" : work === "clean" ? "Limpiando" : done ? `Liberaste ${fmtBytes(done.bytes)}` : junk ? (count ? `Podés liberar ${fmtBytes(bytes)}` : "No hay basura para borrar") : `${fmtBytes(o.storageFree)} libres`}
        </h2>
        <p className="mt-1 text-[14px] text-muted">
          {done ? `${plural(done.count, "elemento borrado", "elementos borrados")}${done.failed ? `, ${num(done.failed)} no se pudieron borrar` : ""}.` : junk && count ? `${plural(count, "elemento", "elementos")} en lo que marcaste.` : `de ${fmtBytes(o.storageTotal)} en tu ${o.model}.`}
        </p>
        <Progress value={used} tone={used > 92 ? "bad" : used > 85 ? "warn" : "primary"} className="mt-4 h-2" />
        <div className="mt-5 grid gap-2.5">
          {junk && count > 0 && <Button variant="primary" size="lg" busy={!!work} icon={<Sparkles />} onClick={() => setReview(true)}>Ver resumen y limpiar</Button>}
          <Button variant={junk && count ? "outline" : "primary"} size="lg" busy={!!work} icon={<ScanSearch />} onClick={scan}>{junk ? "Revisar de nuevo" : "Revisar qué se puede borrar"}</Button>
        </div>
      </section>

      <Card title="Caché de las apps" icon={<AppWindow />}>
        {o.cache !== null && <strong className="text-2xl font-semibold">{fmtBytes(o.cache)}</strong>}
        <p className="mt-0.5 mb-4 text-[14px] leading-relaxed text-muted">Archivos temporales que guardan tus apps. Vaciarla no borra cuentas, chats ni datos.</p>
        {o.cache === null ? <Button size="lg" variant="primary" className="w-full" onClick={() => invoke("RequestUsage").catch(toastError)}>Dar permiso para verla</Button> : <Button size="lg" variant="primary" className="w-full" icon={<Sparkles />} onClick={openCache}>Vaciar la caché</Button>}
      </Card>

      <section className="divide-y rounded-2xl border bg-surface px-4">
        {Object.entries(JUNK).map(([key, info]) => {
          const group = junk?.find(g => g.key === key);
          return (
            <label key={key} className="flex min-h-16 items-center gap-3.5 py-3">
              <info.icon className={cn("size-5 shrink-0", selected.has(key) ? "text-accent" : "text-subtle")} />
              <div className="min-w-0 flex-1"><div className="flex items-center gap-2 text-[15px] font-medium">{info.title}{group && <Tag tone={group.count ? "accent" : "neutral"}>{!group.count ? "Nada" : group.bytes ? fmtBytes(group.bytes) : num(group.count)}</Tag>}</div><p className="mt-0.5 text-[13px] leading-snug text-muted">{info.plain}</p></div>
              <input type="checkbox" className="size-5 shrink-0" checked={selected.has(key)} onChange={() => toggle(key)} />
            </label>
          );
        })}
      </section>

      <Databases refresh={refresh} />

      <Modal
        open={review} onClose={() => setReview(false)} title="Antes de limpiar, revisá esto"
        footer={<><Button size="lg" className="flex-1" onClick={() => setReview(false)}>Cancelar</Button><Button size="lg" variant="primary" className="flex-1" onClick={clean}>Sí, limpiar</Button></>}
      >
        <strong className="text-3xl font-semibold text-accent">{fmtBytes(bytes)}</strong>
        <p className="mb-2 text-[13.5px] text-muted">{plural(count, "elemento", "elementos")}. Se borran para siempre.</p>
        <div className="divide-y">
          {chosen.map(g => {
            const { icon: Icon, title } = JUNK[g.key];
            return (
              <details key={g.key} className="group">
                <summary className="flex min-h-13 items-center gap-3"><Icon className="size-5 text-accent" /><span className="flex-1 text-[15px] font-medium">{title}</span><span className="text-right text-[13px] text-muted">{g.bytes > 0 && fmtBytes(g.bytes)}<br />{num(g.count)}</span><ChevronDown className="size-4 text-subtle transition-transform group-open:rotate-180" /></summary>
                <ul className="mb-3 grid gap-2 rounded-xl bg-rail p-3 text-[12.5px]">
                  {g.samples.map(s => <li key={s.path} className="flex justify-between gap-3"><span className="min-w-0 break-all">{fileName(s.path)}<span className="block text-subtle">{folderOf(s.path)}</span></span><span className="shrink-0 text-muted">{s.bytes > 0 && fmtBytes(s.bytes)}</span></li>)}
                  {g.count > g.samples.length && <li className="text-subtle">y {num(g.count - g.samples.length)} más</li>}
                </ul>
              </details>
            );
          })}
        </div>
        <p className="mt-3 flex gap-2.5 rounded-xl bg-ok/7 p-3 text-[13.5px] leading-relaxed"><ShieldCheck className="mt-0.5 size-4 shrink-0 text-ok" />{selected.has("trash") ? "Las fotos de tu galería no se tocan, solo las que ya habías borrado." : "Tus fotos, videos, documentos y chats no se tocan."}</p>
      </Modal>
    </div>
  );
}

/** Elige qué apps vaciar. Android obliga a pasar por los Ajustes de cada una: lo hace el servicio o la persona. */
function CacheDialog({ apps, ready, onClose }: { apps: CacheApp[] | null; ready: boolean; onClose: () => void }) {
  const [skip, setSkip] = useState(new Set<string>());
  const chosen = apps?.filter(a => !skip.has(a.package)) ?? [];
  const bytes = chosen.reduce((a, x) => a + x.cache, 0);
  const all = chosen.length === apps?.length;
  const toggle = (name: string) => setSkip(prev => { const next = new Set(prev); if (!next.delete(name)) next.add(name); return next; });
  return (
    <Modal
      open={!!apps} onClose={onClose} title="Vaciar la caché"
      footer={ready
        ? <Button size="lg" variant="primary" className="w-full" disabled={!chosen.length} icon={<Sparkles />} onClick={() => invoke("ClearCache", { packages: chosen.map(a => a.package) }).catch(toastError)}>Vaciar {fmtBytes(bytes)} de {plural(chosen.length, "app", "apps")}</Button>
        : <Button size="lg" variant="primary" className="w-full" onClick={() => invoke("CacheServiceOn").catch(toastError)}>Activar en Accesibilidad</Button>}
    >
      {ready ? <p className="mb-3 text-[14px] leading-relaxed text-muted">Vas a ver pasar los Ajustes de cada app. No toques la pantalla hasta que termine; si querés frenar, tocá «Detener».</p> : (
        <div className="mb-3 grid gap-2 text-[14px] leading-relaxed text-muted">
          <p>Android solo deja vaciarla desde los Ajustes de cada app. Con el permiso de accesibilidad, LapiCleaner lo hace por vos en todas.</p>
          <p>En la pantalla que se abre, buscá <strong className="font-medium text-fg">Vaciar la caché de las apps</strong> y activalo. Si aparece «Ajuste restringido», entrá a <button type="button" className="font-medium text-accent" onClick={() => invoke("AppInfo", { package: "com.gonzacass.lapicleaner" }).catch(toastError)}>la información de LapiCleaner</button>, tocá los tres puntos y «Permitir ajustes restringidos».</p>
          <p>Si preferís no darlo, tocá una app de la lista y vaciala a mano.</p>
        </div>
      )}
      {ready && <label className="flex min-h-11 items-center gap-3 border-b text-[14px]"><input type="checkbox" className="size-5" checked={all} onChange={() => setSkip(all ? new Set(apps!.map(a => a.package)) : new Set())} />Todas</label>}
      <ul className="divide-y">{apps?.map(a => {
        const row = <><img src={`/icon/${a.package}`} alt="" loading="lazy" className="size-8 shrink-0" /><span className="min-w-0 flex-1 truncate text-left text-[14.5px]">{a.name}</span><span className="shrink-0 text-[13.5px] text-muted tabular-nums">{fmtBytes(a.cache)}</span></>;
        return <li key={a.package}>{ready ? <label className="flex min-h-13 items-center gap-3"><input type="checkbox" className="size-5 shrink-0" checked={!skip.has(a.package)} onChange={() => toggle(a.package)} />{row}</label> : <button type="button" className="flex min-h-13 w-full items-center gap-3" onClick={() => invoke("AppInfo", { package: a.package }).catch(toastError)}>{row}</button>}</li>;
      })}</ul>
      {ready && <p className="mt-4 text-[13px] leading-relaxed text-subtle">Algunas apps de bancos avisan si hay permisos de accesibilidad activos. <button type="button" className="font-medium text-accent" onClick={() => invoke("CacheServiceOff").then(() => { onClose(); toast("Permiso de accesibilidad desactivado."); hooks.__lapiResume?.(); }).catch(toastError)}>Desactivarlo</button></p>}
    </Modal>
  );
}

function Databases({ refresh }: { refresh: () => void }) {
  const [found, setFound] = useState<FileItem[] | null>(null);
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState("");
  const work = async (action: () => Promise<void>) => { setBusy(true); try { await action(); } catch (e) { toastError(e); } finally { setBusy(false); } };
  const scan = () => work(async () => { setResult(""); setFound(await invoke("Databases")); });
  const compact = () => work(async () => {
    const r = await invoke<Deleted>("CompactDatabases");
    setFound(null); refresh();
    setResult(`${plural(r.count, "base optimizada", "bases optimizadas")}, ${fmtBytes(r.bytes)} liberados.${r.failed ? ` ${plural(r.failed, "quedó como estaba", "quedaron como estaban")}.` : ""}`);
  });
  const bytes = found?.reduce((a, f) => a + f.bytes, 0) ?? 0;
  return (
    <Card title="Bases de datos" icon={<Database />}>
      <p className="mb-4 text-[14px] leading-relaxed text-muted">{result || (!found ? "Compacta las bases que las apps dejan en tu almacenamiento. No borra información." : found.length ? `${plural(found.length, "base", "bases")} con ${fmtBytes(bytes)} desperdiciados.` : "Ya están optimizadas.")}</p>
      {!!found?.length && <ul className="mb-4 grid gap-2 rounded-xl bg-rail p-3 text-[12.5px]">{found.slice(0, 20).map(f => <li key={f.path} className="flex justify-between gap-3"><span className="min-w-0 break-all">{fileName(f.path)}<span className="block text-subtle">{folderOf(f.path)}</span></span><span className="shrink-0 text-muted">{fmtBytes(f.bytes)}</span></li>)}{found.length > 20 && <li className="text-subtle">y {num(found.length - 20)} más</li>}</ul>}
      <Button size="lg" className="w-full" variant={found?.length ? "primary" : "outline"} busy={busy} icon={found?.length ? <Database /> : <ScanSearch />} onClick={found?.length ? compact : scan}>{found?.length ? "Optimizar" : "Buscar bases para optimizar"}</Button>
    </Card>
  );
}

// ---------------------------------------------------------------- Archivos
const COLORS = ["bg-primary", "bg-sky-400", "bg-emerald-400", "bg-amber-400", "bg-rose-400", "bg-zinc-500"];

function Files({ refresh }: { refresh: () => void }) {
  const [tab, setTab] = useState<"space" | "dups">("space");
  const [report, setReport] = useState<Report | null>(null);
  const [dups, setDups] = useState<Dup[] | null>(null);
  const [selected, setSelected] = useState(new Set<string>());
  const [busy, setBusy] = useState(false);
  useEffect(() => { invoke<Report>("StorageReport").then(setReport).catch(toastError); }, []);

  const findDups = async () => { setBusy(true); try { setDups(await invoke("Duplicates")); } catch (e) { toastError(e); } finally { setBusy(false); } };
  const toggle = (path: string) => setSelected(prev => { const next = new Set(prev); if (!next.delete(path)) next.add(path); return next; });
  const sizes = useMemo(() => new Map([...(report?.largest.map(f => [f.path, f.bytes] as const) ?? []), ...(dups?.flatMap(g => g.paths.map(p => [p, g.size] as const)) ?? [])]), [report, dups]);
  const bytes = [...selected].reduce((a, p) => a + (sizes.get(p) ?? 0), 0);

  const remove = async () => {
    const paths = [...selected];
    const allCopies = dups?.some(g => g.paths.every(p => selected.has(p)));
    const ok = await confirm({
      title: `Borrar ${plural(paths.length, "archivo", "archivos")}`, ok: `Borrar ${fmtBytes(bytes)}`, danger: true,
      body: <><p>Se borran para siempre, no van a la papelera.</p>{allCopies && <p className="mt-2 text-warn">Marcaste todas las copias de un archivo: no va a quedar ninguna.</p>}<ul className="mt-3 max-h-60 overflow-y-auto text-fg">{paths.map(p => <li key={p} className="py-1 break-all">{fileName(p)}<span className="block text-[12.5px] text-subtle">{folderOf(p)}</span></li>)}</ul></>,
    });
    if (!ok) return;
    try {
      const r = await invoke<Deleted>("DeleteFiles", { paths });
      toast(`Liberaste ${fmtBytes(r.bytes)}.${r.failed ? ` ${num(r.failed)} no se pudieron borrar.` : ""}`, r.failed ? "err" : "ok");
      setSelected(new Set()); refresh();
      setReport(await invoke("StorageReport"));
      if (dups) await findDups();
    } catch (e) { toastError(e); }
  };
  const row = (path: string, size: number, extra?: ReactNode) => (
    <div key={path} className="flex min-h-14 items-center gap-3 py-2">
      <input type="checkbox" className="size-5 shrink-0" aria-label={`Marcar ${fileName(path)}`} checked={selected.has(path)} onChange={() => toggle(path)} />
      <button type="button" className="min-w-0 flex-1 text-left" onClick={() => invoke("OpenFile", { path }).catch(toastError)}>
        <span className="block truncate text-[14.5px]">{fileName(path)}</span><span className="block truncate text-[12.5px] text-subtle">{folderOf(path)}</span>
      </button>
      {extra}<span className="shrink-0 text-[13.5px] tabular-nums text-muted">{fmtBytes(size)}</span>
    </div>
  );
  return (
    <div className="grid gap-4">
      <Tabs value={tab} onChange={setTab} options={[{ value: "space", label: <><HardDrive />Espacio</> }, { value: "dups", label: <><Copy />Duplicados</> }]} />
      {tab === "space" && (!report ? <Loading>Mirando tus archivos…</Loading> : <>
        <Card title={`${fmtBytes(report.total)} en ${plural(report.files, "archivo", "archivos")}`}>
          <div className="flex h-3.5 gap-0.5 overflow-hidden rounded-full bg-raised">{report.categories.map((c, i) => <div key={c.name} className={COLORS[i % 6]} style={{ width: `${(c.bytes / (report.total || 1)) * 100}%` }} />)}</div>
          <ul className="mt-4 grid gap-2.5 text-[14px]">{report.categories.map((c, i) => <li key={c.name} className="flex items-center gap-2.5"><i className={cn("size-2.5 rounded-full", COLORS[i % 6])} />{c.name}<span className="ml-auto text-muted">{fmtBytes(c.bytes)}</span></li>)}</ul>
        </Card>
        <Card title="Archivos más grandes" icon={<File />}><div className="divide-y">{report.largest.map(f => row(f.path, f.bytes))}</div>{!report.largest.length && <Empty>No hay archivos de más de 1 MB.</Empty>}</Card>
        <Card title="Carpetas más pesadas" icon={<Folder />}><ul className="grid gap-3.5">{report.folders.map(f => <li key={f.path} className="text-[14px]"><div className="mb-1.5 flex justify-between gap-3"><span className="truncate">{f.path.replace(/^\/storage\/emulated\/\d+\//, "")}</span><span className="shrink-0 text-muted">{fmtBytes(f.bytes)}</span></div><Progress value={(f.bytes / report.folders[0].bytes) * 100} /></li>)}</ul></Card>
      </>)}
      {tab === "dups" && (!dups ? (
        <Card title="Archivos repetidos"><p className="mb-4 text-[14px] leading-relaxed text-muted">Compara el contenido, no el nombre. Si tenés muchos videos puede tardar unos minutos.</p><Button variant="primary" size="lg" className="w-full" busy={busy} icon={<ScanSearch />} onClick={findDups}>Buscar duplicados</Button></Card>
      ) : !dups.length ? <Empty>No hay archivos repetidos de más de 100 KB.</Empty> : <>
        <Button size="lg" onClick={() => setSelected(new Set(dups.flatMap(g => g.paths.slice(1))))}>Marcar las copias y dejar el original</Button>
        {dups.map(g => <Card key={g.paths[0]} title={`${plural(g.paths.length, "copia", "copias")} de ${fmtBytes(g.size)}`}><div className="divide-y">{g.paths.map((p, i) => row(p, g.size, i === 0 && <Tag tone="ok">Original</Tag>))}</div></Card>)}
      </>)}
      {selected.size > 0 && <div className="sticky bottom-0 -mx-1"><Button variant="danger" size="lg" className="w-full shadow-xl" icon={<Trash2 />} onClick={remove}>Borrar {plural(selected.size, "archivo", "archivos")}, {fmtBytes(bytes)}</Button></div>}
    </div>
  );
}

// ---------------------------------------------------------------- Apps
const SORTS = { size: "Tamaño", cache: "Caché", unused: "Sin usar" } as const;
const ago = (ms: number | null) => {
  if (!ms) return "sin uso registrado";
  const days = Math.floor((Date.now() - ms) / 86_400_000);
  return days < 1 ? "usada hoy" : days < 60 ? `usada hace ${plural(days, "día", "días")}` : `usada hace ${Math.floor(days / 30)} meses`;
};

function Apps({ usage, resumes, openCache }: { usage: boolean; resumes: number; openCache: () => void }) {
  const [apps, setApps] = useState<AppItem[] | null>(null);
  const [q, setQ] = useState("");
  const [sort, setSort] = useState<keyof typeof SORTS>("size");
  const [open, setOpen] = useState<string | null>(null);
  const load = useCallback(() => { invoke<AppItem[]>("Apps").then(setApps).catch(toastError); }, []);
  useEffect(load, [load, usage, resumes]);

  const cache = apps?.reduce((a, x) => a + x.cache, 0) ?? 0;
  const shown = apps?.filter(a => a.name.toLowerCase().includes(q.toLowerCase())).sort((a, b) => !usage ? a.name.localeCompare(b.name) : sort === "unused" ? (a.lastUsed ?? 0) - (b.lastUsed ?? 0) : sort === "cache" ? b.cache - a.cache : b.size - a.size);
  return (
    <div className="grid gap-4">
      {!usage && <Card title="Ver tamaño y último uso" icon={<ArrowDownWideNarrow />}><p className="mb-4 text-[14px] leading-relaxed text-muted">Con el permiso «Acceso a datos de uso» podés ver cuánto ocupa cada app y cuáles hace mucho que no abrís.</p><Button variant="primary" size="lg" className="w-full" onClick={() => invoke("RequestUsage").catch(toastError)}>Dar permiso</Button></Card>}
      {usage && (
        <Card title={`${fmtBytes(cache)} en caché de apps`}>
          <Button size="lg" className="w-full" icon={<Sparkles />} onClick={openCache}>Vaciar la caché</Button>
        </Card>
      )}
      <div className="relative"><Search className="absolute top-3.5 left-3.5 size-4 text-subtle" /><Input className="h-11 pl-10 text-[15px]" placeholder="Buscar app" aria-label="Buscar app" value={q} onChange={e => setQ(e.target.value)} /></div>
      {usage && <Tabs value={sort} onChange={setSort} options={(Object.keys(SORTS) as (keyof typeof SORTS)[]).map(value => ({ value, label: SORTS[value] }))} />}
      {!shown ? <Loading>Buscando apps…</Loading> : !shown.length ? <Empty>No hay apps con ese nombre.</Empty> : (
        <section className="divide-y rounded-2xl border bg-surface px-4">
          {shown.map(a => (
            <div key={a.package}>
              <button type="button" aria-expanded={open === a.package} className="flex min-h-16 w-full items-center gap-3.5 py-2.5 text-left" onClick={() => setOpen(open === a.package ? null : a.package)}>
                <img src={`/icon/${a.package}`} alt="" loading="lazy" className="size-10 shrink-0" />
                <span className="min-w-0 flex-1"><span className="block truncate text-[15px] font-medium">{a.name}</span><span className="block truncate text-[13px] text-muted">{usage ? ago(a.lastUsed) : a.package}{a.system && ", del sistema"}</span></span>
                {usage && <span className="shrink-0 text-right text-[13.5px] tabular-nums">{fmtBytes(sort === "cache" ? a.cache : a.size + a.cache)}</span>}
              </button>
              {open === a.package && <div className="flex gap-2 pb-3.5"><Button className="flex-1" icon={<Info />} onClick={() => invoke("AppInfo", { package: a.package }).catch(toastError)}>Detalles</Button>{!a.system && <Button variant="dangerOutline" className="flex-1" icon={<PackageX />} onClick={() => invoke("Uninstall", { package: a.package }).catch(toastError)}>Desinstalar</Button>}</div>}
            </div>
          ))}
        </section>
      )}
    </div>
  );
}

// ---------------------------------------------------------------- Teléfono
const HEALTH: Record<number, string> = { 2: "buena", 3: "sobrecalentada", 4: "agotada", 5: "con sobretensión", 7: "fría" };

function Phone({ o }: { o: Overview }) {
  const [checking, setChecking] = useState(false);
  const [update, setUpdate] = useState<string | null>(null);
  const check = async () => {
    setChecking(true);
    try { const r = await invoke<{ latest: string; available: boolean }>("CheckForUpdates"); if (r.available) setUpdate(r.latest); else toast("Ya tenés la última versión para Android."); }
    catch { toast("No se pudo buscar. Fijate si tenés internet.", "err"); } finally { setChecking(false); }
  };
  const h = Math.floor(o.uptime / 3600);
  const stat = (Icon: LucideIcon, label: string, value: string, detail: string, percent?: number) => (
    <section className="rounded-2xl border bg-surface p-4.5"><div className="flex items-center gap-2 text-[13.5px] text-muted"><Icon className="size-4.5 text-accent" />{label}</div><div className="mt-1.5 text-xl font-semibold">{value}</div><p className="text-[13.5px] text-muted">{detail}</p>{percent !== undefined && <Progress value={percent} className="mt-3" tone={percent > 92 ? "bad" : percent > 85 ? "warn" : "primary"} />}</section>
  );
  return (
    <div className="grid gap-3.5">
      {stat(Smartphone, "Modelo", o.model, `Android ${o.android}`)}
      {stat(HardDrive, "Almacenamiento", `${fmtBytes(o.storageFree)} libres`, `de ${fmtBytes(o.storageTotal)}`, 100 - (o.storageFree / o.storageTotal) * 100)}
      {stat(MemoryStick, "Memoria", `${fmtBytes(o.ramFree)} disponibles`, `de ${fmtBytes(o.ramTotal)}. Android la administra solo.`, 100 - (o.ramFree / o.ramTotal) * 100)}
      {o.battery >= 0 && stat(BatteryMedium, "Batería", `${o.battery}%${o.charging ? ", cargando" : ""}`, `${o.batteryTemp.toLocaleString("es-AR")} °C${HEALTH[o.batteryHealth] ? `, salud ${HEALTH[o.batteryHealth]}` : ""}`)}
      {stat(Clock, "Encendido hace", h >= 24 ? `${Math.floor(h / 24)} d ${h % 24} h` : `${h} h ${Math.floor((o.uptime % 3600) / 60)} min`, "Reiniciarlo cada tanto ayuda si anda lento.")}
      <Card title={`LapiCleaner ${o.version}`}>
        {update ? <Button variant="primary" size="lg" className="w-full" icon={<Download />} onClick={() => invoke("OpenReleases").catch(toastError)}>Descargar la {update}</Button> : <Button size="lg" className="w-full" busy={checking} onClick={check}>Buscar actualización</Button>}
        <Button variant="ghost" size="lg" className="mt-2 w-full" icon={<ExternalLink />} onClick={() => invoke("OpenReleases").catch(toastError)}>Ver en GitHub</Button>
      </Card>
    </div>
  );
}
