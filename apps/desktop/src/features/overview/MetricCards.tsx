import { ArrowDown, ArrowUp } from 'lucide-react'
import { Stat } from '../../components/ui/card'
import { Tooltip } from '../../components/ui/tooltip'
import { formatBytes, formatDuration } from '../../lib/format'
import type { CollectorStatus, Overview } from '../../lib/ipc'
import { t } from '../../lib/i18n'

type Capability = NonNullable<CollectorStatus['capabilities']>['network_bytes'] | undefined

export function MetricCards({ data, networkCapability }: { data: Overview; networkCapability: Capability }) {
  const total = (kind: 'physical' | 'vpn') =>
    data.interfaces
      .filter((i) => i.kind === kind)
      .reduce((x, i) => ({ recv: x.recv + i.bytes_recv, sent: x.sent + i.bytes_sent }), { recv: 0, sent: 0 })
  const phys = total('physical')
  const vpn = total('vpn')
  void networkCapability
  return (
    <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
      <Stat
        label={t('Screen time')}
        value={formatDuration(data.total_active_ms)}
        sub="Active foreground use, idle excluded"
      />
      <Stat
        label={t('Network')}
        value={
          <span className="flex flex-col text-[18px] leading-snug">
            <span className="flex items-center gap-1.5">
              <ArrowDown size={16} className="text-primary" aria-label={t('Download')} />
              {formatBytes(phys.recv)}
            </span>
            <span className="flex items-center gap-1.5 text-fg-2">
              <ArrowUp size={16} className="text-secondary" aria-label={t('Upload')} />
              {formatBytes(phys.sent)}
            </span>
          </span>
        }
        sub={
          <Tooltip
            content={t(
              'Measured on the network adapter: all traffic of this PC, VPN included (encrypted). Per-app figures are on the Network page.',
            )}
          >
            <span tabIndex={0} className="cursor-help underline decoration-dotted underline-offset-2">
              {t('Default network')}
              {vpn.recv + vpn.sent > 0 && ` · VPN ↓ ${formatBytes(vpn.recv)}`}
            </span>
          </Tooltip>
        }
      />
      <Stat label={t('Active apps')} value={data.apps.length} sub="Apps used in the foreground" />
      <Stat label={t('Connections')} value={data.connection_count} sub="Remote TCP endpoints observed" />
    </div>
  )
}
