import { useQuery } from '@tanstack/react-query'
import { FolderOpen } from 'lucide-react'
import { useState } from 'react'
import { Button } from '../../components/ui/button'
import { Card, Page } from '../../components/ui/card'
import { Segmented, Select, TabPanel, Tabs } from '../../components/ui/form'
import { useCollectorStatus } from '../../hooks/useCollector'
import { openFolder } from '../../lib/ipc'
import { invoke } from '@tauri-apps/api/core'
import { useUi, type Density, type ThemePref } from '../../stores/ui'
import { useSettings } from '../../hooks/useSettings'
import { BoolSetting, NumberSetting, Section } from './controls'
import { DataSection } from './DataSection'
import { NetworkPermission } from './NetworkPermission'
import { StartupSection } from './StartupSection'

type Tab = 'general' | 'monitoring' | 'data' | 'alerts' | 'appearance' | 'privacy' | 'diagnostics' | 'about'

function SaveError() {
  const { error } = useSettings()
  return error ? (
    <p role="alert" className="mb-2 text-[12px] text-danger">
      Could not save: {error.message}
    </p>
  ) : null
}

const COLLECTED = [
  [
    'Foreground application',
    'which program is in front, with start and end time (idle and locked time excluded)',
  ],
  ['Executable identity', 'file name and path of programs that were used or used the network'],
  [
    'Network totals',
    'bytes sent/received per application per minute (when Windows allows Netra to read network events)',
  ],
  ['Connections', 'remote IP address and port, local address and port, TCP state, first/last seen'],
  ['DNS evidence', 'host names this PC looked up and the addresses returned, with the process that asked'],
  ['Alerts', 'alerts you configured, with time and application'],
] as const

const NOT_COLLECTED = [
  'keystrokes, mouse movements or clicks',
  'window titles, screenshots or screen contents',
  'packet contents, HTTPS/TLS data, web page contents or URLs',
  'passwords, messages, documents or clipboard contents',
  'browser history (hostnames come only from DNS lookups seen by Windows)',
]

export function SettingsPage() {
  const [tab, setTab] = useState<Tab>('general')
  const status = useCollectorStatus()
  const { theme, setTheme, density, setDensity } = useUi()
  const about = useQuery({
    queryKey: ['app_info'],
    queryFn: () => invoke<{ version: string }>('app_info'),
  })

  return (
    <Page title="Settings">
      <Card>
        <SaveError />
        <Tabs
          value={tab}
          onChange={setTab}
          tabs={[
            { value: 'general', label: 'General' },
            { value: 'monitoring', label: 'Monitoring' },
            { value: 'data', label: 'Data' },
            { value: 'alerts', label: 'Alerts' },
            { value: 'appearance', label: 'Appearance' },
            { value: 'privacy', label: 'Privacy' },
            { value: 'diagnostics', label: 'Diagnostics' },
            { value: 'about', label: 'About' },
          ]}
        >
          <TabPanel value="general">
            <StartupSection />
          </TabPanel>
          <TabPanel value="monitoring">
            <Section title="What to record">
              <BoolSetting
                k="monitoring.usage"
                label="Usage monitoring"
                description="Foreground application and active time."
                fallback
              />
              <BoolSetting
                k="monitoring.network"
                label="Network monitoring"
                description="Connections and per-app traffic."
                fallback
              />
              <BoolSetting
                k="monitoring.dns_evidence"
                label="DNS evidence"
                description="Record host names looked up on this PC."
                fallback
              />
            </Section>
            <Section
              title="Idle detection"
              description="Only the time of the last input is read — never which key or where."
            >
              <BoolSetting k="monitoring.idle_detection" label="Stop counting when idle" fallback />
              <NumberSetting
                k="monitoring.idle_threshold_secs"
                label="Idle after"
                fallback={300}
                min={30}
                max={14400}
                unit="sec"
              />
            </Section>
            <NetworkPermission />
          </TabPanel>
          <TabPanel value="data">
            <DataSection />
          </TabPanel>
          <TabPanel value="alerts">
            <Section
              title="Alerts"
              description="Local notices about behaviour relative to your thresholds — not security detections."
            >
              <BoolSetting k="alerts.enabled" label="Enable alerts" fallback />
              <BoolSetting
                k="alerts.new_destination"
                label="New remote address"
                description="An app contacts an address it was not seen contacting before (after a 24 h learning period; max one per app per hour)."
                fallback
              />
              <NumberSetting
                k="alerts.network_spike_mbps"
                label="Network spike"
                description="Any app above this rate for 10 s. 0 = off."
                fallback={20}
                min={0}
                max={10000}
                unit="MB/s"
              />
              <NumberSetting
                k="alerts.background_mbps"
                label="Background traffic"
                description="An app not in the foreground above this rate for 30 s. 0 = off."
                fallback={5}
                min={0}
                max={10000}
                unit="MB/s"
              />
              <NumberSetting
                k="alerts.usage_minutes"
                label="Daily usage limit"
                description="Per app, per day. 0 = off."
                fallback={0}
                min={0}
                max={1440}
                unit="min"
              />
            </Section>
          </TabPanel>
          <TabPanel value="appearance">
            <Section title="Theme">
              <div className="py-2">
                <Segmented<ThemePref>
                  label="Theme"
                  value={theme}
                  onChange={setTheme}
                  options={[
                    { value: 'dark', label: 'Dark' },
                    { value: 'light', label: 'Light' },
                    { value: 'system', label: 'System' },
                  ]}
                />
              </div>
            </Section>
            <Section title="Density">
              <div className="py-2">
                <Select<Density>
                  label="Density"
                  value={density}
                  onChange={setDensity}
                  className="w-44"
                  options={[
                    { value: 'comfortable', label: 'Comfortable' },
                    { value: 'compact', label: 'Compact' },
                  ]}
                />
              </div>
            </Section>
          </TabPanel>
          <TabPanel value="privacy">
            <Section
              title="Stays on this PC"
              description="No account, no cloud, no analytics, no uploads. Nothing leaves this computer unless you export it."
            >
              <span />
            </Section>
            <Section title="What Netra records">
              <dl className="grid grid-cols-[200px_1fr] gap-x-4 gap-y-1.5 py-2 text-[13px]">
                {COLLECTED.map(([k, v]) => (
                  <div key={k} className="contents">
                    <dt>{k}</dt>
                    <dd className="text-fg-2">{v}</dd>
                  </div>
                ))}
              </dl>
            </Section>
            <Section title="What Netra never records">
              <ul className="list-disc py-2 pl-5 text-[13px] text-fg-2">
                {NOT_COLLECTED.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            </Section>
            <Section title="Manage your data">
              <p className="py-2 text-[13px] text-fg-2">
                Retention, export, backup and deletion are under <strong>Data</strong>.
              </p>
            </Section>
          </TabPanel>
          <TabPanel value="diagnostics">
            <Section title="Collector">
              <dl className="grid grid-cols-[160px_1fr] gap-y-1 py-2 text-[13px]">
                <dt className="text-fg-3">State</dt>
                <dd>{status.data?.state ?? '…'}</dd>
                <dt className="text-fg-3">Batches written</dt>
                <dd>{status.data?.writer?.batches?.toLocaleString() ?? '—'}</dd>
                <dt className="text-fg-3">Write errors</dt>
                <dd>{status.data?.writer?.errors ?? '—'}</dd>
                <dt className="text-fg-3">Last error</dt>
                <dd className="text-fg-2">{status.data?.writer?.last_error ?? 'none'}</dd>
                <dt className="text-fg-3">Records dropped</dt>
                <dd>{status.data?.records_dropped ?? 0}</dd>
              </dl>
            </Section>
            <Section
              title="Logs"
              description="Structured logs of lifecycle events and errors only — no app names, addresses or host names. Rotated daily, 7 days kept."
            >
              <div className="py-2">
                <Button size="sm" onClick={() => void openFolder('logs')}>
                  <FolderOpen size={14} /> Open logs folder
                </Button>
              </div>
            </Section>
          </TabPanel>
          <TabPanel value="about">
            <Section title="Netra" description="See what your apps are doing.">
              <dl className="grid grid-cols-[160px_1fr] gap-y-1 py-2 text-[13px]">
                <dt className="text-fg-3">App version</dt>
                <dd>{about.data?.version ?? '…'}</dd>
                <dt className="text-fg-3">Collector version</dt>
                <dd>{status.data?.version ?? 'not running'}</dd>
                <dt className="text-fg-3">Licenses</dt>
                <dd className="text-fg-2">
                  Open-source components: React, Tauri, Radix UI, TanStack, Recharts, SQLite (rusqlite),
                  windows-rs, ferrisetw and others — see each package's license.
                </dd>
              </dl>
            </Section>
          </TabPanel>
        </Tabs>
      </Card>
    </Page>
  )
}
