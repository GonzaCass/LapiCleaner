import { Eraser, FileX2, Flame, RefreshCw, Search, ShieldCheck, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import type { Service, Software, StartupItem, Tweak } from "../api";
import { act, HelpDot, useBusy } from "../context";
import { confirm, toast, toastError } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { num, plural } from "../kit/lib";
import { Button, Card, Empty, Field, Input, Loading, SettingRow, Switch, Table, Tabs, Tag } from "../kit/ui";

const SearchBox = ({ value, onChange }: { value: string; onChange: (v: string) => void }) => (
  <div className="relative w-64"><Search className="absolute top-2.5 left-3 size-4 text-subtle" /><Input className="pl-9" placeholder="Buscar" aria-label="Buscar" value={value} onChange={e => onChange(e.target.value)} /></div>
);
const has = (q: string, ...texts: string[]) => texts.some(t => t.toLowerCase().includes(q.toLowerCase()));

export function StartupView() {
  const { busy, run } = useBusy();
  const [tab, setTab] = useState<"startup" | "services">("startup");
  const [q, setQ] = useState("");
  const [items, setItems] = useState<StartupItem[] | null>(null);
  const [services, setServices] = useState<Service[] | null>(null);
  const loadItems = useCallback(async () => setItems(await invoke("StartupList")), []);
  const loadServices = useCallback(async () => setServices(await invoke("ServicesList")), []);
  useEffect(() => { loadItems().catch(toastError); }, [loadItems]);
  useEffect(() => { if (tab === "services" && !services) loadServices().catch(toastError); }, [tab, services, loadServices]);

  const toggle = (i: StartupItem) => run(i.id, async () => { await act("StartupToggle", { id: i.id, enable: !i.enabled }); await loadItems(); });
  const remove = (i: StartupItem) => run(i.id, async () => {
    if (!(await confirm({ title: `Quitar ${i.name}`, ok: "Quitar del inicio", danger: true, body: "Se borra la entrada de inicio. El programa sigue instalado. Si solo querés que no arranque solo, alcanza con apagarla." }))) return;
    await act("StartupDelete", { id: i.id }); await loadItems();
  });
  const control = (s: Service, action: "start" | "stop") => run(s.name, async () => {
    if (action === "stop" && !(await confirm({ title: `Detener ${s.display_name}`, ok: "Detener", danger: true, body: "Lo que dependa de este servicio puede dejar de andar hasta que lo vuelvas a iniciar." }))) return;
    await act("ServiceControl", { name: s.name, action }); await loadServices();
  });
  const shownItems = items?.filter(i => has(q, i.name, i.command));
  const shownServices = services?.filter(s => has(q, s.name, s.display_name)).slice(0, 150);
  return (
    <Card>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <Tabs value={tab} onChange={setTab} options={[{ value: "startup", label: "Programas al inicio" }, { value: "services", label: "Servicios" }]} />
        <SearchBox value={q} onChange={setQ} />
      </div>
      {tab === "startup" && (!shownItems ? <Loading /> : !shownItems.length ? <Empty>No hay programas para mostrar.</Empty> : (
        <Table head={["Programa", "Impacto", "Al inicio", ""]}>
          {shownItems.map(i => (
            <tr key={i.id}>
              <td className="max-w-md"><div className="font-medium">{i.name}</div><div className="truncate text-[12px] text-subtle" title={i.command}>{i.command}</div></td>
              <td><Tag tone={i.impact === "Alto" ? "bad" : i.impact === "Medio" ? "warn" : "ok"}>{i.impact}</Tag></td>
              <td><Switch label={`${i.name} al inicio`} checked={i.enabled} disabled={busy === i.id} onChange={() => toggle(i)} /></td>
              <td><Button size="icon" variant="ghost" aria-label={`Quitar ${i.name}`} title="Quitar" onClick={() => remove(i)}><Trash2 /></Button></td>
            </tr>
          ))}
        </Table>
      ))}
      {tab === "services" && (!shownServices ? <Loading /> : !shownServices.length ? <Empty>No hay servicios con ese nombre.</Empty> : (
        <Table head={["Servicio", "Estado", "Arranque", ""]}>
          {shownServices.map(s => {
            const running = s.status === "Running";
            return (
              <tr key={s.name}>
                <td><div className="font-medium">{s.display_name}</div><div className="text-[12px] text-subtle">{s.name}</div></td>
                <td><Tag tone={running ? "ok" : "neutral"}>{running ? "Activo" : s.status === "Stopped" ? "Detenido" : s.status}</Tag></td><td className="text-muted">{s.start_type}</td>
                <td>{running ? (s.is_protected ? <Tag>Protegido</Tag> : <Button size="sm" variant="dangerOutline" busy={busy === s.name} onClick={() => control(s, "stop")}>Detener</Button>) : <Button size="sm" busy={busy === s.name} onClick={() => control(s, "start")}>Iniciar</Button>}</td>
              </tr>
            );
          })}
        </Table>
      ))}
    </Card>
  );
}

export function UninstallerView() {
  const { busy, run } = useBusy();
  const [filter, setFilter] = useState<"all" | "win32" | "appx">("all");
  const [q, setQ] = useState("");
  const [list, setList] = useState<Software[] | null>(null);
  const load = useCallback(async () => { setList(null); setList(await invoke("SoftwareList")); }, []);
  useEffect(() => { load().catch(toastError); }, [load]);
  const shown = list?.filter(s => (filter === "all" || s.is_appx === (filter === "appx")) && has(q, s.name, s.publisher));
  const uninstall = (s: Software) => run(s.name + s.version, async () => {
    if (!(await confirm({ title: `Desinstalar ${s.name}`, ok: "Desinstalar", danger: true, body: s.is_appx ? "Se quita la app de tu usuario. La podés volver a instalar desde Microsoft Store." : "Se abre el desinstalador del propio programa." }))) return;
    await act("SoftwareUninstall", { uninstall_string: s.uninstall_string, is_appx: s.is_appx, package_name: s.package_name });
    if (s.is_appx) await load();
  });
  return (
    <Card>
      <div className="mb-3 flex flex-wrap items-center gap-3">
        <Tabs value={filter} onChange={setFilter} options={[{ value: "all", label: "Todos" }, { value: "win32", label: "Programas" }, { value: "appx", label: "Apps de la Store" }]} />
        <span className="mr-auto text-[12.5px] text-muted">{shown && plural(shown.length, "programa", "programas")}</span>
        <SearchBox value={q} onChange={setQ} />
        <Button variant="ghost" size="icon" aria-label="Actualizar" onClick={() => load().catch(toastError)}><RefreshCw /></Button>
      </div>
      {!shown ? <Loading>Buscando programas…</Loading> : !shown.length ? <Empty>No hay programas con ese nombre.</Empty> : (
        <Table head={["Programa", "Versión", "Tamaño", ""]}>
          {shown.map((s, i) => (
            <tr key={`${s.name}${s.version}${i}`}>
              <td><div className="flex items-center gap-2 font-medium">{s.name}{s.is_appx && <Tag tone="accent">Store</Tag>}</div><div className="text-[12px] text-subtle">{s.publisher}</div></td>
              <td className="text-muted">{s.version}</td><td className="whitespace-nowrap tabular-nums">{s.size_mb > 0 ? `${num(Math.round(s.size_mb))} MB` : "–"}</td>
              <td><Button size="sm" variant="dangerOutline" busy={busy === s.name + s.version} onClick={() => uninstall(s)}>Desinstalar</Button></td>
            </tr>
          ))}
        </Table>
      )}
    </Card>
  );
}

export function PrivacyView() {
  const { busy, run } = useBusy();
  const [tweaks, setTweaks] = useState<Tweak[] | null>(null);
  const [files, setFiles] = useState<string[]>([]);
  const [passes, setPasses] = useState(3);
  const [wipe, setWipe] = useState({ drive: "C", max: 1024 });
  const load = useCallback(async () => setTweaks(await invoke("PrivacyTweaksGet")), []);
  useEffect(() => { load().catch(toastError); }, [load]);
  const shred = () => run("shred", async () => {
    if (!(await confirm({ title: `Destruir ${plural(files.length, "archivo", "archivos")}`, ok: "Destruir para siempre", danger: true, body: <><p>No pasan por la papelera y no se pueden recuperar.</p><ul className="mt-2 max-h-48 overflow-y-auto break-all text-fg">{files.map(f => <li key={f}>{f}</li>)}</ul></> }))) return;
    const r = await invoke<{ shredded_files: number; errors: string[] }>("ShredFiles", { paths: files, passes });
    toast(r.errors.length ? `${plural(r.shredded_files, "archivo destruido", "archivos destruidos")}. ${r.errors[0]}` : `${plural(r.shredded_files, "archivo destruido", "archivos destruidos")}.`, r.errors.length ? "err" : "ok");
    setFiles([]);
  });
  return (
    <div className="grid items-start gap-4 lg:grid-cols-2">
      <Card title="Privacidad de Windows" icon={<ShieldCheck />}>
        {!tweaks ? <Loading /> : tweaks.map(t => (
          <SettingRow key={t.id} title={t.name} detail={t.description} tag={t.requires_admin && <Tag tone="warn">Admin</Tag>}>
            <Switch label={t.name} checked={t.enabled} disabled={busy === t.id} onChange={enable => run(t.id, async () => { try { await act("PrivacyTweakSet", { id: t.id, enable }); } finally { await load(); } })} />
          </SettingRow>
        ))}
      </Card>
      <div className="grid gap-4">
        <Card title="Trituradora de archivos" icon={<Flame />} action={<HelpDot topic="shredder" />}>
          <div className="flex flex-wrap gap-2">
            <Button icon={<FileX2 />} onClick={() => run("pick", async () => { const r = await invoke<{ paths: string[] }>("PickFiles", { target: "shred" }); if (r.paths.length) setFiles(r.paths); })}>Elegir archivos</Button>
            <select aria-label="Pasadas" className="h-9 rounded-lg border border-line-strong bg-rail px-2.5 text-[13.5px]" value={passes} onChange={e => setPasses(Number(e.target.value))}>
              <option value={1}>1 pasada</option><option value={3}>3 pasadas</option><option value={7}>7 pasadas</option>
            </select>
          </div>
          <div className="my-3 max-h-40 overflow-y-auto text-[12.5px] break-all text-muted">{files.length ? files.map(f => <div key={f}>{f}</div>) : "Todavía no elegiste archivos."}</div>
          <Button variant="danger" className="w-full" icon={<Flame />} disabled={!files.length} busy={busy === "shred"} onClick={shred}>Destruir para siempre</Button>
        </Card>
        <Card title="Limpiar espacio libre" icon={<Eraser />} action={<HelpDot topic="wipe_free" />}>
          <p className="mb-3 text-[13px] text-muted">Pisa el espacio libre para que no se pueda recuperar lo que ya borraste. No toca tus archivos.</p>
          <div className="mb-3.5 grid grid-cols-[72px_1fr] gap-3">
            <Field label="Unidad"><Input maxLength={1} value={wipe.drive} onChange={e => setWipe({ ...wipe, drive: e.target.value.toUpperCase() })} /></Field>
            <Field label="Límite (MB)"><Input type="number" min={64} max={16384} step={256} value={wipe.max} onChange={e => setWipe({ ...wipe, max: e.target.valueAsNumber || 0 })} /></Field>
          </div>
          <Button className="w-full" busy={busy === "wipe"} onClick={() => run("wipe", () => act("WipeFreeSpace", { drive: wipe.drive || "C", max_mb: wipe.max || 1024 }))}>Limpiar espacio libre</Button>
        </Card>
      </div>
    </div>
  );
}
