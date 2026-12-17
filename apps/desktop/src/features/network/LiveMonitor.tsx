import { Card } from '../../components/ui/card'
import { EmptyState } from '../../components/ui/states'
import { useCollectorStatus, useLive } from '../../hooks/useCollector'
import { formatRate } from '../../lib/format'

/** Per-app rates over the last second, refreshed ~1 s from collector memory (no DB reads). */
export function LiveMonitor() {
  const status = useCollectorStatus()
  const running = status.data !== undefined && status.data.state !== 'not_running'
  const measuring = status.data?.capabilities?.network_bytes === 'active'
  const live = useLive(running && measuring)
  const apps = (live.data?.apps ?? []).filter((a) => !a.is_tunnel)
  const down = apps.reduce((s, a) => s + a.down_bps, 0)
  const up = apps.reduce((s, a) => s + a.up_bps, 0)
  const max = Math.max(1, ...apps.map((a) => a.down_bps + a.up_bps))

  return (
    <Card
      title="Live"
      aside={
        measuring && (
          <span className="flex items-center gap-1.5 text-[11px] text-success">
            <span className="size-1.5 animate-pulse rounded-full bg-success" aria-hidden /> 1 s
          </span>
        )
      }
    >
      {!running ? (
        <EmptyState>Collector not running.</EmptyState>
      ) : !measuring ? (
        <EmptyState>Live per-app traffic needs ETW permission (see Overview notice).</EmptyState>
      ) : (
        <>
          <div className="mb-3 flex gap-6 text-[13px]" aria-live="off">
            <span>
              <span className="text-fg-3">Down </span>
              {formatRate(down)}
            </span>
            <span>
              <span className="text-fg-3">Up </span>
              {formatRate(up)}
            </span>
          </div>
          {apps.length === 0 ? (
            <EmptyState icon={false}>No traffic in the last second.</EmptyState>
          ) : (
            <ul className="flex flex-col gap-2 text-[13px]">
              {apps.slice(0, 10).map((a) => (
                <li key={a.identity_key} className="flex flex-col gap-1">
                  <div className="flex justify-between gap-2">
                    <span className="truncate">{a.display_name}</span>
                    <span className="shrink-0 text-fg-2">
                      ↓ {formatRate(a.down_bps)} · ↑ {formatRate(a.up_bps)}
                    </span>
                  </div>
                  <div className="h-1 overflow-hidden rounded-full bg-elevated" aria-hidden>
                    <div
                      className="h-full bg-primary/70"
                      style={{ width: `${((a.down_bps + a.up_bps) / max) * 100}%` }}
                    />
                  </div>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </Card>
  )
}
