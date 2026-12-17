import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { App } from './app/App'
import '@fontsource/be-vietnam-pro/400.css'
import '@fontsource/be-vietnam-pro/500.css'
import '@fontsource/be-vietnam-pro/600.css'
import '@fontsource/be-vietnam-pro/700.css'
import './styles/index.css'

// Safety net for the language-switch entrance (set by public/boot.js): even if
// animation frames are paused (minimized/hidden window), never leave the UI
// invisible — drop the effect once it has had time to finish.
if (document.documentElement.dataset.enter) {
  window.setTimeout(() => delete document.documentElement.dataset.enter, 700)
}

const root = document.getElementById('root')
if (!root) throw new Error('#root missing')

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
