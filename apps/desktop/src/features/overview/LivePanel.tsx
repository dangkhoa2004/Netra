import { Card } from '../../components/ui/card'
import { EmptyState as Empty } from '../../components/ui/states'
import { useCollectorStatus, useLive } from '../../hooks/useCollector'
import { formatDuration, formatRate } from '../../lib/format'
import { t } from '../../lib/i18n'

export function LivePanel() {
  const status = useCollectorStatus()
  const running = status.data !== undefined && status.data.state !== 'not_running'
  const live = useLive(running)
  const fg = live.data?.foreground
  const apps = (live.data?.apps ?? []).filter((a) => !a.is_tunnel).slice(0, 5)
  const measuring = status.data?.capabilities?.network_bytes === 'active'

  return (
    <Card
      title={t('Live')}
      aside={
        running && (
          <span className="flex items-center gap-1.5 text-[12px] text-success">
            <span className="size-1.5 animate-pulse rounded-full bg-success" aria-hidden /> {t('updating')}
          </span>
        )
      }
    >
      {!running ? (
        <Empty>{t('Collector not running.')}</Empty>
      ) : (
        <div className="flex flex-col gap-3 text-[14px]">
          <div>
            <div className="text-[12px] text-fg-3">{t('Foreground')}</div>
            <div className="flex justify-between">
              <span>{fg?.display_name ?? '—'}</span>
              {fg?.session_started_at != null && live.data?.at != null && (
                <span className="text-fg-2">{formatDuration(live.data.at - fg.session_started_at)}</span>
              )}
            </div>
          </div>
          <div>
            <div className="mb-1 text-[12px] text-fg-3">{t('Traffic right now')}</div>
            {!measuring ? (
              <p className="text-fg-3">{t('Not measured (permission required).')}</p>
            ) : apps.length === 0 ? (
              <p className="text-fg-3">{t('No traffic in the last second.')}</p>
            ) : (
              <ul className="flex flex-col gap-1">
                {apps.map((a) => (
                  <li key={a.identity_key} className="flex justify-between gap-2">
                    <span className="truncate">{a.display_name}</span>
                    <span className="shrink-0 text-fg-2">
                      ↓ {formatRate(a.down_bps)} · ↑ {formatRate(a.up_bps)}
                    </span>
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
