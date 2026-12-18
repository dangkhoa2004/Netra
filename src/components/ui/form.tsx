import { Select as S, Switch as Sw, Tabs as T, ToggleGroup } from 'radix-ui'
import { Check, ChevronDown } from 'lucide-react'
import type { ReactNode } from 'react'
import { cn } from '../../lib/cn'

export interface Option<V extends string> {
  value: V
  label: string
}

export function Select<V extends string>({
  value,
  onChange,
  options,
  label,
  className,
}: {
  value: V
  onChange: (v: V) => void
  options: Option<V>[]
  label: string
  className?: string
}) {
  return (
    <S.Root value={value} onValueChange={(v) => onChange(v as V)}>
      <S.Trigger
        aria-label={label}
        className={cn(
          'inline-flex h-8 items-center justify-between gap-2 rounded-md border border-border bg-surface px-2.5 text-[14px] hover:bg-elevated',
          className,
        )}
      >
        <S.Value />
        <S.Icon>
          <ChevronDown size={14} className="text-fg-3" />
        </S.Icon>
      </S.Trigger>
      <S.Portal>
        <S.Content
          position="popper"
          sideOffset={4}
          className="glass-strong animate-enter z-50 min-w-(--radix-select-trigger-width) rounded-lg p-1"
        >
          <S.Viewport>
            {options.map((o) => (
              <S.Item
                key={o.value}
                value={o.value}
                className="flex h-8 cursor-default items-center justify-between gap-3 rounded px-2 text-[14px] outline-none data-highlighted:bg-border/60"
              >
                <S.ItemText>{o.label}</S.ItemText>
                <S.ItemIndicator>
                  <Check size={14} className="text-primary" />
                </S.ItemIndicator>
              </S.Item>
            ))}
          </S.Viewport>
        </S.Content>
      </S.Portal>
    </S.Root>
  )
}

export function Switch({
  checked,
  onChange,
  label,
  description,
  disabled,
}: {
  checked: boolean
  onChange: (v: boolean) => void
  label: string
  description?: ReactNode
  disabled?: boolean
}) {
  return (
    <label className="flex items-start justify-between gap-4 py-2">
      <span>
        <span className="block text-[14px]">{label}</span>
        {description && <span className="block text-[13px] text-fg-3">{description}</span>}
      </span>
      <Sw.Root
        checked={checked}
        onCheckedChange={onChange}
        disabled={disabled}
        className="relative mt-0.5 h-5 w-9 shrink-0 rounded-full bg-border transition-colors data-[state=checked]:bg-primary disabled:opacity-50"
      >
        <Sw.Thumb className="block size-4 translate-x-0.5 rounded-full bg-fg shadow transition-transform data-[state=checked]:translate-x-[18px] data-[state=checked]:bg-bg" />
      </Sw.Root>
    </label>
  )
}

/** Single-choice segmented control (arrow-key navigable). */
export function Segmented<V extends string>({
  value,
  onChange,
  options,
  label,
}: {
  value: V
  onChange: (v: V) => void
  options: Option<V>[]
  label: string
}) {
  return (
    <ToggleGroup.Root
      type="single"
      value={value}
      onValueChange={(v) => v && onChange(v as V)}
      aria-label={label}
      className="inline-flex rounded-full border border-border bg-surface p-0.5"
    >
      {options.map((o) => (
        <ToggleGroup.Item
          key={o.value}
          value={o.value}
          className="rounded-full px-3.5 py-1 text-[14px] text-fg-2 hover:text-fg data-[state=on]:glass-pill data-[state=on]:font-semibold data-[state=on]:text-fg"
        >
          {o.label}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  )
}

export function Tabs<V extends string>({
  value,
  onChange,
  tabs,
  children,
}: {
  value: V
  onChange: (v: V) => void
  tabs: Option<V>[]
  children: ReactNode
}) {
  return (
    <T.Root value={value} onValueChange={(v) => onChange(v as V)}>
      <T.List className="mb-4 flex gap-1 border-b border-border">
        {tabs.map((t) => (
          <T.Trigger
            key={t.value}
            value={t.value}
            className="-mb-px border-b-2 border-transparent px-3 py-2 text-[14px] text-fg-2 hover:text-fg data-[state=active]:border-primary data-[state=active]:text-fg"
          >
            {t.label}
          </T.Trigger>
        ))}
      </T.List>
      {children}
    </T.Root>
  )
}

export const TabPanel = T.Content
