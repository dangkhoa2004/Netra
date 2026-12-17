import { Check, Copy } from 'lucide-react'
import { useState } from 'react'
import { Button } from './ui/button'
import { Tooltip } from './ui/tooltip'
import { t } from '../lib/i18n'

/** Copies a value (IP, hostname, endpoint) to the clipboard. */
export function CopyButton({ value, label }: { value: string; label: string }) {
  const [done, setDone] = useState(false)
  const copy = async (e: React.MouseEvent) => {
    e.stopPropagation()
    try {
      await navigator.clipboard.writeText(value)
      setDone(true)
      setTimeout(() => setDone(false), 1200)
    } catch {
      /* clipboard unavailable: the value is still selectable in the row */
    }
  }
  return (
    <Tooltip content={done ? t('Copied') : t('Copy {what}', { what: t(label) })}>
      <Button size="icon-sm" variant="ghost" aria-label={t('Copy {what}', { what: t(label) })} onClick={copy}>
        {done ? <Check size={13} className="text-success" /> : <Copy size={13} />}
      </Button>
    </Tooltip>
  )
}
