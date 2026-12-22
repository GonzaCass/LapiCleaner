import { BatteryCharging, Clock, Cpu, Disc3, HardDrive, MemoryStick, Moon, RefreshCw, Rocket, Save, SquareTerminal, Wrench, type LucideIcon } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";
import type { DefragDrive, Paging, PowerPlan, Process } from "../api";
import { act, HelpDot, useApp, useBusy } from "../context";
import { confirm, toast, toastError } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { fmtBytes, num, plural } from "../kit/lib";
import { Button, Card, Empty, Field, Input, Loading, Progress, SettingRow, Switch, Table, Tag } from "../kit/ui";

function uptime(sec: number) {
  const d = Math.floor(sec / 86400), h = Math.floor((sec % 86400) / 3600), m = Math.floor((sec % 3600) / 60);
  return d > 0 ? `${d} d ${h} h` : `${h} h ${m} min`;
}
const Stat = ({ icon: Icon, label, value, detail, children }: { icon: LucideIcon; label: string; value: ReactNode; detail?: ReactNode; children?: ReactNode }) => (
  <Card>
    <div className="flex items-center gap-2 text-[12.5px] text-muted"><Icon className="size-4 text-accent" />{label}</div>
    <div className="mt-1.5 text-xl font-semibold tabular-nums">{value}</div>
    {detail && <div className="mt-0.5 text-[12.5px] text-muted">{detail}</div>}
    {children}
  </Card>
);
const Console = ({ children }: { children: ReactNode }) => <pre className="selectable max-h-80 overflow-auto rounded-lg bg-rail p-3.5 font-mono text-[12px] leading-relaxed whitespace-pre-wrap text-muted">{children}</pre>;

function useFreeRam(after?: () => void) {
  const { refresh } = useApp();
  const { busy, run } = useBusy();
  const [freed, setFreed] = useState<number | null>(null);
  const free = () => run("ram", async () => {
    const r = await invoke<{ freed_mb: number; processes_trimmed: number }>("OptimizeRam");
    setFreed(r.freed_mb);
    toast(`${num(Math.round(r.freed_mb))} MB liberados en ${plural(r.processes_trimmed, "proceso", "procesos")}.`);
    refresh(); after?.();
  });
  return { free, freed, busy: busy === "ram" };
}

export function StatusView() {
  const { overview: o, refresh } = useApp();
  const ram = useFreeRam();
  if (!o) return <Loading />;
  return (
    <div className="grid gap-4">
      <div className="grid gap-4 md:grid-cols-3">
        <Stat icon={MemoryStick} label="Memoria en uso" value={fmtBytes(o.used_memory_bytes)} detail={`de ${fmtBytes(o.total_memory_bytes)}`}><Button size="sm" className="mt-3" busy={ram.busy} icon={<Rocket />} onClick={ram.free}>Liberar memoria</Button></Stat>
        <Stat icon={Cpu} label="Procesador" value={`${o.cpu_usage_percent.toFixed(0)}%`} detail={`${o.cpu_brand}, ${o.cpu_cores} hilos`} />
        <Stat icon={Clock} label="Encendida hace" value={uptime(o.uptime_seconds)} detail={`${o.hostname}, ${o.os_name}`} />
      </div>
      <Card title="Unidades" icon={<HardDrive />} action={<Button variant="ghost" size="icon" aria-label="Actualizar" onClick={refresh}><RefreshCw /></Button>}>
        <div className="grid gap-4">
          {o.drives.map(d => (
            <div key={d.mount_point}>
              <div className="mb-1.5 flex justify-between gap-3 text-[13px]">
                <span className="flex items-center gap-2 font-medium">{d.mount_point} {d.name}<Tag>{d.file_system}</Tag></span>
                <span className="text-muted">{fmtBytes(d.available_bytes)} libres de {fmtBytes(d.total_bytes)}</span>
              </div>
              <Progress value={d.usage_percent} tone={d.usage_percent > 92 ? "bad" : d.usage_percent > 85 ? "warn" : "primary"} />
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}

const UTILS = [["flush_dns", "Vaciar DNS"], ["winsock_reset", "Reparar Winsock"], ["dism_check", "Revisar Windows"], ["dism_component_cleanup", "Limpiar WinSxS"], ["winget_list", "Ver apps sin actualizar"]];

export function OptimizerView() {
  const { busy, run } = useBusy();
  const [plans, setPlans] = useState<PowerPlan[]>([]);
  const [procs, setProcs] = useState<Process[] | null>(null);
  const [output, setOutput] = useState<string | null>(null);
  const loadProcs = useCallback(() => { invoke<Process[]>("ProcessList").then(setProcs).catch(toastError); }, []);
  const loadPlans = useCallback(() => { invoke<PowerPlan[]>("PowerPlansList").then(setPlans).catch(toastError); }, []);
  useEffect(() => { loadProcs(); loadPlans(); }, [loadProcs, loadPlans]);
  const ram = useFreeRam(loadProcs);
  const setPlan = (guid: string) => run(guid, async () => { await act("PowerPlanSet", { guid }); loadPlans(); });
  const util = (action: string) => run(action, async () => {
    setOutput("Ejecutando…");
    try { setOutput((await invoke<{ output: string }>("RunSystemUtility", { action })).output); }
    catch (e) { setOutput(String(e instanceof Error ? e.message : e)); throw new Error("No se pudo completar. Puede hacer falta abrirlo como administrador."); }
  });
  const kill = (p: Process) => run(`k${p.pid}`, async () => {
    if (!(await confirm({ title: `Cerrar ${p.name}`, ok: "Cerrar proceso", danger: true, body: "Se cierra a la fuerza y se pierde lo que no hayas guardado en ese programa." }))) return;
    await act("ProcessKill", { pid: p.pid }); loadProcs();
  });
  return (
    <div className="grid gap-4">
      <div className="grid gap-4 lg:grid-cols-3">
        <Card title="Memoria" icon={<MemoryStick />} action={<HelpDot topic="card_ram_optimize" />}>
          <p className="mb-3 text-[13px] text-muted">{ram.freed === null ? "Devuelve a Windows la memoria que los programas abiertos no están usando." : `Se liberaron ${num(Math.round(ram.freed))} MB.`}</p>
          <Button variant="primary" className="w-full" busy={ram.busy} icon={<Rocket />} onClick={ram.free}>Liberar memoria</Button>
        </Card>
        <Card title="Energía" icon={<BatteryCharging />} action={<HelpDot topic="power_plans" />}>
          <div className="grid gap-1.5">
            {plans.map(p => <Button key={p.guid} size="sm" busy={busy === p.guid} className={p.active ? "justify-between border-primary/45 bg-primary/12" : "justify-between"} onClick={() => !p.active && setPlan(p.guid)}>{p.name}<span className="text-muted">{p.active ? "Activo" : "Activar"}</span></Button>)}
            <Button size="sm" variant="ghost" busy={busy === "ultimate_create"} onClick={() => setPlan("ultimate_create")}>Agregar Máximo rendimiento</Button>
          </div>
        </Card>
        <Card title="Mantenimiento" icon={<Wrench />} action={<HelpDot topic="sys_utils" />}>
          <div className="flex flex-wrap gap-1.5">{UTILS.map(([id, label]) => <Button key={id} size="sm" busy={busy === id} disabled={!!busy} onClick={() => util(id)}>{label}</Button>)}</div>
        </Card>
      </div>
      {output !== null && <Card title="Resultado" icon={<SquareTerminal />} action={<Button size="sm" variant="ghost" onClick={() => setOutput(null)}>Cerrar</Button>}><Console>{output}</Console></Card>}
      <Card title="Procesos que más memoria usan" action={<Button variant="ghost" size="icon" aria-label="Actualizar" onClick={loadProcs}><RefreshCw /></Button>}>
        {!procs ? <Loading /> : (
          <Table head={["Proceso", "PID", "Memoria", "CPU", ""]}>
            {procs.map(p => (
              <tr key={p.pid}>
                <td className="font-medium">{p.name}</td><td className="tabular-nums text-muted">{p.pid}</td><td className="tabular-nums">{num(Math.round(p.memory_mb))} MB</td><td className="tabular-nums">{p.cpu_percent.toFixed(1)}%</td>
                <td>{p.is_protected ? <Tag>Protegido</Tag> : <Button size="sm" variant="dangerOutline" busy={busy === `k${p.pid}`} onClick={() => kill(p)}>Cerrar</Button>}</td>
              </tr>
            ))}
          </Table>
        )}
      </Card>
    </div>
  );
}

export function PagingView() {
  const { refresh } = useApp();
  const { busy, run } = useBusy();
  const [s, setStatus] = useState<Paging | null>(null);
  const [form, setForm] = useState({ auto: true, drive: "C", min: 4096, max: 16384 });
  const load = useCallback(async () => {
    const next = await invoke<Paging>("PagingGetStatus");
    setStatus(next); setForm(f => ({ ...f, auto: next.auto_managed }));
  }, []);
  useEffect(() => { load().catch(toastError); }, [load]);
  if (!s) return <Loading />;
  const sum = (k: "allocated_mb" | "current_usage_mb" | "peak_usage_mb") => s.active_pagefiles.reduce((a, p) => a + p[k], 0);
  const set = (cmd: string) => (enable: boolean) => run(cmd, async () => { try { await act(cmd, { enable }); } finally { await load(); refresh(); } });
  const save = () => run("save", async () => { await act("PagingSetConfig", { auto_managed: form.auto, drive: form.drive || "C", initial_mb: form.min || 4096, max_mb: form.max || 16384 }); await load(); });
  return (
    <div className="grid gap-4">
      <div className="grid gap-4 md:grid-cols-3">
        <Stat icon={MemoryStick} label="Memoria física" value={`${(s.physical_ram_mb / 1024).toFixed(1)} GB`} detail={`Recomendado: ${num(s.recommended_min_mb)} a ${num(s.recommended_max_mb)} MB`} />
        <Stat icon={HardDrive} label="Archivo de paginación" value={sum("allocated_mb") ? `${num(sum("allocated_mb"))} MB` : "Inactivo"} detail={`En uso ${num(sum("current_usage_mb"))} MB, pico ${num(sum("peak_usage_mb"))} MB`} />
        <Stat icon={Moon} label="Hibernación" value={s.hibernation_enabled ? `${(s.hiberfil_size_mb / 1024).toFixed(1)} GB` : "Apagada"} detail={`swapfile.sys: ${num(s.swapfile_size_mb)} MB`} />
      </div>
      <div className="grid items-start gap-4 lg:grid-cols-2">
        <Card title="Memoria virtual" action={<Tag tone="accent">{s.auto_managed ? "Automática" : "Manual"}</Tag>}>
          <SettingRow title="Que la maneje Windows" detail="Es lo recomendado para la mayoría."><Switch label="Que la maneje Windows" checked={form.auto} onChange={auto => setForm({ ...form, auto })} /></SettingRow>
          <div className="mt-3.5 grid grid-cols-[72px_1fr_1fr] gap-3">
            <Field label="Unidad"><Input maxLength={1} disabled={form.auto} value={form.drive} onChange={e => setForm({ ...form, drive: e.target.value.toUpperCase() })} /></Field>
            <Field label="Mínimo (MB)"><Input type="number" min={256} step={512} disabled={form.auto} value={form.min} onChange={e => setForm({ ...form, min: e.target.valueAsNumber || 0 })} /></Field>
            <Field label="Máximo (MB)"><Input type="number" min={512} step={512} disabled={form.auto} value={form.max} onChange={e => setForm({ ...form, max: e.target.valueAsNumber || 0 })} /></Field>
          </div>
          <div className="mt-4 flex gap-2">
            <Button variant="primary" icon={<Save />} busy={busy === "save"} onClick={save}>Guardar</Button>
            <Button onClick={() => setForm({ ...form, auto: false, min: s.recommended_min_mb, max: s.recommended_max_mb })}>Usar lo recomendado</Button>
          </div>
          <p className="mt-3 text-[12.5px] text-muted">Los cambios se aplican al reiniciar Windows.</p>
        </Card>
        <Card title="Otras opciones">
          <SettingRow title="Hibernación" detail="Apagarla libera varios GB en C:."><Switch label="Hibernación" disabled={!!busy} checked={s.hibernation_enabled} onChange={set("HibernationSet")} /></SettingRow>
          <SettingRow title="Compresión de memoria" detail="Comprime lo que no se usa para que entre más en la RAM."><Switch label="Compresión de memoria" disabled={!!busy} checked={s.memory_compression_enabled ?? false} onChange={set("MemoryCompressionSet")} /></SettingRow>
          <SettingRow title="Borrar el archivo al apagar" detail="Más privacidad, pero la PC tarda más en apagarse."><Switch label="Borrar el archivo al apagar" disabled={!!busy} checked={s.clear_pagefile_at_shutdown} onChange={set("PagingSetClearOnShutdown")} /></SettingRow>
        </Card>
      </div>
    </div>
  );
}

export function DefragView() {
  const { busy, run } = useBusy();
  const [drives, setDrives] = useState<DefragDrive[] | null>(null);
  const [output, setOutput] = useState("Elegí qué hacer con una unidad y el resultado aparece acá.");
  const load = useCallback(() => { invoke<DefragDrive[]>("DefragListDrives").then(setDrives).catch(toastError); }, []);
  useEffect(load, [load]);
  const go = (drive: string, mode: string) => run(drive + mode, async () => {
    setOutput(`Trabajando en ${drive}:. Puede tardar unos minutos.`);
    const r = await invoke<{ output: string; success: boolean; drive: string }>("DefragRun", { drive, mode });
    setOutput(r.output);
    toast(r.success ? `Unidad ${r.drive} lista.` : `No se pudo con ${r.drive}. Puede hacer falta ser administrador.`, r.success ? "ok" : "err");
  });
  if (!drives) return <Loading />;
  return (
    <div className="grid gap-4">
      {!drives.length && <Empty>No se encontraron unidades.</Empty>}
      <div className="grid grid-cols-[repeat(auto-fill,minmax(320px,1fr))] gap-4">
        {drives.map(d => {
          const ssd = d.media_type.includes("SSD");
          return (
            <Card key={d.letter} title={`${d.letter}: ${d.label}`} icon={<Disc3 />} action={<Tag tone={ssd ? "accent" : "warn"}>{d.media_type}</Tag>}>
              <Progress value={d.total_gb > 0 ? ((d.total_gb - d.free_gb) / d.total_gb) * 100 : 0} />
              <p className="mt-2 text-[12.5px] text-muted">{num(d.free_gb)} GB libres de {num(d.total_gb)} GB, {d.file_system}</p>
              <div className="mt-3.5 flex flex-wrap gap-1.5">
                {[["optimize", "Optimizar"], ["analyze", "Analizar"], ssd ? ["trim", "TRIM"] : ["defrag", "Desfragmentar"]].map(([mode, label], i) => <Button key={mode} size="sm" variant={i ? "outline" : "primary"} busy={busy === d.letter + mode} disabled={!!busy} onClick={() => go(d.letter, mode)}>{label}</Button>)}
              </div>
            </Card>
          );
        })}
      </div>
      <Card title="Resultado" icon={<SquareTerminal />} action={<Button variant="ghost" size="icon" aria-label="Actualizar unidades" onClick={load}><RefreshCw /></Button>}><Console>{output}</Console></Card>
    </div>
  );
}
