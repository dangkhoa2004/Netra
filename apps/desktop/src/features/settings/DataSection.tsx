import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { format } from 'date-fns'
import { Archive, Download, FolderOpen, RotateCcw, Trash2 } from 'lucide-react'
import { useState } from 'react'
import { Button } from '../../components/ui/button'
import { DateRangeControl } from '../../components/ui/date-range'
import { ConfirmDialog } from '../../components/ui/dialog'
import { Select } from '../../components/ui/form'
import { formatBytes } from '../../lib/format'
import {
  backupNow,
  clearData,
  exportData,
  getStorageInfo,
  openFolder,
  restoreBackup,
  type ClearScope,
  type ExportKind,
} from '../../lib/ipc'
import { resolveSelection, type RangeSelection } from '../../lib/range'
import { NumberSetting, Section } from './controls'
import { dateLocale, t } from '../../lib/i18n'

function Result({ text, tone }: { text: string; tone: 'ok' | 'error' }) {
  return (
    <p role="status" className={`text-[13px] ${tone === 'ok' ? 'text-success' : 'text-danger'}`}>
      {text}
    </p>
  )
}

const CLEAR: { scope: ClearScope; label: string; what: string }[] = [
  {
    scope: 'connections',
    label: t('Clear connection history'),
    what: 'all observed connections and DNS evidence',
  },
  { scope: 'usage', label: t('Clear usage history'), what: 'all foreground usage sessions (screen time)' },
  { scope: 'network', label: t('Clear network usage'), what: 'all per-app download/upload counters' },
  { scope: 'alerts', label: t('Clear alerts'), what: 'all alerts' },
]

export function DataSection() {
  const qc = useQueryClient()
  const info = useQuery({ queryKey: ['storage'], queryFn: getStorageInfo, refetchInterval: 30_000 })
  const [msg, setMsg] = useState<{ text: string; tone: 'ok' | 'error' } | null>(null)
  const done = (text: string) => {
    setMsg({ text, tone: 'ok' })
    void qc.invalidateQueries()
  }
  const fail = (e: Error) => setMsg({ text: e.message, tone: 'error' })

  const clear = useMutation({
    mutationFn: clearData,
    onSuccess: (r, scope) =>
      done(
        `Cleared ${scope === 'all' ? 'all data' : scope}: ${r.rows_deleted.toLocaleString()} rows removed.`,
      ),
    onError: fail,
  })
  const backup = useMutation({
    mutationFn: backupNow,
    onSuccess: (r) => done(`Backup saved: ${r.path.split('\\').pop()}`),
    onError: fail,
  })
  const restore = useMutation({
    mutationFn: restoreBackup,
    onSuccess: (r) =>
      r.cancelled
        ? setMsg(null)
        : done(t('Backup restored. The previous database was kept as a rollback copy.')),
    onError: fail,
  })

  const [exportKind, setExportKind] = useState<ExportKind>('usage')
  const [exportFormat, setExportFormat] = useState<'csv' | 'json'>('csv')
  const [exportRange, setExportRange] = useState<RangeSelection>({ kind: 'preset', preset: '30d' })
  const exp = useMutation({
    mutationFn: () => {
      const r = resolveSelection(exportRange)
      return exportData(exportKind, exportFormat, r.from, r.to)
    },
    onSuccess: (r) =>
      r.cancelled
        ? setMsg(null)
        : setMsg({ text: `Exported ${r.rows ?? 0} rows to ${r.path ?? ''}`, tone: 'ok' }),
    onError: fail,
  })

  const i = info.data
  return (
    <>
      {msg && <Result {...msg} />}
      <Section
        title={t('Storage')}
        description={t('Everything Netra records stays in this folder on this PC.')}
      >
        <dl className="grid grid-cols-[140px_1fr] gap-y-1 py-2 text-[14px]">
          <dt className="text-fg-3">{t('Location')}</dt>
          <dd className="truncate font-mono text-[13px]">{i?.data_dir ?? '…'}</dd>
          <dt className="text-fg-3">{t('Database')}</dt>
          <dd>
            {i ? `${formatBytes(i.db_bytes)} (+ ${formatBytes(i.wal_bytes)} write-ahead log)` : '…'} · schema
            v{i?.schema_version ?? '—'}
          </dd>
          <dt className="text-fg-3">{t('Logs')}</dt>
          <dd>{i ? formatBytes(i.log_bytes) : '…'} (7 days kept)</dd>
        </dl>
        <div className="flex gap-2">
          <Button size="sm" onClick={() => void openFolder('data')}>
            <FolderOpen size={14} /> {t('Open data folder')}
          </Button>
        </div>
      </Section>
      <Section
        title={t('Retention')}
        description={t(
          t(
            t(
              'Older detail is removed automatically in small steps; minute traffic is first rolled up into hourly totals.',
            ),
          ),
        )}
      >
        <NumberSetting
          k="retention.connection_days"
          label={t('Connection history')}
          fallback={30}
          min={1}
          max={3650}
          unit="days"
        />
        <NumberSetting
          k="retention.dns_days"
          label={t('DNS evidence')}
          fallback={30}
          min={1}
          max={3650}
          unit="days"
        />
        <NumberSetting
          k="retention.minute_network_days"
          label={t('Per-minute traffic detail')}
          fallback={30}
          min={1}
          max={3650}
          unit="days"
        />
        <NumberSetting
          k="retention.hour_network_days"
          label={t('Hourly traffic totals')}
          fallback={365}
          min={1}
          max={3650}
          unit="days"
        />
        <NumberSetting
          k="retention.session_days"
          label={t('Usage sessions')}
          description={t('0 = keep forever')}
          fallback={0}
          min={0}
          max={3650}
          unit="days"
        />
      </Section>
      <Section
        title={t('Export')}
        description={t(
          t('CSV for spreadsheets, JSON for complete structured data. Only the listed columns are exported.'),
        )}
      >
        <div className="flex flex-wrap items-center gap-2 py-2">
          <Select<ExportKind>
            label={t('Export type')}
            value={exportKind}
            onChange={setExportKind}
            className="w-44"
            options={[
              { value: 'usage', label: t('Application usage') },
              { value: 'network', label: t('Network usage') },
              { value: 'connections', label: t('Connection history') },
              { value: 'applications', label: t('Application summary') },
            ]}
          />
          <Select<'csv' | 'json'>
            label={t('Format')}
            value={exportFormat}
            onChange={setExportFormat}
            className="w-24"
            options={[
              { value: 'csv', label: t('CSV') },
              { value: 'json', label: t('JSON') },
            ]}
          />
          <DateRangeControl value={exportRange} onChange={setExportRange} />
          <Button size="sm" variant="primary" disabled={exp.isPending} onClick={() => exp.mutate()}>
            <Download size={14} /> {t('Export…')}
          </Button>
        </div>
      </Section>
      <Section
        title={t('Backup & restore')}
        description={t('Backups are consistent snapshots made while Netra runs. The newest 10 are kept.')}
      >
        <div className="flex flex-wrap gap-2 py-2">
          <Button size="sm" disabled={backup.isPending} onClick={() => backup.mutate()}>
            <Archive size={14} /> {backup.isPending ? t('Backing up…') : t('Back up now')}
          </Button>
          <Button size="sm" onClick={() => void openFolder('backups')}>
            <FolderOpen size={14} /> {t('Open backups folder')}
          </Button>
          <ConfirmDialog
            trigger={
              <Button size="sm">
                <RotateCcw size={14} /> {t('Restore from file…')}
              </Button>
            }
            title={t('Restore a backup?')}
            description={t(
              t(
                t(
                  'Monitoring stops briefly, the current database is kept as a rollback copy, and the backup replaces it. You will pick the file next.',
                ),
              ),
            )}
            confirmLabel={t('Choose file')}
            onConfirm={() => restore.mutate({ kind: 'pick' })}
          />
        </div>
        {(i?.backups.length ?? 0) > 0 && (
          <ul className="flex flex-col divide-y divide-border rounded-md border border-border text-[14px]">
            {i!.backups.slice(0, 5).map((b) => (
              <li key={b.name} className="flex items-center justify-between gap-2 px-3 py-1.5">
                <span>
                  {format(b.modified_ms, 'PPp', { locale: dateLocale })}{' '}
                  <span className="text-fg-3">· {formatBytes(b.bytes)}</span>
                </span>
                <ConfirmDialog
                  trigger={
                    <Button size="sm" variant="ghost" disabled={restore.isPending}>
                      {t('Restore')}
                    </Button>
                  }
                  title={t('Restore this backup?')}
                  description={`Replaces current data with the backup from ${format(b.modified_ms, 'PPp', { locale: dateLocale })}. The current database is kept as a rollback copy.`}
                  confirmLabel={t('Restore')}
                  destructive
                  onConfirm={() => restore.mutate({ kind: 'internal', name: b.name })}
                />
              </li>
            ))}
          </ul>
        )}
      </Section>
      <Section title={t('Clear data')} description={t('Deletion cannot be undone. Settings are kept.')}>
        <div className="flex flex-wrap gap-2 py-2">
          {CLEAR.map((c) => (
            <ConfirmDialog
              key={c.scope}
              trigger={
                <Button size="sm" disabled={clear.isPending}>
                  {c.label}
                </Button>
              }
              title={`${c.label}?`}
              description={t('Permanently deletes {what}. This cannot be undone.', { what: t(c.what) })}
              confirmLabel={t('Delete')}
              destructive
              onConfirm={() => clear.mutate(c.scope)}
            />
          ))}
          <ConfirmDialog
            trigger={
              <Button size="sm" variant="danger" disabled={clear.isPending}>
                <Trash2 size={14} /> {t('Clear all data')}
              </Button>
            }
            title={t('Clear all Netra data?')}
            description={t(
              t(
                t(
                  'Permanently deletes all usage, network, connection, DNS and alert history and the application list. Settings and existing backups are kept. This cannot be undone.',
                ),
              ),
            )}
            confirmLabel={t('Delete everything')}
            destructive
            onConfirm={() => clear.mutate('all')}
          />
        </div>
      </Section>
    </>
  )
}
