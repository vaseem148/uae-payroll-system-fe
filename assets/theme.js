// Before the first paint: the theme the person chose on this device, or the one of the system. Language is never read
// here: the app opens in English unless the address starts with /ar.
;(function () {
  var saved = null
  try {
    saved = localStorage.getItem('ratib.theme')
  } catch (e) {}
  var dark = saved ? saved === 'dark' : window.matchMedia('(prefers-color-scheme: dark)').matches
  document.documentElement.dataset.theme = dark ? 'dark' : 'light'
  if (location.pathname === '/ar' || location.pathname.indexOf('/ar/') === 0) {
    document.documentElement.lang = 'ar'
    document.documentElement.dir = 'rtl'
  }
  // The app did not arrive (no network, a new version just now): say it, the page would stay empty for ever.
  function failed() {
    var boot = document.getElementById('boot')
    if (!boot) return
    boot.setAttribute('role', 'alert')
    boot.textContent =
      document.documentElement.lang === 'ar'
        ? 'تعذر فتح راتب. تحقق من الاتصال ثم أعد تحميل الصفحة.'
        : 'Ratib could not be opened. Check your connection, then reload the page.'
  }
  window.addEventListener('TrunkApplicationStartupFailed', failed)
  window.addEventListener(
    'error',
    function (e) {
      if (e.target && e.target.tagName === 'SCRIPT') failed()
    },
    true,
  )
})()
