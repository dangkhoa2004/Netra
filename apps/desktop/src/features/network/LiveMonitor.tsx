import { ArrowDown, ArrowUp, Network, ShieldCheck } from 'lucide-react'
import { Card } from '../../components/ui/card'
import { EmptyState } from '../../components/ui/states'
import { useCollectorStatus, useLive } from '../../hooks/useCollector'
import { formatRate } from '../../lib/format'
import { t } from '../../lib/i18n'

/**
 * Live rates, ~1 s from collector memory (no DB reads).
 * Adapter speeds need no permission; per-app speeds need ETW permission.
 */
export function LiveMonitor() {
  const status = useCollectorStatus()
  const running = status.data !== undefined && status.data.state !== 'not_running'
  const measuring = status.data?.capabilities?.network_bytes === 'active'
  const live = useLive(running)
  const ifaces = live.data?.interfaces ?? []
  const apps = (live.data?.apps ?? []).filter((a) => !a.is_tunnel)
  const max = Math.max(1, ...apps.map((a) => a.down_bps + a.up_bps))

  return (
    <Card
      title={t('Live')}
      aside={
        running && (
          <span className="flex items-center gap-1.5 text-[12px] text-success">
            <span className="size-1.5 animate-pulse rounded-full bg-success" aria-hidden /> 1 s
          </span>
        )
      }
    >
      {!running ? (
        <EmptyState>{t('Collector not running.')}</EmptyState>
      ) : (
        <div className="flex flex-col gap-4">
          <ul className="flex flex-col gap-2">
            {ifaces.length === 0 && (
              <li className="text-[14px] text-fg-3">{t('No traffic in the last second.')}</li>
            )}
            {ifaces.map((i) => {
              const Icon = i.kind === 'vpn' ? ShieldCheck : Network
              return (
                <li key={i.key} className="rounded-lg border border-border bg-surface px-3 py-2">
                  <div className="flex items-center gap-2 text-[13px] text-fg-2">
                    <Icon size={15} aria-hidden />
                    <span className="truncate">{i.name}</span>
                    <span className="ml-auto text-[12px] text-fg-3">
                      {i.kind === 'vpn' ? t('VPN network') : t('Default network')}
                    </span>
                  </div>
                  <div className="mt-1 flex gap-5 text-[16px] font-semibold">
                    <span className="flex items-center gap-1">
                      <ArrowDown size={15} className="text-primary" aria-label={t('Download')} />
                      {formatRate(i.down_bps)}
                    </span>
                    <span className="flex items-center gap-1 text-fg-2">
                      <ArrowUp size={15} className="text-secondary" aria-label={t('Upload')} />
                      {formatRate(i.up_bps)}
                    </span>
                  </div>
                </li>
              )
            })}
          </ul>
          {ifaces.some((i) => i.kind === 'vpn') && (
            <p className="text-[12px] text-fg-3">
              {t(
                'VPN traffic also passes through the default network (encrypted), so the two are shown side by side, not added up.',
              )}
            </p>
          )}
          <div>
            <div className="mb-1 text-[12px] text-fg-3">{t('By application')}</div>
            {!measuring ? (
              <p className="text-[13px] text-fg-3">
                {t('Per-app speeds appear once network permission is granted.')}
              </p>
            ) : apps.length === 0 ? (
              <p className="text-[13px] text-fg-3">{t('No traffic in the last second.')}</p>
            ) : (
              <ul className="flex flex-col gap-2 text-[14px]">
                {apps.slice(0, 8).map((a) => (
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
          </div>
        </div>
      )}
    </Card>
  )
}
