// Runs before any CSS or app code (classic, render-blocking script; CSP allows
// 'self'). It applies the saved theme so the very first frame already has the
// right background: no white/flash frame on start-up or language reloads.
;(function () {
  var theme = 'dark'
  try {
    var s = JSON.parse(localStorage.getItem('netra.ui') || '{}').state || {}
    theme = s.theme === 'light' ? 'light' : s.theme === 'system' && matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark'
    if (s.accent) document.documentElement.dataset.accent = s.accent
    // Set by the language switch just before reloading: play the entrance.
    if (sessionStorage.getItem('netra.relang') === '1') {
      sessionStorage.removeItem('netra.relang')
      document.documentElement.dataset.enter = 'relang'
    }
  } catch (e) {
    /* storage unavailable: keep defaults */
  }
  document.documentElement.dataset.theme = theme
  document.documentElement.style.colorScheme = theme
  document.documentElement.style.backgroundColor = theme === 'light' ? '#ECEAF6' : '#0A0910'
})()
