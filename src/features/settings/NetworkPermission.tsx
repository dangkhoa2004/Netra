import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query'
import { ShieldCheck } from 'lucide-react'
import { Button } from '../../components/ui/button'
import { ConfirmDialog } from '../../components/ui/dialog'
import { useCollectorStatus } from '../../hooks/useCollector'
import { disableNetworkMeasurement, enableNetworkMeasurement, getNetworkPermission } from '../../lib/ipc'
import { Section } from './controls'
import { t } from '../../lib/i18n'

export function NetworkPermission() {
  const qc = useQueryClient()
  const status = useCollectorStatus()
  const perm = useQuery({ queryKey: ['network_permission'], queryFn: getNetworkPermission })
  const onDone = () => {
    void qc.invalidateQueries({ queryKey: ['network_permission'] })
    void qc.invalidateQueries({ queryKey: ['collector'] })
  }
  const enable = useMutation({ mutationFn: enableNetworkMeasurement, onSettled: onDone })
  const disable = useMutation({ mutationFn: disableNetworkMeasurement, onSettled: onDone })
  const active = status.data?.capabilities?.network_bytes === 'active'
  const installed = perm.data?.task_installed ?? false
  const busy = enable.isPending || disable.isPending
  const err = enable.error ?? disable.error

  return (
    <Section
      title={t('Per-app network measurement')}
      description={t(
        t(
          t(
            'Download/upload per application, live rates and DNS evidence come from Windows network events, which Windows only lets administrators read.',
          ),
        ),
      )}
    >
      <div className="flex items-start gap-3 py-2 text-[14px]">
        <ShieldCheck size={18} className={active ? 'mt-0.5 text-success' : 'mt-0.5 text-fg-3'} aria-hidden />
        <div className="flex-1">
          <p>
            Status:{' '}
            <strong>
              {active ? t('Active') : installed ? t('Enabled — collector starting') : t('Not enabled')}
            </strong>
          </p>
          <p className="mt-1 text-fg-3">
            {t(
              "Enabling registers a Windows scheduled task that runs only Netra's collector with administrator rights when you sign in. This window stays a normal app. Windows will ask for permission once. You can disable it here at any time.",
            )}
          </p>
          {enable.data?.cancelled && (
            <p className="mt-1 text-warning">{t('Permission was not granted; nothing changed.')}</p>
          )}
          {err && <p className="mt-1 text-danger">{err.message}</p>}
        </div>
        {installed ? (
          <ConfirmDialog
            trigger={
              <Button size="sm" disabled={busy}>
                {t('Disable')}
              </Button>
            }
            title={t('Disable per-app network measurement?')}
            description={t(
              t(
                t(
                  'Removes the scheduled task (Windows asks for permission). Usage time and connections keep being recorded; per-app traffic and DNS evidence stop.',
                ),
              ),
            )}
            confirmLabel={t('Disable')}
            onConfirm={() => disable.mutate()}
          />
        ) : (
          <Button size="sm" variant="primary" disabled={busy} onClick={() => enable.mutate()}>
            {busy ? t('Waiting for Windows…') : t('Enable…')}
          </Button>
        )}
      </div>
    </Section>
  )
}
