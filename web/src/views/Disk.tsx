import { ChartPie, Copy, File, Folder, FolderOpen, Star, Trash2 } from "lucide-react";
import { useState, type ReactNode } from "react";
import type { DiskReport, DupReport } from "../api";
import { openPath, useBusy } from "../context";
import { confirm, toast } from "../kit/feedback";
import { invoke } from "../kit/ipc";
import { fmtBytes, plural } from "../kit/lib";
import { Button, Card, Empty, Input, Progress } from "../kit/ui";

export function DiskView() {
  const { busy, run } = useBusy();
  const [path, setPath] = useState("C:\\Users");
  const [report, setReport] = useState<DiskReport | null>(null);
  const [dups, setDups] = useState<DupReport | null>(null);

  const recycle = (target: string) => run(target, async () => {
    if (!(await confirm({ title: "Mandar a la papelera", ok: "Mandar a la papelera", danger: true, body: <><span className="break-all text-fg">{target}</span><p className="mt-2">Lo podés recuperar desde la papelera.</p></> }))) return;
    const r = await invoke<{ deleted: number; errors: string[] }>("DeletePaths", { paths: [target], recycle: true });
    if (!r.deleted) throw new Error(r.errors[0] ?? "No se pudo borrar.");
    toast("Enviado a la papelera.");
    setReport(p => p && { ...p, top_files: p.top_files.filter(f => f.path !== target) });
    setDups(p => p && { ...p, groups: p.groups.map(g => ({ ...g, paths: g.paths.filter(x => x !== target) })).filter(g => g.paths.length > 1) });
  });
  const row = (item: { name: string; path: string; bytes: number }, max: number, icon: ReactNode, canDelete: boolean) => (
    <div key={item.path} className="py-2.5">
      <div className="mb-1.5 flex items-center gap-2 text-[13px] [&>svg]:size-4 [&>svg]:shrink-0 [&>svg]:text-subtle">
        {icon}<span className="min-w-0 flex-1 truncate" title={item.path}>{item.name}</span><strong className="font-medium tabular-nums">{fmtBytes(item.bytes)}</strong>
        <Button size="icon" variant="ghost" aria-label="Abrir ubicación" title="Abrir ubicación" onClick={() => openPath(item.path)}><FolderOpen /></Button>
        {canDelete && <Button size="icon" variant="ghost" aria-label="Mandar a la papelera" title="Mandar a la papelera" busy={busy === item.path} onClick={() => recycle(item.path)}><Trash2 /></Button>}
      </div>
      <Progress value={(item.bytes / max) * 100} />
    </div>
  );
  return (
    <div className="grid gap-4">
      <Card>
        <div className="flex flex-wrap gap-2">
          <div className="min-w-64 flex-1"><Input aria-label="Carpeta" value={path} onChange={e => setPath(e.target.value)} /></div>
          <Button icon={<Folder />} onClick={() => run("pick", async () => { const r = await invoke<{ path: string | null }>("PickFolder", { target: "disk" }); if (r.path) setPath(r.path); })}>Elegir</Button>
          <Button variant="primary" icon={<ChartPie />} busy={busy === "scan"} disabled={!!busy} onClick={() => run("scan", async () => setReport(await invoke("DiskAnalyze", { path: path.trim() })))}>Ver qué ocupa espacio</Button>
          <Button icon={<Copy />} busy={busy === "dup"} disabled={!!busy} onClick={() => run("dup", async () => setDups(await invoke("DuplicateScan", { path: path.trim(), min_size_kb: 100 })))}>Buscar duplicados</Button>
        </div>
      </Card>
      {!report && !dups && <Empty>Elegí una carpeta para ver qué archivos ocupan más o están repetidos.</Empty>}
      {report && <>
        <Card title="Por tipo de archivo" action={<span className="text-[13px] text-muted"><strong className="font-semibold text-fg">{fmtBytes(report.total_bytes)}</strong> en {plural(report.total_files, "archivo", "archivos")}</span>}>
          <div className="flex h-3.5 gap-0.5 overflow-hidden rounded-full">{report.categories.map(c => <div key={c.name} style={{ width: `${c.percent}%`, background: c.color }} title={`${c.name}: ${fmtBytes(c.bytes)}`} />)}</div>
          <div className="mt-3.5 flex flex-wrap gap-x-5 gap-y-2 text-[12.5px]">{report.categories.map(c => <span key={c.name} className="flex items-center gap-1.5"><i className="size-2.5 rounded-full" style={{ background: c.color }} />{c.name}<span className="text-muted">{fmtBytes(c.bytes)}</span></span>)}</div>
        </Card>
        <div className="grid items-start gap-4 lg:grid-cols-2">
          <Card title="Carpetas más pesadas">{!report.top_folders.length && <Empty>No hay carpetas adentro.</Empty>}{report.top_folders.map(f => row(f, report.top_folders[0].bytes || 1, <Folder />, false))}</Card>
          <Card title="Archivos más grandes">{report.top_files.map(f => row(f, report.top_files[0].bytes || 1, <File />, true))}</Card>
        </div>
      </>}
      {dups && (
        <Card title="Archivos duplicados" icon={<Copy />} action={dups.groups.length > 0 && <span className="text-[13px] text-muted">{plural(dups.group_count, "grupo", "grupos")}, <strong className="font-semibold text-fg">{fmtBytes(dups.total_wasted_bytes)}</strong> de más</span>}>
          {!dups.groups.length && <Empty>No hay duplicados de más de 100 KB.</Empty>}
          <div className="grid gap-3">
            {dups.groups.map(g => (
              <div key={g.hash} className="rounded-lg bg-rail p-3">
                <p className="mb-1.5 text-[12.5px] text-muted">{plural(g.paths.length, "copia", "copias")} de {fmtBytes(g.file_size)}</p>
                {g.paths.map((p, i) => (
                  <div key={p} className="flex items-center gap-2 py-0.5 text-[12.5px]">
                    {i ? <File className="size-3.5 shrink-0 text-subtle" /> : <Star className="size-3.5 shrink-0 text-accent" />}
                    <span className="selectable min-w-0 flex-1 break-all">{p}</span>
                    <Button size="icon" variant="ghost" aria-label="Abrir ubicación" onClick={() => openPath(p)}><FolderOpen /></Button>
                    {i > 0 && <Button size="icon" variant="ghost" aria-label="Mandar a la papelera" busy={busy === p} onClick={() => recycle(p)}><Trash2 /></Button>}
                  </div>
                ))}
              </div>
            ))}
          </div>
        </Card>
      )}
    </div>
  );
}
