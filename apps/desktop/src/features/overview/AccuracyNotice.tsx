import { ShieldAlert } from 'lucide-react'
import type { CollectorStatus } from '../../lib/ipc'
import { t } from '../../lib/i18n'

/** Tells the user, in plain words, when numbers are incomplete or less precise. */
export function AccuracyNotice({ status }: { status: CollectorStatus | undefined }) {
  if (!status) return null
  const notes: string[] = []
  if (status.capabilities?.network_bytes === 'permission_required') {
    notes.push(
      t(
        t(
          'Per-app download/upload and DNS evidence are not being recorded: Windows requires extra permission for the network event source. Usage time and connections are recorded normally.',
        ),
      ),
    )
  }
  const tunnels = status.accuracy?.tunnel_interfaces ?? []
  if (tunnels.length > 0) {
    notes.push(
      `A VPN/tunnel is active (${tunnels.join(', ')}). Remote addresses may be the VPN, not the real destination; the VPN client's own traffic is excluded from totals to avoid double counting.`,
    )
  }
  if ((status.records_dropped ?? 0) > 0) {
    notes.push(`${status.records_dropped} connection/DNS records were dropped because the disk was busy.`)
  }
  if (notes.length === 0) return null
  return (
    <div className="flex gap-3 rounded-card border border-warning/30 bg-warning/5 p-3 text-[14px] text-fg-2">
      <ShieldAlert size={18} className="mt-0.5 shrink-0 text-warning" aria-hidden />
      <ul className="flex flex-col gap-1">
        {notes.map((n) => (
          <li key={n}>{n}</li>
        ))}
      </ul>
    </div>
  )
}
