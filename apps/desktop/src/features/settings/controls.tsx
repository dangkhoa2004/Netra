import { useState, type ReactNode } from 'react'
import { Switch } from '../../components/ui/form'
import { useSettings } from '../../hooks/useSettings'

export function Section({
  title,
  description,
  children,
}: {
  title: string
  description?: ReactNode
  children: ReactNode
}) {
  return (
    <section className="border-b border-border py-4 last:border-0">
      <h3 className="text-[14px] font-medium">{title}</h3>
      {description && <p className="mt-0.5 text-[12px] text-fg-3">{description}</p>}
      <div className="mt-2 flex flex-col">{children}</div>
    </section>
  )
}

export function BoolSetting({
  k,
  label,
  description,
  fallback,
}: {
  k: string
  label: string
  description?: ReactNode
  fallback: boolean
}) {
  const { values, save, pending } = useSettings()
  const v = values[k] === undefined ? fallback : values[k] === 'true'
  return (
    <Switch
      checked={v}
      disabled={pending}
      onChange={(c) => save({ [k]: String(c) })}
      label={label}
      description={description}
    />
  )
}

/** Integer setting committed on blur/Enter; bounds mirror the collector's allow-list. */
export function NumberSetting({
  k,
  label,
  description,
  fallback,
  min,
  max,
  unit,
}: {
  k: string
  label: string
  description?: ReactNode
  fallback: number
  min: number
  max: number
  unit: string
}) {
  const { values, save, pending } = useSettings()
  const current = values[k] ?? String(fallback)
  const [draft, setDraft] = useState<string | null>(null)
  const text = draft ?? current
  const n = Number(text)
  const valid = Number.isInteger(n) && n >= min && n <= max
  const commit = () => {
    if (draft === null) return
    if (valid && String(n) !== current) save({ [k]: String(n) })
    setDraft(null)
  }
  return (
    <label className="flex items-start justify-between gap-4 py-2">
      <span>
        <span className="block text-[13px]">{label}</span>
        {description && <span className="block text-[12px] text-fg-3">{description}</span>}
        {!valid && (
          <span className="block text-[12px] text-warning">
            Enter a whole number from {min} to {max}.
          </span>
        )}
      </span>
      <span className="flex items-center gap-2">
        <input
          inputMode="numeric"
          value={text}
          disabled={pending}
          aria-invalid={!valid}
          onChange={(e) => setDraft(e.target.value)}
          onBlur={commit}
          onKeyDown={(e) => e.key === 'Enter' && commit()}
          className="h-8 w-20 rounded-md border border-border bg-surface px-2 text-right text-[13px] aria-invalid:border-warning"
        />
        <span className="w-12 text-[12px] text-fg-3">{unit}</span>
      </span>
    </label>
  )
}
