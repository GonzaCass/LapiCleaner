import { Briefcase, Check, ChevronDown, Cookie, Gamepad2, Globe, Lock, PartyPopper, Puzzle, Recycle, RefreshCw, ScanSearch, ShieldCheck, Sparkles, Trash2, TriangleAlert, Zap, type LucideIcon } from "lucide-react";
import { useEffect, useState, type ReactNode } from "react";
import type { CleanResult, EasyCleanResult, EasyGroup, EasyScanResult } from "../api";
import { HelpDot, PathRow, useApp } from "../context";
import { CloseNotice, Leftovers, namesOf, ProgramsCard, type Retry } from "../Programs";
import { toast, toastError } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { cn, fmtBytes, num, plural } from "../kit/lib";
import { Button, Card, Modal, Progress, Tag } from "../kit/ui";

const OPTIONS = {
  windows_junk: { icon: Trash2, title: "Basura de Windows", plain: "Archivos temporales y registros que Windows ya no necesita.", on: true, admin: "Parcial sin admin" },
  win_updates: { icon: RefreshCw, title: "Restos de actualizaciones", plain: "Copias viejas que quedan después de instalar actualizaciones.", on: true, admin: "Requiere admin" },
  recycle_bin: { icon: Recycle, title: "Papelera", plain: "Lo que ya habías mandado a la papelera.", on: true },
  browser_cache: { icon: Globe, title: "Caché de navegadores", plain: "Imágenes y temporales de páginas. Las contraseñas y sesiones quedan.", on: true },
  apps_gaming: { icon: Gamepad2, title: "Apps y juegos", plain: "Caché de Discord, Steam y la placa de video. Se regenera sola.", on: true },
  work_apps: { icon: Briefcase, title: "Trabajo y oficina", plain: "Caché de Office, Teams y WhatsApp. Tus archivos y chats no se tocan.", on: true },
  browser_privacy: { icon: Cookie, title: "Cookies e historial", plain: "Vas a tener que volver a iniciar sesión en las páginas.", on: false, caution: true },
  registry: { icon: Puzzle, title: "Registro", plain: "Entradas de programas que ya no existen. Antes se guarda una copia.", on: true, admin: "Parcial sin admin" },
  ram_optimize: { icon: Zap, title: "Liberar memoria", plain: "Vacía la memoria que no se usa. No borra nada ni cierra programas.", on: true },
} satisfies Record<string, { icon: LucideIcon; title: string; plain: string; on: boolean; admin?: string; caution?: boolean }>;
type Key = keyof typeof OPTIONS;
type Info = { icon: LucideIcon; title: string; plain: string; on: boolean; admin?: string; caution?: boolean };
const KEYS = Object.keys(OPTIONS) as Key[];
type Options = Record<Key, boolean>;
const preset = (pick: (k: Key) => boolean) => Object.fromEntries(KEYS.map(k => [k, pick(k)])) as Options;
const groupSize = (g: EasyGroup) => (g.key === "registry" ? plural(g.files, "entrada", "entradas") : fmtBytes(g.bytes));

export function EasyView() {
  const { isAdmin, refresh } = useApp();
  const [options, setOptions] = useState<Options>(() => preset(k => OPTIONS[k].on));
  const [scan, setScan] = useState<EasyScanResult | null>(null);
  const [stale, setStale] = useState(false);
  const [work, setWork] = useState<"scan" | "clean" | null>(null);
  const [progress, setProgress] = useState({ pct: 0, text: "" });
  const [confirming, setConfirming] = useState(false);
  const [done, setDone] = useState<EasyCleanResult | null>(null);
  /** Programas que se cierran antes de limpiar. Nunca vienen marcados. */
  const [close, setClose] = useState(new Set<string>());

  useEffect(() => {
    window.__lapiProgress = ev => setProgress(p => ({ pct: ev.pct ?? p.pct, text: ev.text || p.text }));
    return () => { window.__lapiProgress = undefined; };
  }, []);
  useEffect(() => {
    if (work !== "scan") return;
    const steps = ["Mirando los temporales de Windows…", "Revisando los navegadores…", "Revisando apps, juegos y registro…"];
    let pct = 12;
    setProgress({ pct, text: steps[0] });
    const timer = setInterval(() => { pct = Math.min(90, pct + 9); setProgress({ pct, text: steps[Math.min(2, Math.floor(pct / 34))] }); }, 420);
    return () => clearInterval(timer);
  }, [work]);

  // Cambiar la selección invalida la revisión: nunca se limpia algo que no se mostró antes.
  const change = (next: Options) => { setOptions(next); setDone(null); if (scan) { setScan(null); setStale(true); } };

  const runScan = async () => {
    if (!KEYS.some(k => options[k])) return toast("Marcá al menos una opción.", "err");
    setWork("scan"); setDone(null); setClose(new Set());
    try { setScan(await invoke<EasyScanResult>("EasyScan", { options })); setStale(false); } catch (e) { toastError(e); } finally { setWork(null); }
  };
  const runClean = async () => {
    setConfirming(false); setWork("clean"); setProgress({ pct: 8, text: "Empezando a limpiar…" });
    try {
      const result = await invoke<EasyCleanResult>("EasyClean", { options, close: [...close] });
      setDone(result); setScan(null); refresh();
      toast(`Listo: ${fmtBytes(result.freed_bytes)} liberados.`);
    } catch (e) { toastError(e); } finally { setWork(null); }
  };

  /** Cierra lo elegido y repite solo lo que había quedado en uso. */
  const retry: Retry = async (ids, force) => {
    if (!done) return;
    setWork("clean"); setProgress({ pct: 8, text: "Cerrando programas…" });
    try {
      const r = await invoke<CleanResult>("CleanerClean", { rule_ids: done.pending_rules, close: ids, force });
      setDone({ ...done, ...r, freed_bytes: done.freed_bytes + r.total_freed_bytes, deleted_files: done.deleted_files + r.total_deleted_files, skipped_denied: Math.max(done.skipped_denied, r.skipped_denied) });
      refresh();
      toast(r.total_freed_bytes ? `${fmtBytes(r.total_freed_bytes)} más liberados.` : "No se pudo borrar nada más.", r.total_freed_bytes ? "ok" : "err");
    } catch (e) { toastError(e); } finally { setWork(null); }
  };

  const groups = scan?.groups.filter(g => options[g.key as Key] && (g.files > 0 || g.bytes > 0)) ?? [];
  const found = !!scan && (scan.total_bytes > 0 || scan.registry_issues > 0);
  const step = confirming || work === "clean" ? 3 : scan ? 2 : 1;
  const score = done?.new_score ?? scan?.score;
  const closing = namesOf(scan?.programs ?? [], close);

  let headline: ReactNode = "Dejá tu PC más liviana";
  let detail = "Marcá qué querés limpiar y tocá Revisar. Antes de borrar te mostramos la lista completa para que la confirmes.";
  if (stale) { headline = "Cambiaste la selección"; detail = "Tocá Revisar para ver qué se borraría con lo que marcaste."; }
  if (scan) {
    headline = found ? <>Podés liberar {fmtBytes(scan.total_bytes)}</> : "Tu PC ya está limpia";
    detail = found ? `Encontramos ${plural(scan.total_files, "elemento", "elementos")}. Abajo está el detalle.` : "No hay nada importante para borrar con lo que marcaste.";
  }
  if (done) {
    headline = <>Liberaste {fmtBytes(done.freed_bytes)}</>;
    detail = `${plural(done.deleted_files, "elemento borrado", "elementos borrados")}${done.ram_freed_mb > 0 ? ` y ${num(Math.round(done.ram_freed_mb))} MB de memoria liberados` : ""}.`;
  }
  if (work) { headline = work === "scan" ? "Revisando tu PC" : "Limpiando"; detail = work === "scan" ? "Todavía no se borra nada." : "No cierres el programa hasta que termine."; }

  return (
    <div className="grid gap-5">
      <section className="flex items-center gap-7 rounded-xl border bg-surface p-6 max-md:flex-col max-md:items-start">
        <Ring score={score} spinning={!!work} />
        <div className="min-w-0 flex-1">
          <ol className="mb-3 flex gap-4 text-[12.5px] text-subtle">
            {["Elegí", "Revisá", "Limpiá"].map((label, i) => (
              <li key={label} className={cn("flex items-center gap-1.5", step === i + 1 && "font-medium text-fg")} aria-current={step === i + 1 ? "step" : undefined}>
                <span className={cn("grid size-5 place-items-center rounded-full bg-raised text-[11px]", step >= i + 1 && "bg-primary text-on-primary")}>{step > i + 1 ? <Check className="size-3" /> : i + 1}</span>{label}
              </li>
            ))}
          </ol>
          <h2 className="text-2xl font-semibold text-balance">{headline}</h2>
          <p className="mt-1.5 max-w-xl text-[13.5px] leading-relaxed text-muted">{detail}</p>
          {work ? (
            <div className="mt-4 max-w-xl"><Progress value={progress.pct} className="h-2" /><p className="mt-2 text-[12.5px] text-muted" aria-live="polite">{progress.text}</p></div>
          ) : (
            <div className="mt-4 flex flex-wrap gap-2.5">
              {scan && (found || options.ram_optimize) && (
                <Button variant="primary" size="lg" icon={<Sparkles />} onClick={() => setConfirming(true)}>{scan.total_bytes > 0 ? `Limpiar ${fmtBytes(scan.total_bytes)}` : "Ver resumen y limpiar"}</Button>
              )}
              <Button variant={scan ? "outline" : "primary"} size="lg" icon={<ScanSearch />} onClick={runScan}>{scan ? "Revisar de nuevo" : "Revisar qué se puede borrar"}</Button>
            </div>
          )}
        </div>
      </section>

      {scan && !work && <ProgramsCard programs={scan.programs} picked={close} onChange={setClose} />}

      {done && (
        <Card title="Limpieza terminada" icon={<PartyPopper />}>
          <Leftovers key={done.freed_bytes + done.skipped_locked} left={done} busy={!!work} onRetry={retry}><ul className="grid gap-2 text-[13px]">
            {(done.summary_lines.length ? done.summary_lines : ["Limpieza aplicada."]).map((line, i) => <li key={i} className="flex gap-2"><Check className="mt-0.5 size-4 shrink-0 text-ok" />{line}</li>)}
            {done.registry_failed > 0 && <li className="flex gap-2 text-warn"><TriangleAlert className="mt-0.5 size-4 shrink-0" />{plural(done.registry_failed, "entrada del registro no se pudo", "entradas del registro no se pudieron")} quitar{done.is_admin ? "" : " sin ser administrador"}.</li>}
          </ul></Leftovers>
        </Card>
      )}

      <section>
        <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h3 className="text-[15px] font-semibold">Qué incluir en la limpieza</h3>
          <div className="flex gap-1.5">
            <Button size="sm" disabled={!!work} onClick={() => change(preset(k => OPTIONS[k].on))}>Recomendado</Button>
            <Button size="sm" disabled={!!work} onClick={() => change(preset(() => true))}>Todo</Button>
            <Button size="sm" disabled={!!work} onClick={() => change(preset(() => false))}>Nada</Button>
          </div>
        </div>
        <div className="grid grid-cols-[repeat(auto-fill,minmax(270px,1fr))] gap-3">
          {KEYS.map(key => {
            const info: Info = OPTIONS[key];
            const checked = options[key];
            const group = scan?.groups.find(g => g.key === key);
            return (
              <label key={key} className={cn("flex cursor-pointer gap-3 rounded-xl border bg-surface p-3.5 transition-colors duration-150 hover:bg-raised", checked && "border-primary/45", work && "pointer-events-none opacity-60")}>
                <info.icon className={cn("mt-0.5 size-5 shrink-0", checked ? "text-accent" : "text-subtle")} />
                <div className="min-w-0 flex-1">
                  <div className="text-[13.5px] font-medium">{info.title}</div>
                  <p className={cn("mt-0.5 text-[12.5px] leading-snug text-muted", info.caution && "text-warn")}>{info.plain}</p>
                  <div className="mt-2 flex flex-wrap gap-1.5 empty:hidden">
                    {scan && checked && key !== "ram_optimize" && <Tag tone={group?.files ? "accent" : "neutral"}>{group ? groupSize(group) : "Nada para borrar"}</Tag>}
                    {info.admin && !isAdmin && <Tag tone="warn"><Lock />{info.admin}</Tag>}
                  </div>
                </div>
                <div className="-mt-1 -mr-1 flex flex-col items-center gap-1.5">
                  <HelpDot topic={`card_${key}`} />
                  <input type="checkbox" className="size-4" checked={checked} disabled={!!work} onChange={e => change({ ...options, [key]: e.target.checked })} />
                </div>
              </label>
            );
          })}
        </div>
      </section>

      {groups.length > 0 && !work && (
        <Card title="Qué se va a borrar" icon={<ScanSearch />} action={<strong className="text-[15px] font-semibold text-accent">{fmtBytes(scan!.total_bytes)}</strong>}><Groups groups={groups} /></Card>
      )}

      <Modal
        wide open={confirming} onClose={() => setConfirming(false)} title="Antes de limpiar, revisá esto"
        footer={<><Button onClick={() => setConfirming(false)}>Cancelar</Button><Button variant="primary" icon={<Sparkles />} onClick={runClean}>{scan?.total_bytes ? `Sí, limpiar ${fmtBytes(scan.total_bytes)}` : "Sí, limpiar"}</Button></>}
      >
        <div className="mb-4 flex items-baseline gap-3">
          <strong className="text-3xl font-semibold text-accent">{fmtBytes(scan?.total_bytes)}</strong>
          <span className="text-[13px] text-muted">{plural(scan?.total_files ?? 0, "elemento", "elementos")} en {plural(groups.length, "categoría", "categorías")}</span>
        </div>
        <Groups groups={groups} />
        <CloseNotice names={closing} />
        {options.ram_optimize && <p className="flex items-center gap-3 border-t px-1 py-3 text-[13px]"><Zap className="size-4 text-accent" />También se libera memoria. Eso no borra archivos.</p>}
        <p className="mt-3 flex gap-2.5 rounded-lg bg-ok/7 p-3 text-[13px] leading-relaxed"><ShieldCheck className="mt-0.5 size-4 shrink-0 text-ok" />Tus documentos, fotos, descargas y contraseñas no se tocan.{options.registry && " Antes de limpiar el registro se guarda una copia para poder deshacerlo."}</p>
      </Modal>
    </div>
  );
}

function Groups({ groups }: { groups: EasyGroup[] }) {
  return (
    <div className="divide-y">
      {groups.map(g => {
        const info: Info | undefined = OPTIONS[g.key as Key];
        const Icon = info?.icon ?? Trash2;
        return (
          <details key={g.key} className="group">
            <summary className="flex items-center gap-3 rounded-lg px-1 py-3 hover:bg-raised/60">
              <Icon className="size-4.5 shrink-0 text-accent" />
              <div className="min-w-0 flex-1"><div className="text-[13.5px] font-medium">{info?.title ?? g.label}</div><div className="text-[12.5px] text-muted">{info?.plain}</div></div>
              <div className="text-right text-[13px] font-medium">{groupSize(g)}{g.key !== "registry" && <div className="text-[11.5px] font-normal text-subtle">{plural(g.files, "archivo", "archivos")}</div>}</div>
              <ChevronDown className="size-4 shrink-0 text-subtle transition-transform group-open:rotate-180" />
            </summary>
            <div className="mb-3 rounded-lg bg-rail p-3">
              {g.samples.map((s, i) => <PathRow key={i} path={s.path} size={s.bytes > 0 ? fmtBytes(s.bytes) : ""} />)}
              {g.files > g.samples.length && <p className="pt-1 text-[12px] text-subtle">y {num(g.files - g.samples.length)} más en las mismas carpetas</p>}
            </div>
            {g.admin_limited_items?.length > 0 && <Notice>Sin permisos de administrador se omite: {g.admin_limited_items.join(", ")}.</Notice>}
          </details>
        );
      })}
    </div>
  );
}
const Notice = ({ children }: { children: ReactNode }) => <p className="mb-2.5 flex gap-2 px-1 text-[12.5px] text-warn"><TriangleAlert className="mt-px size-4 shrink-0" />{children}</p>;

function Ring({ score, spinning }: { score?: number; spinning: boolean }) {
  const length = 2 * Math.PI * 62;
  return (
    <div className="relative grid size-34 shrink-0 place-items-center">
      <svg viewBox="0 0 150 150" className={cn("absolute inset-0 -rotate-90", spinning && "animate-sweep")} aria-hidden>
        <circle cx="75" cy="75" r="62" fill="none" strokeWidth="9" className="stroke-raised" />
        <circle cx="75" cy="75" r="62" fill="none" strokeWidth="9" strokeLinecap="round" className="stroke-primary transition-[stroke-dashoffset] duration-700 ease-kit" strokeDasharray={length} strokeDashoffset={length * (1 - (spinning ? 25 : (score ?? 0)) / 100)} />
      </svg>
      {score !== undefined && !spinning
        ? <div className="text-center"><div className="font-display text-4xl font-semibold tabular-nums">{score}</div><div className="text-[11.5px] text-subtle">salud</div></div>
        : <Sparkles className="size-9 text-accent" strokeWidth={1.5} />}
    </div>
  );
}
