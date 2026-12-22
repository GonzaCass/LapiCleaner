import { Eraser, ListTree, Lock, ScanSearch, TriangleAlert } from "lucide-react";
import { useEffect, useState } from "react";
import type { Rule, RuleStat } from "../api";
import { PathRow, useApp, useBusy } from "../context";
import { confirm, toast, toastError } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { cn, fmtBytes, num, plural } from "../kit/lib";
import { Button, Empty, Loading, Modal, Tabs, Tag } from "../kit/ui";

type Scan = { total_files: number; total_bytes: number; duration_ms: number; results: RuleStat[] };
type Clean = { total_deleted_files: number; total_freed_bytes: number; skipped_locked: number; duration_ms: number };
const CATS = [["all", "Todas"], ["windows", "Windows"], ["updates", "Actualizaciones"], ["browsers", "Navegadores"], ["work", "Trabajo"], ["apps", "Apps y juegos"], ["dev", "Desarrollo"]].map(([value, label]) => ({ value, label }));

export function CleanerView() {
  const { isAdmin, refresh } = useApp();
  const { busy, run } = useBusy();
  const [rules, setRules] = useState<Rule[] | null>(null);
  const [selected, setSelected] = useState(new Set<string>());
  const [stats, setStats] = useState(new Map<string, RuleStat>());
  const [cat, setCat] = useState("all");
  const [summary, setSummary] = useState<{ title: string; detail: string; bytes: number } | null>(null);
  const [detail, setDetail] = useState<RuleStat | null>(null);

  const pick = (list: Rule[], test: (r: Rule) => boolean) => setSelected(new Set(list.filter(test).map(r => r.id)));
  useEffect(() => { invoke<Rule[]>("GetCleanerRules").then(list => { setRules(list); pick(list, r => r.default_enabled); }).catch(toastError); }, []);
  if (!rules) return <Loading />;

  const ids = [...selected];
  const scan = async () => {
    const r = await invoke<Scan>("CleanerScan", { rule_ids: ids });
    setStats(new Map(r.results.map(x => [x.id, x])));
    setSummary({ title: plural(r.total_files, "elemento encontrado", "elementos encontrados"), detail: "Tocá «Ver qué borra» en cada tarjeta para ver los archivos.", bytes: r.total_bytes });
    return r;
  };
  const clean = () => run("clean", async () => {
    const found = await scan();
    const names = rules.filter(r => selected.has(r.id)).map(r => r.name);
    const ok = await confirm({
      title: `Limpiar ${fmtBytes(found.total_bytes)}`, ok: "Sí, limpiar",
      body: <><p>Se van a borrar {plural(found.total_files, "elemento", "elementos")} de {plural(names.length, "categoría", "categorías")}:</p><p className="mt-2 max-h-48 overflow-y-auto text-fg">{names.join(", ")}.</p><p className="mt-2">Estos archivos no pasan por la papelera.</p></>,
    });
    if (!ok) return;
    const r = await invoke<Clean>("CleanerClean", { rule_ids: ids });
    setStats(new Map());
    setSummary({ title: "Limpieza terminada", detail: `${plural(r.total_deleted_files, "archivo borrado", "archivos borrados")}, ${num(r.skipped_locked)} en uso.`, bytes: r.total_freed_bytes });
    toast(`Liberaste ${fmtBytes(r.total_freed_bytes)}.`); refresh();
  });
  const toggle = (id: string) => setSelected(prev => { const next = new Set(prev); if (!next.delete(id)) next.add(id); return next; });
  const shown = rules.filter(r => cat === "all" || r.category === cat);

  return (
    <div className="grid gap-4">
      <Tabs value={cat} onChange={setCat} options={CATS} />
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" onClick={() => pick(rules, r => r.default_enabled)}>Selección segura</Button>
        <Button size="sm" onClick={() => setSelected(new Set())}>Ninguna</Button>
        <span className="mr-auto text-[12.5px] text-muted">{num(ids.length)} de {num(rules.length)} marcadas</span>
        <Button icon={<ScanSearch />} busy={busy === "scan"} disabled={!ids.length || !!busy} onClick={() => run("scan", scan)}>Analizar</Button>
        <Button variant="primary" icon={<Eraser />} busy={busy === "clean"} disabled={!ids.length || !!busy} onClick={clean}>Limpiar marcadas</Button>
      </div>
      {summary && (
        <div className="flex items-center justify-between gap-4 rounded-xl border border-primary/35 bg-primary/8 px-4.5 py-3.5">
          <div><strong className="font-semibold">{summary.title}</strong><p className="text-[12.5px] text-muted">{summary.detail}</p></div>
          <strong className="text-2xl font-semibold text-accent">{fmtBytes(summary.bytes)}</strong>
        </div>
      )}
      <div className="grid grid-cols-[repeat(auto-fill,minmax(310px,1fr))] gap-3">
        {shown.map(r => {
          const on = selected.has(r.id);
          const stat = stats.get(r.id);
          return (
            <div key={r.id} className={cn("flex gap-3 rounded-xl border bg-surface p-3.5 transition-colors", on && "border-primary/45")}>
              <input id={r.id} type="checkbox" className="mt-0.5 size-4 shrink-0" checked={on} onChange={() => toggle(r.id)} />
              <div className="min-w-0 flex-1">
                <label htmlFor={r.id} className="cursor-pointer text-[13.5px] font-medium">{r.name}</label>
                <p className="mt-0.5 text-[12.5px] leading-snug text-muted">{r.description}</p>
                {r.warning && <p className="mt-1.5 flex gap-1.5 text-[12px] text-warn"><TriangleAlert className="mt-px size-3.5 shrink-0" />{r.warning}</p>}
                {!!stat?.running_processes.length && <p className="mt-1.5 flex gap-1.5 text-[12px] text-warn"><TriangleAlert className="mt-px size-3.5 shrink-0" />Abierto: {stat.running_processes.join(", ")}</p>}
                <div className="mt-2 flex flex-wrap items-center gap-1.5 empty:hidden">
                  {r.requires_admin && !isAdmin && <Tag tone="warn"><Lock />Parcial sin admin</Tag>}
                  {stat && <Tag tone={stat.files_found ? "accent" : "neutral"}>{fmtBytes(stat.bytes_found)} · {plural(stat.files_found, "archivo", "archivos")}</Tag>}
                  {!!stat?.sample_items.length && <Button size="sm" variant="ghost" icon={<ListTree />} onClick={() => setDetail(stat)}>Ver qué borra</Button>}
                </div>
              </div>
            </div>
          );
        })}
      </div>
      {!shown.length && <Empty>No hay reglas en esta categoría.</Empty>}
      <Modal wide open={!!detail} onClose={() => setDetail(null)} title={detail?.name}>
        <p className="mb-3 text-[13px] text-muted">{plural(detail?.files_found ?? 0, "elemento", "elementos")}, {fmtBytes(detail?.bytes_found)}{detail?.target_locations.length ? `. En ${detail.target_locations.join(", ")}` : ""}</p>
        <div className="rounded-lg bg-rail p-3">{detail?.sample_items.map((s, i) => <PathRow key={i} path={s.path} size={s.bytes > 0 ? fmtBytes(s.bytes) : ""} />)}</div>
      </Modal>
    </div>
  );
}
