import { Archive, FolderOpen, RefreshCw, ScanSearch, ShieldCheck, Undo2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import type { RegBackup, RegIssue } from "../api";
import { act, openPath, useBusy } from "../context";
import { confirm, toast, toastError } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { fmtBytes, num, plural } from "../kit/lib";
import { Button, Card, Empty, Table, Tag } from "../kit/ui";

const CATS: Record<string, string> = { MissingSharedDlls: "DLL compartidas", ApplicationPaths: "Rutas de apps", MUICache: "Caché MUI", RunAtStartup: "Inicio roto", Fonts: "Fuentes", FirewallRules: "Firewall", ObsoleteSoftware: "Programas viejos", SoundEvents: "Sonidos" };

export function RegistryView() {
  const { busy, run } = useBusy();
  const [cats, setCats] = useState(() => new Set(Object.keys(CATS)));
  const [issues, setIssues] = useState<RegIssue[] | null>(null);
  const [selected, setSelected] = useState(new Set<string>());
  const [backups, setBackups] = useState<RegBackup[]>([]);
  const loadBackups = useCallback(() => { invoke<RegBackup[]>("RegistryListBackups").then(setBackups).catch(toastError); }, []);
  useEffect(loadBackups, [loadBackups]);

  const toggle = (set: Set<string>, id: string) => { const next = new Set(set); if (!next.delete(id)) next.add(id); return next; };
  const scan = async () => {
    const list = await invoke<RegIssue[]>("RegistryScan", { categories: [...cats] });
    setIssues(list); setSelected(new Set(list.map(i => i.id)));
  };
  const fix = () => run("fix", async () => {
    if (!(await confirm({ title: "Reparar el registro", ok: "Reparar", body: `Se van a quitar ${plural(selected.size, "entrada", "entradas")}. Antes se guarda una copia .reg que podés restaurar desde esta pantalla.` }))) return;
    const r = await invoke<{ fixed_count: number; failed_count: number }>("RegistryFix", { issue_ids: [...selected] });
    toast(`${plural(r.fixed_count, "entrada reparada", "entradas reparadas")}${r.failed_count ? `, ${num(r.failed_count)} fallaron` : ""}.`, r.failed_count ? "err" : "ok");
    loadBackups(); await scan();
  });
  const restore = (b: RegBackup) => run(b.path, async () => {
    if (await confirm({ title: "Restaurar copia", ok: "Restaurar", body: `Se vuelven a cargar en el registro las entradas guardadas en ${b.filename}.` })) await act("RegistryRestoreBackup", { path: b.path });
  });

  return (
    <div className="grid gap-4">
      <Card title="Qué buscar" icon={<ScanSearch />} action={<Button variant="primary" busy={busy === "scan"} disabled={!cats.size || !!busy} onClick={() => run("scan", scan)}>Buscar</Button>}>
        <div className="flex flex-wrap gap-x-5 gap-y-2.5">
          {Object.entries(CATS).map(([id, label]) => <label key={id} className="flex cursor-pointer items-center gap-2 text-[13px]"><input type="checkbox" className="size-4" checked={cats.has(id)} onChange={() => setCats(toggle(cats, id))} />{label}</label>)}
        </div>
      </Card>
      <Card
        title={issues ? plural(issues.length, "entrada encontrada", "entradas encontradas") : "Entradas del registro"}
        action={!!issues?.length && <Button variant="primary" icon={<ShieldCheck />} busy={busy === "fix"} disabled={!selected.size || !!busy} onClick={fix}>Reparar {num(selected.size)} con copia</Button>}
      >
        {!issues ? <Empty>Tocá Buscar para analizar el registro.</Empty> : !issues.length ? <Empty>El registro está en orden.</Empty> : (
          <Table head={[<input key="all" type="checkbox" aria-label="Marcar todas" className="size-4" checked={selected.size === issues.length} onChange={e => setSelected(new Set(e.target.checked ? issues.map(i => i.id) : []))} />, "Tipo", "Clave", "Motivo"]}>
            {issues.map(i => (
              <tr key={i.id}>
                <td className="w-9"><input type="checkbox" aria-label={i.key_path} className="size-4" checked={selected.has(i.id)} onChange={() => setSelected(toggle(selected, i.id))} /></td>
                <td><Tag tone="accent">{CATS[i.category] ?? i.category}</Tag></td>
                <td className="selectable font-mono text-[11.5px] break-all">{i.hive}\{i.key_path}{i.value_name && ` → ${i.value_name}`}<div className="text-subtle">{i.data_preview}</div></td>
                <td className="!text-left text-muted">{i.reason}</td>
              </tr>
            ))}
          </Table>
        )}
      </Card>
      <Card title="Copias de seguridad" icon={<Archive />} action={<Button variant="ghost" size="icon" aria-label="Actualizar" onClick={loadBackups}><RefreshCw /></Button>}>
        {!backups.length && <Empty>Todavía no hay copias. Se crean solas al reparar.</Empty>}
        <div className="divide-y">
          {backups.map(b => (
            <div key={b.path} className="flex items-center justify-between gap-3 py-2.5">
              <div className="min-w-0"><div className="truncate text-[13px] font-medium">{b.filename}</div><div className="text-[12px] text-muted">{b.modified} · {fmtBytes(b.size_bytes)}</div></div>
              <div className="flex gap-1.5"><Button size="sm" icon={<FolderOpen />} onClick={() => openPath(b.path)}>Abrir</Button><Button size="sm" icon={<Undo2 />} busy={busy === b.path} onClick={() => restore(b)}>Restaurar</Button></div>
            </div>
          ))}
        </div>
      </Card>
    </div>
  );
}
