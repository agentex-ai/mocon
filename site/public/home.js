const THEME_KEY = 'mocon-theme'
const root = document.documentElement
const themeColorMeta = document.querySelector('meta[name="theme-color"]')
const darkQuery = window.matchMedia('(prefers-color-scheme: dark)')

function applyTheme(mode) {
  const dark = mode === 'dark'
  if (dark) root.setAttribute('data-theme', 'dark')
  else root.removeAttribute('data-theme')
  if (themeColorMeta) themeColorMeta.setAttribute('content', dark ? '#161817' : '#ffffff')
}

const savedTheme = (() => {
  try { return localStorage.getItem(THEME_KEY) } catch { return null }
})()
applyTheme(savedTheme || (darkQuery.matches ? 'dark' : 'light'))

document.querySelectorAll('[data-theme-toggle]').forEach((button) => {
  button.addEventListener('click', () => {
    const next = root.getAttribute('data-theme') === 'dark' ? 'light' : 'dark'
    applyTheme(next)
    try { localStorage.setItem(THEME_KEY, next) } catch { }
  })
})

darkQuery.addEventListener('change', (event) => {
  try {
    if (!localStorage.getItem(THEME_KEY)) applyTheme(event.matches ? 'dark' : 'light')
  } catch { }
})

// Sticky floating pill header on scroll
const header = document.querySelector('.header')
if (header) {
  const syncHeader = () => {
    header.classList.toggle('is-scrolled', window.scrollY > 36)
  }
  syncHeader()
  window.addEventListener('scroll', syncHeader, { passive: true })
}

// Auto-expand the installation guide when jumping to #start
const startDetails = document.querySelector('details.start')
function openStartIfTargeted() {
  if (startDetails && location.hash === '#start') startDetails.open = true
}
openStartIfTargeted()
window.addEventListener('hashchange', openStartIfTargeted)

// OS-aware split-pill download picker
document.querySelectorAll('[data-download-picker]').forEach((picker) => {
  const primary = picker.querySelector('[data-download-primary]')
  const toggle = picker.querySelector('[data-download-toggle]')
  const menu = picker.querySelector('[data-download-menu]')
  const items = [...picker.querySelectorAll('[data-platform]')]
  const note = picker.parentElement?.querySelector('[data-platform-caption]')

  const detectPlatform = () => {
    const ua = navigator.userAgent || ''
    if (/android/i.test(ua)) return 'android'
    if (/macintosh|mac os x/i.test(ua)) return 'macos'
    return 'windows'
  }

  const selectPlatform = (key) => {
    const match = items.find((item) => item.dataset.platform === key) || items[0]
    if (!match || !primary) return
    primary.href = match.href
    primary.textContent = match.dataset.primaryLabel || match.textContent.trim()
    if (note && match.dataset.caption) note.textContent = match.dataset.caption
    items.forEach((item) => item.classList.toggle('is-active', item === match))
  }

  selectPlatform(detectPlatform())

  if (toggle && menu) {
    const setOpen = (open) => {
      menu.hidden = !open
      toggle.setAttribute('aria-expanded', String(open))
      picker.classList.toggle('is-open', open)
    }

    toggle.addEventListener('click', (event) => {
      event.stopPropagation()
      setOpen(menu.hidden)
    })

    document.addEventListener('click', (event) => {
      if (!picker.contains(event.target)) setOpen(false)
    })

    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && !menu.hidden) {
        setOpen(false)
        toggle.focus()
      }
    })
  }
})

// Rotating hero accent phrase
const motion = window.matchMedia('(prefers-reduced-motion: no-preference)')
document.querySelectorAll('[data-rotate-words]').forEach((el) => {
  const words = (el.dataset.rotateWords || '').split('|').map((s) => s.trim()).filter(Boolean)
  if (words.length < 2 || !motion.matches) return
  let index = 0
  setInterval(() => {
    el.classList.add('is-swapping')
    setTimeout(() => {
      index = (index + 1) % words.length
      el.textContent = words[index]
      el.classList.remove('is-swapping')
    }, 220)
  }, 3200)
})

// Interactive Hero Workbench preview
document.querySelectorAll('[data-workbench]').forEach((bench) => {
  const deviceButtons = [...bench.querySelectorAll('[data-wb-device]')]
  const taskButtons = [...bench.querySelectorAll('[data-wb-task]')]
  const promptEl = bench.querySelector('[data-wb-prompt]')
  const statusEl = bench.querySelector('[data-wb-status]')
  const answerEl = bench.querySelector('[data-wb-answer]')
  const pathEl = bench.querySelector('[data-wb-path]')
  const thumbEl = bench.querySelector('[data-wb-thumb]')
  const linkEl = bench.querySelector('[data-wb-link]')
  const link2El = bench.querySelector('[data-wb-link-2]')

  deviceButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      deviceButtons.forEach((b) => {
        const active = b === btn
        b.classList.toggle('is-active', active)
        b.setAttribute('aria-pressed', String(active))
      })
      if (pathEl && btn.dataset.wbPath) pathEl.textContent = btn.dataset.wbPath
      if (statusEl && btn.dataset.wbStatus) statusEl.textContent = btn.dataset.wbStatus
    })
  })

  taskButtons.forEach((btn) => {
    btn.addEventListener('click', () => {
      taskButtons.forEach((b) => {
        const active = b === btn
        b.classList.toggle('is-active', active)
        b.setAttribute('aria-pressed', String(active))
      })
      if (promptEl && btn.dataset.wbPrompt) promptEl.textContent = btn.dataset.wbPrompt
      if (answerEl && btn.dataset.wbAnswer) answerEl.textContent = btn.dataset.wbAnswer
      if (statusEl && btn.dataset.wbTaskStatus) statusEl.textContent = btn.dataset.wbTaskStatus
      if (thumbEl && btn.dataset.wbThumb) {
        thumbEl.src = btn.dataset.wbThumb
        thumbEl.alt = btn.dataset.wbThumbAlt || ''
      }
      if (linkEl && btn.dataset.wbLink) {
        linkEl.href = btn.dataset.wbLink
        linkEl.textContent = btn.dataset.wbLinkText || ''
      }
      if (link2El) {
        if (btn.dataset.wbLink2) {
          link2El.href = btn.dataset.wbLink2
          link2El.textContent = btn.dataset.wbLink2Text || ''
          link2El.hidden = false
        } else {
          link2El.hidden = true
        }
      }
    })
  })
})

// Scenario category filter pills
document.querySelectorAll('[data-scene-filters]').forEach((bar) => {
  const buttons = [...bar.querySelectorAll('[data-scene-filter]')]
  const section = bar.closest('#scenarios')
  const cards = section ? [...section.querySelectorAll('.scenes > div')] : []
  if (!cards.length) return

  buttons.forEach((btn) => {
    btn.addEventListener('click', () => {
      const target = btn.dataset.sceneFilter
      buttons.forEach((b) => {
        const active = b === btn
        b.classList.toggle('is-active', active)
        b.setAttribute('aria-pressed', String(active))
      })
      cards.forEach((card) => {
        const match = target === 'all' || card.dataset.sceneCat === target
        card.hidden = !match
      })
      section.classList.toggle('is-filtered', target !== 'all')
    })
  })
})

// Scroll-triggered reveal animations
if (motion.matches && 'IntersectionObserver' in window) {
  const revealTargets = [...document.querySelectorAll('[data-reveal]')]
  if (revealTargets.length) {
    const revealObserver = new IntersectionObserver((entries) => {
      entries.forEach((entry) => {
        if (!entry.isIntersecting) return
        entry.target.classList.add('is-revealed')
        revealObserver.unobserve(entry.target)
      })
    }, { threshold: 0.12, rootMargin: '0px 0px -32px 0px' })
    revealTargets.forEach((el) => {
      el.classList.add('reveal-ready')
      revealObserver.observe(el)
    })
  }
}

const stage = document.querySelector('.app-stage')
const workspace = document.querySelector('#workspace')

// ponytail: play once per page with native intersection and CSS animations. Older browsers show the finished layout.
if (stage && workspace && motion.matches && 'IntersectionObserver' in window) {
  workspace.dataset.celebration = 'waiting'
  const observer = new IntersectionObserver(([entry]) => {
    if (entry.intersectionRatio < .55) return
    observer.disconnect()
    workspace.dataset.celebration = 'played'
    if (!motion.matches) return

    const confetti = stage.querySelector('.confetti')
    const colors = ['#34dfa6', '#f7ce76', '#f4a79b', '#a6dfed', '#f3f4e8']
    const reach = Math.min(stage.clientWidth * .48, 290)
    for (let index = 0; index < 28; index++) {
      const piece = document.createElement('i')
      const angle = Math.PI * (index + .5) / 28
      const distance = .52 + (index * 7 % 11) / 22
      piece.style.setProperty('--x', `${Math.cos(angle) * reach * distance}px`)
      piece.style.setProperty('--y', `${-Math.sin(angle) * (55 + distance * 57)}px`)
      piece.style.setProperty('--spin', `${index * 71 % 460 - 230}deg`)
      piece.style.setProperty('--color', colors[index % colors.length])
      piece.style.setProperty('--delay', `${1070 + index * 23 % 180}ms`)
      confetti.append(piece)
    }
  }, { threshold: .55 })
  observer.observe(stage)
}
