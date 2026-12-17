import { useEffect } from 'react'
import { useUi } from '../stores/ui'

/** Applies theme + density to <html>; "system" follows Windows live. */
export function ThemeEffect() {
  const theme = useUi((s) => s.theme)
  const density = useUi((s) => s.density)

  useEffect(() => {
    const root = document.documentElement
    const mq = window.matchMedia('(prefers-color-scheme: light)')
    const apply = () => {
      const resolved = theme === 'system' ? (mq.matches ? 'light' : 'dark') : theme
      root.dataset.theme = resolved
      root.style.colorScheme = resolved
    }
    apply()
    if (theme !== 'system') return
    mq.addEventListener('change', apply)
    return () => mq.removeEventListener('change', apply)
  }, [theme])

  useEffect(() => {
    document.documentElement.dataset.density = density
  }, [density])

  return null
}
