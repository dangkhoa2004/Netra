import { useEffect } from 'react'
import noelButton from '../assets/christmas/button-red.webp'
import { lang } from '../lib/i18n'
import { useUi } from '../stores/ui'

/** Applies theme + density to <html>; "system" follows Windows live. */
export function ThemeEffect() {
  const theme = useUi((s) => s.theme)
  const density = useUi((s) => s.density)
  const accent = useUi((s) => s.accent)
  const season = useUi((s) => s.season)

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

  useEffect(() => {
    document.documentElement.dataset.accent = accent
  }, [accent])

  useEffect(() => {
    const root = document.documentElement
    if (season === 'christmas') {
      root.dataset.christmas = ''
      root.style.setProperty('--noel-button', `url("${noelButton}")`)
    } else {
      delete root.dataset.christmas
    }
  }, [season])

  useEffect(() => {
    document.documentElement.lang = lang === 'zh' ? 'zh-CN' : lang
  }, [])

  return null
}
