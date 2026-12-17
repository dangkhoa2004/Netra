import { useRouteError } from 'react-router'
import { t } from '../lib/i18n'

export function RouteError() {
  const err = useRouteError()
  const message = err instanceof Error ? err.message : t('Unknown error')
  return (
    <div role="alert" className="m-8 glass rounded-card border-danger/40 p-6">
      <h1 className="mb-2 text-lg font-semibold text-danger">{t('Something went wrong')}</h1>
      <p className="mb-4 text-fg-2">{message}</p>
      <button
        type="button"
        onClick={() => window.location.reload()}
        className="rounded-md bg-elevated px-3 py-1.5 hover:bg-border"
      >
        Reload
      </button>
    </div>
  )
}
