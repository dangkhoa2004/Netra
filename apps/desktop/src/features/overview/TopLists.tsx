import { Card } from '../../components/ui/card'
import { EmptyState as Empty } from '../../components/ui/states'
import { formatBytes, formatDuration } from '../../lib/format'
import type { CollectorStatus, Overview } from '../../lib/ipc'
import { t } from '../../lib/i18n'

function Bar({ fraction }: { fraction: number }) {
  return (
    <div className="h-1 w-full overflow-hidden rounded-full bg-elevated" aria-hidden>
      <div
        className="h-full rounded-full bg-primary/70"
        style={{ width: `${Math.max(2, fraction * 100)}%` }}
      />
    </div>
  )
}

export function TopApps({ apps }: { apps: Overview['apps'] }) {
  const top = apps.slice(0, 7)
  const max = top[0]?.active_ms ?? 1
  return (
    <Card title={t('Most used apps')}>
      {top.length === 0 ? (
        <Empty>{t('No foreground activity in this period.')}</Empty>
      ) : (
        <ol className="flex flex-col gap-2.5">
          {top.map((a) => (
            <li key={a.application_id} className="flex flex-col gap-1">
              <div className="flex justify-between text-[14px]">
                <span className="truncate">{a.display_name}</span>
                <span className="text-fg-2">{formatDuration(a.active_ms)}</span>
              </div>
              <Bar fraction={a.active_ms / max} />
            </li>
          ))}
        </ol>
      )}
    </Card>
  )
}

type Capability = NonNullable<CollectorStatus['capabilities']>['network_bytes'] | undefined

export function TopNetworkApps({
  apps,
  capability,
}: {
  apps: Overview['network_apps']
  capability: Capability
}) {
  const rows = apps.filter((a) => !a.is_tunnel).slice(0, 7)
  const tunnel = apps.find((a) => a.is_tunnel)
  return (
    <Card title={t('Network usage by app')}>
      {rows.length === 0 ? (
        <Empty>
          {capability === 'active' || capability === undefined
            ? t('No traffic recorded in this period.')
            : t('Per-app traffic is not being measured (permission required).')}
        </Empty>
      ) : (
        <table className="w-full text-[14px]">
          <caption className="sr-only">{t('Download and upload per application')}</caption>
          <thead className="text-[12px] text-fg-3">
            <tr>
              <th className="pb-1 text-left font-normal">{t('App')}</th>
              <th className="pb-1 text-right font-normal">↓ Down</th>
              <th className="pb-1 text-right font-normal">↑ Up</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((a) => (
              <tr key={a.application_id}>
                <td className="max-w-0 truncate py-1 pr-2">{a.display_name}</td>
                <td className="py-1 text-right">{formatBytes(a.bytes_recv)}</td>
                <td className="py-1 text-right text-fg-2">{formatBytes(a.bytes_sent)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {tunnel && (
        <p className="mt-3 text-[13px] text-fg-3">
          VPN transport ({tunnel.display_name}): ↓ {formatBytes(tunnel.bytes_recv)} — carries the apps above,
          not added to totals.
        </p>
      )}
    </Card>
  )
}
