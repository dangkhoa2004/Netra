import { useQuery } from '@tanstack/react-query'
import { FolderOpen } from 'lucide-react'
import { useState } from 'react'
import { Button } from '../../components/ui/button'
import { Card, Page } from '../../components/ui/card'
import { Segmented, Select, Switch, TabPanel, Tabs } from '../../components/ui/form'
import { useCollectorStatus } from '../../hooks/useCollector'
import { openFolder } from '../../lib/ipc'
import { invoke } from '@tauri-apps/api/core'
import { useUi, type Accent, type Density, type Season, type ThemePref } from '../../stores/ui'
import { useSettings } from '../../hooks/useSettings'
import { BoolSetting, NumberSetting, Section } from './controls'
import { DataSection } from './DataSection'
import { NetworkPermission } from './NetworkPermission'
import { StartupSection } from './StartupSection'
import { lang, LANGS, type Lang, t } from '../../lib/i18n'

const ACCENTS: { value: Accent; label: string; swatch: string }[] = [
  { value: 'sky', label: t('Sky'), swatch: '#9CC8F0' },
  { value: 'lavender', label: t('Lavender'), swatch: '#AEA7F0' },
  { value: 'purple', label: t('Purple'), swatch: '#B58CF2' },
  { value: 'pink', label: t('Pink'), swatch: '#E8A2C4' },
  { value: 'mint', label: t('Mint'), swatch: '#8FD6BC' },
]

type Tab = 'general' | 'monitoring' | 'data' | 'alerts' | 'appearance' | 'privacy' | 'diagnostics' | 'about'

function SaveError() {
  const { error } = useSettings()
  return error ? (
    <p role="alert" className="mb-2 text-[13px] text-danger">
      Could not save: {error.message}
    </p>
  ) : null
}

const COLLECTED = [
  [
    t('Foreground application'),
    'which program is in front, with start and end time (idle and locked time excluded)',
  ],
  [t('Executable identity'), 'file name and path of programs that were used or used the network'],
  [
    t('Network totals'),
    'bytes sent/received per application per minute (when Windows allows Netra to read network events)',
  ],
  [t('Connections'), 'remote IP address and port, local address and port, TCP state, first/last seen'],
  [t('DNS evidence'), 'host names this PC looked up and the addresses returned, with the process that asked'],
  [t('Alerts'), 'alerts you configured, with time and application'],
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
  const {
    setLanguage,
    theme,
    setTheme,
    density,
    setDensity,
    accent,
    setAccent,
    season,
    setSeason,
    snowfall,
    setSnowfall,
  } = useUi()
  const about = useQuery({
    queryKey: ['app_info'],
    queryFn: () => invoke<{ version: string }>('app_info'),
  })

  return (
    <Page title={t('Settings')}>
      <Card>
        <SaveError />
        <Tabs
          value={tab}
          onChange={setTab}
          tabs={[
            { value: 'general', label: t('General') },
            { value: 'monitoring', label: t('Monitoring') },
            { value: 'data', label: t('Data') },
            { value: 'alerts', label: t('Alerts') },
            { value: 'appearance', label: t('Appearance') },
            { value: 'privacy', label: t('Privacy') },
            { value: 'diagnostics', label: t('Diagnostics') },
            { value: 'about', label: t('About') },
          ]}
        >
          <TabPanel value="general">
            <StartupSection />
          </TabPanel>
          <TabPanel value="monitoring">
            <Section title={t('What to record')}>
              <BoolSetting
                k="monitoring.usage"
                label={t('Usage monitoring')}
                description={t('Foreground application and active time.')}
                fallback
              />
              <BoolSetting
                k="monitoring.network"
                label={t('Network monitoring')}
                description={t('Connections and per-app traffic.')}
                fallback
              />
              <BoolSetting
                k="monitoring.dns_evidence"
                label={t('DNS evidence')}
                description={t('Record host names looked up on this PC.')}
                fallback
              />
            </Section>
            <Section
              title={t('Idle detection')}
              description={t('Only the time of the last input is read — never which key or where.')}
            >
              <BoolSetting k="monitoring.idle_detection" label={t('Stop counting when idle')} fallback />
              <NumberSetting
                k="monitoring.idle_threshold_secs"
                label={t('Idle after')}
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
              title={t('Alerts')}
              description={t(
                t('Local notices about behaviour relative to your thresholds — not security detections.'),
              )}
            >
              <BoolSetting k="alerts.enabled" label={t('Enable alerts')} fallback />
              <BoolSetting
                k="alerts.new_destination"
                label={t('New remote address')}
                description={t(
                  t(
                    t(
                      'An app contacts an address it was not seen contacting before (after a 24 h learning period; max one per app per hour).',
                    ),
                  ),
                )}
                fallback
              />
              <NumberSetting
                k="alerts.network_spike_mbps"
                label={t('Network spike')}
                description={t('Any app above this rate for 10 s. 0 = off.')}
                fallback={20}
                min={0}
                max={10000}
                unit="MB/s"
              />
              <NumberSetting
                k="alerts.background_mbps"
                label={t('Background traffic')}
                description={t('An app not in the foreground above this rate for 30 s. 0 = off.')}
                fallback={5}
                min={0}
                max={10000}
                unit="MB/s"
              />
              <NumberSetting
                k="alerts.usage_minutes"
                label={t('Daily usage limit')}
                description={t('Per app, per day. 0 = off.')}
                fallback={0}
                min={0}
                max={1440}
                unit="min"
              />
            </Section>
          </TabPanel>
          <TabPanel value="appearance">
            <Section title="Language · Ngôn ngữ · 语言">
              <div className="py-2">
                <Segmented<Lang>
                  label="Language"
                  value={lang}
                  onChange={(v) => {
                    if (v === lang) return
                    setLanguage(v)
                    // Reload so every label (including module-level menus) re-renders in
                    // the new language. Fade out first; boot.js plays the entrance after.
                    const reduce = window.matchMedia('(prefers-reduced-motion: reduce)').matches
                    sessionStorage.setItem('netra.relang', '1')
                    document.documentElement.dataset.leaving = ''
                    window.setTimeout(() => window.location.reload(), reduce ? 0 : 220)
                  }}
                  options={LANGS}
                />
              </div>
            </Section>
            <Section title={t('Theme')}>
              <div className="py-2">
                <Segmented<ThemePref>
                  label={t('Theme')}
                  value={theme}
                  onChange={setTheme}
                  options={[
                    { value: 'dark', label: t('Dark') },
                    { value: 'light', label: t('Light') },
                    { value: 'system', label: t('System') },
                  ]}
                />
              </div>
            </Section>
            <Section
              title={t('Accent colour')}
              description={t('One accent across the app. Each variant has a dark- and a light-theme shade.')}
            >
              <div role="radiogroup" aria-label={t('Accent colour')} className="flex flex-wrap gap-2 py-2">
                {ACCENTS.map((a) => (
                  <button
                    key={a.value}
                    type="button"
                    role="radio"
                    aria-checked={accent === a.value}
                    onClick={() => setAccent(a.value)}
                    className={`flex items-center gap-2 rounded-full border px-3 py-1.5 text-[14px] ${
                      accent === a.value
                        ? 'glass-pill border-transparent font-semibold'
                        : 'border-border text-fg-2 hover:bg-elevated'
                    }`}
                  >
                    <span className="size-3.5 rounded-full" style={{ background: a.swatch }} aria-hidden />
                    {a.label}
                  </button>
                ))}
              </div>
            </Section>
            <Section
              title={t('Seasonal theme')}
              description={t(
                t(
                  t(
                    'Decorations behind the content; colours, text and layout stay the same. Hidden on small windows.',
                  ),
                ),
              )}
            >
              <div className="py-2">
                <Select<Season>
                  label={t('Seasonal theme')}
                  value={season}
                  onChange={setSeason}
                  className="w-44"
                  options={[
                    { value: 'off', label: t('Off') },
                    { value: 'christmas', label: t('Christmas') },
                  ]}
                />
              </div>
              {season === 'christmas' && (
                <Switch
                  checked={snowfall}
                  onChange={setSnowfall}
                  label={t('Snowfall')}
                  description={t(
                    t(
                      t(
                        'Pauses when Netra is in the background, after a minute without input, and with reduced motion.',
                      ),
                    ),
                  )}
                />
              )}
            </Section>
            <Section title={t('Density')}>
              <div className="py-2">
                <Select<Density>
                  label={t('Density')}
                  value={density}
                  onChange={setDensity}
                  className="w-44"
                  options={[
                    { value: 'comfortable', label: t('Comfortable') },
                    { value: 'compact', label: t('Compact') },
                  ]}
                />
              </div>
            </Section>
          </TabPanel>
          <TabPanel value="privacy">
            <Section
              title={t('Stays on this PC')}
              description={t(
                t(
                  t(
                    'No account, no cloud, no analytics, no uploads. Nothing leaves this computer unless you export it.',
                  ),
                ),
              )}
            >
              <span />
            </Section>
            <Section title={t('What Netra records')}>
              <dl className="grid grid-cols-[200px_1fr] gap-x-4 gap-y-1.5 py-2 text-[14px]">
                {COLLECTED.map(([k, v]) => (
                  <div key={k} className="contents">
                    <dt>{k}</dt>
                    <dd className="text-fg-2">{v}</dd>
                  </div>
                ))}
              </dl>
            </Section>
            <Section title={t('What Netra never records')}>
              <ul className="list-disc py-2 pl-5 text-[14px] text-fg-2">
                {NOT_COLLECTED.map((x) => (
                  <li key={x}>{x}</li>
                ))}
              </ul>
            </Section>
            <Section title={t('Manage your data')}>
              <p className="py-2 text-[14px] text-fg-2">
                {t('Retention, export, backup and deletion are under')} <strong>{t('Data')}</strong>.
              </p>
            </Section>
          </TabPanel>
          <TabPanel value="diagnostics">
            <Section title={t('Collector')}>
              <dl className="grid grid-cols-[160px_1fr] gap-y-1 py-2 text-[14px]">
                <dt className="text-fg-3">{t('State')}</dt>
                <dd>{status.data?.state ?? '…'}</dd>
                <dt className="text-fg-3">{t('Batches written')}</dt>
                <dd>{status.data?.writer?.batches?.toLocaleString() ?? '—'}</dd>
                <dt className="text-fg-3">{t('Write errors')}</dt>
                <dd>{status.data?.writer?.errors ?? '—'}</dd>
                <dt className="text-fg-3">{t('Last error')}</dt>
                <dd className="text-fg-2">{status.data?.writer?.last_error ?? 'none'}</dd>
                <dt className="text-fg-3">{t('Records dropped')}</dt>
                <dd>{status.data?.records_dropped ?? 0}</dd>
              </dl>
            </Section>
            <Section
              title={t('Logs')}
              description={t(
                t(
                  t(
                    'Structured logs of lifecycle events and errors only — no app names, addresses or host names. Rotated daily, 7 days kept.',
                  ),
                ),
              )}
            >
              <div className="py-2">
                <Button size="sm" onClick={() => void openFolder('logs')}>
                  <FolderOpen size={14} /> {t('Open logs folder')}
                </Button>
              </div>
            </Section>
          </TabPanel>
          <TabPanel value="about">
            <Section title={t('Netra')} description={t('See what your apps are doing.')}>
              <dl className="grid grid-cols-[160px_1fr] gap-y-1 py-2 text-[14px]">
                <dt className="text-fg-3">{t('App version')}</dt>
                <dd>{about.data?.version ?? '…'}</dd>
                <dt className="text-fg-3">{t('Collector version')}</dt>
                <dd>{status.data?.version ?? 'not running'}</dd>
                <dt className="text-fg-3">{t('Licenses')}</dt>
                <dd className="text-fg-2">
                  {t(
                    "Open-source components: React, Tauri, Radix UI, TanStack, Recharts, SQLite (rusqlite), windows-rs, ferrisetw and others — see each package's license.",
                  )}
                </dd>
              </dl>
            </Section>
          </TabPanel>
        </Tabs>
      </Card>
    </Page>
  )
}
