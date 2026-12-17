import { ArrowDown, ArrowUp } from 'lucide-react'
import { Stat } from '../../components/ui/card'
import { Tooltip } from '../../components/ui/tooltip'
import { formatBytes, formatDuration } from '../../lib/format'
import type { CollectorStatus, Overview } from '../../lib/ipc'

type Capability = NonNullable<CollectorStatus['capabilities']>['network_bytes'] | undefined

export function MetricCards({ data, networkCapability }: { data: Overview; networkCapability: Capability }) {
  const noBytes = data.bytes_recv === 0 && data.bytes_sent === 0
  const unmeasured = noBytes && networkCapability !== 'active'
  return (
    <div className="grid grid-cols-2 gap-(--gap) xl:grid-cols-4">
      <Stat
        label="Screen time"
        value={formatDuration(data.total_active_ms)}
        sub="Active foreground use, idle excluded"
      />
      <Stat
        label="Network"
        value={
          unmeasured ? (
            <span className="text-[16px] font-normal text-fg-3">Not measured</span>
          ) : (
            <span className="flex flex-col text-[18px] leading-snug">
              <span className="flex items-center gap-1.5">
                <ArrowDown size={16} className="text-primary" aria-label="Download" />
                {formatBytes(data.bytes_recv)}
              </span>
              <span className="flex items-center gap-1.5 text-fg-2">
                <ArrowUp size={16} className="text-secondary" aria-label="Upload" />
                {formatBytes(data.bytes_sent)}
              </span>
            </span>
          )
        }
        sub={
          unmeasured ? (
            'Needs permission (see notice above)'
          ) : (
            <Tooltip content="Application payload bytes from Windows network events. Excludes IP/TCP headers and the VPN client's re-encapsulated copy of the same traffic.">
              <span tabIndex={0} className="cursor-help underline decoration-dotted underline-offset-2">
                Payload bytes, VPN transport excluded
              </span>
            </Tooltip>
          )
        }
      />
      <Stat label="Active apps" value={data.apps.length} sub="Apps used in the foreground" />
      <Stat label="Connections" value={data.connection_count} sub="Remote TCP endpoints observed" />
    </div>
  )
}
