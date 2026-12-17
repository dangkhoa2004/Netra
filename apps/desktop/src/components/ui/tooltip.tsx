import { Tooltip as T } from 'radix-ui'
import type { ReactNode } from 'react'

export const TooltipProvider = ({ children }: { children: ReactNode }) => (
  <T.Provider delayDuration={300} skipDelayDuration={100}>
    {children}
  </T.Provider>
)

/** Hover/focus tooltip. The trigger must be focusable (button, link, or tabIndex=0). */
export function Tooltip({
  content,
  children,
  side = 'top',
}: {
  content: ReactNode
  children: ReactNode
  side?: 'top' | 'bottom' | 'left' | 'right'
}) {
  return (
    <T.Root>
      <T.Trigger asChild>{children}</T.Trigger>
      <T.Portal>
        <T.Content
          side={side}
          sideOffset={6}
          className="z-50 max-w-xs rounded-md border border-border bg-elevated px-2.5 py-1.5 text-[12px] text-fg shadow-lg shadow-black/30"
        >
          {content}
          <T.Arrow className="fill-elevated" />
        </T.Content>
      </T.Portal>
    </T.Root>
  )
}
