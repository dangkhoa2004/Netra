import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { Select, Switch } from '../../components/ui/form'
import { getUiPrefs, PAGES, setUiPrefs, type UiPrefs } from '../../lib/ipc'
import { Section } from './controls'

const LABEL: Record<(typeof PAGES)[number], string> = {
  overview: 'Overview',
  activity: 'Activity',
  applications: 'Applications',
  network: 'Network',
  connections: 'Connections',
  map: 'Network Map',
  analytics: 'Analytics',
  alerts: 'Alerts',
}

export function StartupSection() {
  const qc = useQueryClient()
  const q = useQuery({ queryKey: ['ui_prefs'], queryFn: getUiPrefs })
  const m = useMutation({
    mutationFn: setUiPrefs,
    onSuccess: (v) => qc.setQueryData(['ui_prefs'], v),
  })
  const p = q.data
  if (!p) return null
  const set = (patch: Partial<UiPrefs>) => m.mutate({ ...p, ...patch })
  return (
    <>
      {m.isError && (
        <p role="alert" className="text-[12px] text-danger">
          Could not save: {m.error.message}
        </p>
      )}
      <Section title="Startup">
        <Switch
          checked={p.launch_at_startup}
          disabled={m.isPending}
          onChange={(v) => set({ launch_at_startup: v })}
          label="Launch Netra when I sign in"
          description="Adds Netra to your Windows startup apps (current user only). Monitoring starts with it."
        />
        <Switch
          checked={p.start_minimized}
          disabled={m.isPending || !p.launch_at_startup}
          onChange={(v) => set({ start_minimized: v })}
          label="Start in the tray"
          description="When launched at sign-in, stay in the notification area instead of opening the window."
        />
        <label className="flex items-center justify-between gap-4 py-2">
          <span className="text-[13px]">Start page</span>
          <Select
            label="Start page"
            value={p.startup_page}
            onChange={(v) => set({ startup_page: v })}
            className="w-44"
            options={PAGES.map((v) => ({ value: v, label: LABEL[v] }))}
          />
        </label>
      </Section>
      <Section title="Window">
        <Switch
          checked={p.close_to_tray}
          disabled={m.isPending}
          onChange={(v) => set({ close_to_tray: v })}
          label="Closing the window keeps Netra in the tray"
          description="Off: closing quits the window (monitoring still continues in the background). To stop monitoring completely, use Exit Netra in the tray menu."
        />
        <Switch
          checked={p.notify_alerts}
          disabled={m.isPending}
          onChange={(v) => set({ notify_alerts: v })}
          label="Show Windows notifications for alerts"
          description="While Netra is running (window or tray)."
        />
      </Section>
    </>
  )
}
