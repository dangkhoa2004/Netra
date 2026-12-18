import type { ConnectionView } from '../lib/ipc'
import { t } from '../lib/i18n'

/** Hostname wording reflects evidence strength; never "website visited". */
export function HostEvidence({ host }: { host: ConnectionView['host'] }) {
  if (!host) return <span className="text-fg-3">—</span>
  return (
    <span className="flex min-w-0 flex-col leading-tight">
      <span className="truncate">{host.hostname}</span>
      <span className="text-[12px] text-fg-3">
        {host.same_app ? t('Observed DNS (this app)') : t('Observed DNS (other app)')}
      </span>
    </span>
  )
}
