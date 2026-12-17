import { AlertDialog, Dialog as D } from 'radix-ui'
import type { ReactNode } from 'react'
import { Button } from './button'
import { t } from '../../lib/i18n'

const overlay = 'animate-fade fixed inset-0 z-40 bg-black/45'
const panel =
  'fixed left-1/2 top-1/2 z-50 w-[min(92vw,460px)] -translate-x-1/2 -translate-y-1/2 glass-strong animate-enter rounded-(--radius-panel) p-6 focus:outline-none'

/**
 * Confirmation for destructive or irreversible actions. Focus starts on
 * Cancel so Enter never destroys data by accident.
 */
export function ConfirmDialog({
  trigger,
  title,
  description,
  confirmLabel,
  destructive = false,
  onConfirm,
}: {
  trigger: ReactNode
  title: string
  description: ReactNode
  confirmLabel: string
  destructive?: boolean
  onConfirm: () => void
}) {
  return (
    <AlertDialog.Root>
      <AlertDialog.Trigger asChild>{trigger}</AlertDialog.Trigger>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className={overlay} />
        <AlertDialog.Content className={panel}>
          <AlertDialog.Title className="text-[15px] font-semibold">{title}</AlertDialog.Title>
          <AlertDialog.Description className="mt-2 text-[14px] text-fg-2">
            {description}
          </AlertDialog.Description>
          <div className="mt-5 flex justify-end gap-2">
            <AlertDialog.Cancel asChild>
              <Button autoFocus>{t('Cancel')}</Button>
            </AlertDialog.Cancel>
            <AlertDialog.Action asChild>
              <Button variant={destructive ? 'danger' : 'primary'} onClick={onConfirm}>
                {confirmLabel}
              </Button>
            </AlertDialog.Action>
          </div>
        </AlertDialog.Content>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  )
}

export function Dialog({
  trigger,
  title,
  children,
  open,
  onOpenChange,
}: {
  trigger?: ReactNode
  title: string
  children: ReactNode
  open?: boolean
  onOpenChange?: (o: boolean) => void
}) {
  return (
    <D.Root open={open} onOpenChange={onOpenChange}>
      {trigger && <D.Trigger asChild>{trigger}</D.Trigger>}
      <D.Portal>
        <D.Overlay className={overlay} />
        <D.Content className={panel} aria-describedby={undefined}>
          <D.Title className="mb-3 text-[15px] font-semibold">{title}</D.Title>
          {children}
        </D.Content>
      </D.Portal>
    </D.Root>
  )
}
