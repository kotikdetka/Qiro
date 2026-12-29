// The trusted shell around a Telegram mini app.
//
// This page runs in two modes inside one window:
// 1. Base chrome (`?overlay=1` absent): renders `#header`, `#stage` (`#loading`
//    and `#error`), `#footer`, and `#toast`. Reports header/footer layout
//    bounds (`{ t: "layout", top, bottom }`) so Rust places the sibling bot
//    WebView at `(0, top, W, H - top - bottom)`.
// 2. Transparent overlay (`?overlay=1`): renders only `#menu` and
//    `#popup-backdrop` over a transparent background and notifies Rust via
//    `{ t: "overlay", open }` so the overlay WebView is visible only while open.
//
// Rust drives both views through `window.__qiroShell.command(cmd)`.
(function () {
  'use strict';

  const isOverlay = new URLSearchParams(window.location.search).get('overlay') === '1';

  const $ = (id) => document.getElementById(id);
  const header = $('header');
  const stage = $('stage');
  const loading = $('loading');
  const errorEl = $('error');
  const errorMessageEl = $('error-message');
  const errorReloadButton = $('error-reload');
  const errorOpenButton = $('error-open');
  const titleEl = $('title');
  const avatarImg = $('avatar-img');
  const avatarLetter = $('avatar-letter');
  const backButton = $('back');
  const menuButton = $('menu-button');
  const closeButton = $('close');
  const footer = $('footer');
  const buttonsEl = $('buttons');
  const menu = $('menu');
  const popupBackdrop = $('popup-backdrop');
  const popupTitle = $('popup-title');
  const popupMessage = $('popup-message');
  const popupButtons = $('popup-buttons');
  const toastEl = $('toast');

  const state = {
    theme: null,
    headerColor: '',
    backgroundColor: '',
    bottomBarColor: '',
    menu: [],
    popup: null,
    main: null,
    secondary: null,
    toastTimer: null,
    overlayOpen: false,
    lastLayout: null,
  };

  if (isOverlay) {
    document.documentElement.classList.add('overlay-mode');
    header.hidden = true;
    stage.hidden = true;
    footer.hidden = true;
    toastEl.hidden = true;
  }

  function ipc(message) {
    if (window.ipc && typeof window.ipc.postMessage === 'function') {
      window.ipc.postMessage(JSON.stringify(message));
    }
  }

  function shellEvent(event) {
    ipc({ t: 'shell', event: event });
  }

  function shellInternal(kind) {
    ipc({ t: 'shell_internal', kind: kind });
  }

  function bridgeEvent(eventName) {
    ipc({ t: 'bridge_event', event: String(eventName) });
  }

  function reportLayout(onlyIfChanged) {
    if (isOverlay) {
      return;
    }
    const top = header.hidden ? 0 : Math.max(0, Math.round(header.getBoundingClientRect().bottom));
    const bottom = footer.hidden ? 0 : Math.max(0, Math.round(footer.getBoundingClientRect().height));
    if (onlyIfChanged && state.lastLayout && state.lastLayout.top === top && state.lastLayout.bottom === bottom) {
      return;
    }
    state.lastLayout = { top: top, bottom: bottom };
    ipc({ t: 'layout', top: top, bottom: bottom });
  }

  function syncOverlay() {
    if (!isOverlay) {
      return;
    }
    const open = Boolean(state.popup) || !menu.hidden;
    if (open !== state.overlayOpen) {
      state.overlayOpen = open;
      ipc({ t: 'overlay', open: open });
    }
  }

  function focusActiveOverlay() {
    if (!isOverlay) {
      return;
    }
    if (state.popup) {
      const first = popupButtons.querySelector('.popup-button:last-child');
      if (first) {
        first.focus();
      }
      return;
    }
    if (!menu.hidden) {
      const first = menu.querySelector('.menu-item');
      if (first) {
        first.focus();
      }
    }
  }

  // Theme -------------------------------------------------------------------

  function isHex(color) {
    return typeof color === 'string' && /^#[0-9a-fA-F]{6}$/.test(color);
  }

  // Whether text on `color` is black (Rec. 709 luma), as Telegram picks it.
  function isLight(color) {
    const part = (at) => parseInt(color.slice(at, at + 2), 16);
    return (0.2126 * part(1) + 0.7152 * part(3) + 0.0722 * part(5)) / 255 > 0.5;
  }

  // The app paints this part itself, so the theme's text may not show on it:
  // the part takes its text, hints and lines from the colour. No colour: the
  // theme's own again.
  function readableOn(part, color) {
    const own = isHex(color);
    const text = own && isLight(color) ? '#000000' : '#ffffff';
    const mix = (percent) => 'color-mix(in srgb, ' + text + ' ' + percent + '%, ' + color + ')';
    const set = (name, value) => (own
      ? part.style.setProperty(name, value) : part.style.removeProperty(name));
    set('--bg', color);
    set('--text', text);
    set('--hint', mix(60));
    set('--secondary-bg', mix(8));
    set('--section-separator', mix(12));
  }

  function applyTheme() {
    const t = state.theme;
    if (!t) {
      return;
    }
    const root = document.documentElement.style;
    const set = (name, value, fallback) => root.setProperty(name, isHex(value) ? value : fallback);
    set('--bg', state.backgroundColor || t.bg_color, '#ffffff');
    set('--secondary-bg', t.secondary_bg_color, '#f1f3f5');
    set('--header-bg', state.headerColor || state.backgroundColor || t.header_bg_color, '#ffffff');
    set('--bottom-bar-bg', state.bottomBarColor || state.backgroundColor || t.bottom_bar_bg_color, '#ffffff');
    set('--section-separator', t.section_separator_color, '#e1e4e8');
    set('--text', t.text_color, '#0f1419');
    set('--hint', t.hint_color, '#6b7280');
    set('--link', t.link_color, '#2563eb');
    set('--accent', t.accent_text_color, '#2563eb');
    set('--button', t.button_color, '#2563eb');
    set('--button-text', t.button_text_color, '#ffffff');
    set('--destructive', t.destructive_text_color, '#dc2626');
    const scheme = t.color_scheme === 'dark' ? 'dark' : 'light';
    set('--menu-bg', scheme === 'light' && t.bg_color,
      'color-mix(in srgb, var(--text) 7%, var(--secondary-bg))');
    if (isOverlay) {
      menu.style.colorScheme = scheme;
      popupBackdrop.style.colorScheme = scheme;
    } else {
      root.colorScheme = scheme;
      readableOn(header, state.headerColor || state.backgroundColor);
      readableOn($('stage'), state.backgroundColor);
      readableOn(footer, state.bottomBarColor || state.backgroundColor);
    }
  }

  // Chrome ------------------------------------------------------------------

  function setTitle(title) {
    titleEl.textContent = title || '';
    avatarLetter.textContent = Array.from((title || '').trim())[0] || '';
    document.title = title || 'Mini app';
  }

  function showLoadingState() {
    if (isOverlay) {
      return;
    }
    errorEl.hidden = true;
    loading.hidden = false;
  }

  function showErrorState(message) {
    if (isOverlay) {
      return;
    }
    loading.hidden = true;
    errorMessageEl.textContent = typeof message === 'string' ? message : '';
    errorEl.hidden = false;
  }

  // Menu (overlay mode) -----------------------------------------------------

  function renderMenu() {
    menu.replaceChildren();
    state.menu.forEach((item, index) => {
      if (item.id === '-') {
        const sep = document.createElement('div');
        sep.className = 'menu-separator';
        menu.appendChild(sep);
        return;
      }
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'menu-item' + (item.attention ? ' attention' : '');
      button.setAttribute('role', 'menuitem');
      button.textContent = item.label;
      button.dataset.index = String(index);
      button.dataset.id = item.id;
      button.addEventListener('click', function () {
        closeMenu();
        if (item.id === 'settings') {
          bridgeEvent('settings_button_pressed');
          return;
        }
        if (item.id === 'reload') {
          shellInternal('reload');
        }
        shellEvent({ kind: 'menu', id: item.id });
      });
      menu.appendChild(button);
    });
  }

  function openMenu() {
    if (!isOverlay || !state.menu.length || state.popup) {
      return;
    }
    renderMenu();
    menu.hidden = false;
    syncOverlay();
    const first = menu.querySelector('.menu-item');
    if (first) {
      first.focus();
    }
  }

  function closeMenu() {
    if (menu.hidden) {
      return;
    }
    menu.hidden = true;
    syncOverlay();
  }

  menuButton.setAttribute('aria-expanded', 'false');

  menuButton.addEventListener('click', function () {
    if (!isOverlay) {
      shellInternal('open_menu');
    }
  });

  // Focus rings show only while the keyboard is in use (page.css `html.keys`).
  document.addEventListener('keydown', function (event) {
    // Not for a shortcut: a screenshot key would ring the menu's first item.
    if (/^(Tab|Arrow)/.test(event.key)) {
      document.documentElement.classList.add('keys');
    }
  }, true);

  document.addEventListener('mousedown', function (event) {
    document.documentElement.classList.remove('keys');
    if (isOverlay && !menu.hidden && !menu.contains(event.target)) {
      closeMenu();
    }
  });

  closeButton.addEventListener('click', function () {
    if (!isOverlay) {
      shellEvent({ kind: 'close', force: false });
    }
  });

  backButton.addEventListener('click', function () {
    if (!isOverlay) {
      bridgeEvent('back_button_pressed');
    }
  });

  errorReloadButton.addEventListener('click', function () {
    if (!isOverlay) {
      showLoadingState();
      shellInternal('reload');
    }
  });

  errorOpenButton.addEventListener('click', function () {
    if (!isOverlay) {
      shellInternal('open_external');
    }
  });

  // Bottom buttons (base mode) ----------------------------------------------

  function makeBottomButton(spec, id, eventName) {
    const button = document.createElement('button');
    button.type = 'button';
    button.id = id;
    button.className = 'bottom-button' + (spec.progress ? ' progress' : '') + (spec.shine ? ' shine' : '');
    button.disabled = !spec.active || !!spec.progress;
    if (isHex(spec.color)) {
      button.style.background = spec.color;
    }
    if (isHex(spec.text_color)) {
      button.style.color = spec.text_color;
    }
    const label = document.createElement('span');
    label.className = 'label';
    label.textContent = spec.text || '';
    button.appendChild(label);
    button.addEventListener('click', function () {
      if (!button.disabled) {
        bridgeEvent(eventName);
      }
    });
    return button;
  }

  function renderButtons() {
    if (isOverlay) {
      return;
    }
    buttonsEl.replaceChildren();
    const main = state.main && state.main.visible ? state.main : null;
    const secondary = state.secondary && state.secondary.visible ? state.secondary : null;
    if (!main && !secondary) {
      footer.hidden = true;
      reportLayout();
      return;
    }
    const position = secondary ? (secondary.position || 'left') : 'left';
    buttonsEl.className = position === 'top' || position === 'bottom' ? 'vertical' : '';
    const mainButton = main ? makeBottomButton(main, 'main-button', 'main_button_pressed') : null;
    const secondaryButton = secondary ? makeBottomButton(secondary, 'secondary-button', 'secondary_button_pressed') : null;
    const order = position === 'left' || position === 'top'
      ? [secondaryButton, mainButton]
      : [mainButton, secondaryButton];
    order.forEach((button) => button && buttonsEl.appendChild(button));
    footer.hidden = false;
    reportLayout();
  }

  // Popups (overlay mode) ---------------------------------------------------

  function showPopup(popup) {
    if (!isOverlay || !popup || typeof popup !== 'object') {
      return;
    }
    menu.hidden = true;
    state.popup = popup;
    popupTitle.textContent = popup.title || '';
    popupMessage.textContent = popup.message || '';
    popupButtons.replaceChildren();
    (popup.buttons || []).forEach((spec) => {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 'popup-button' + (spec.kind === 'destructive' ? ' destructive' : '');
      button.textContent = spec.text;
      button.addEventListener('click', () => closePopup(spec.id));
      popupButtons.appendChild(button);
    });
    popupBackdrop.hidden = false;
    syncOverlay();
    const first = popupButtons.querySelector('.popup-button:last-child');
    if (first) {
      first.focus();
    }
  }

  function closePopup(buttonId) {
    const popup = state.popup;
    if (!popup) {
      return;
    }
    state.popup = null;
    popupBackdrop.hidden = true;
    syncOverlay();
    shellEvent({ kind: 'popup_closed', id: popup.id, button: buttonId || '' });
  }

  function closeOverlays() {
    if (!isOverlay) {
      return;
    }
    if (state.popup) {
      closePopup('');
    }
    if (!menu.hidden) {
      menu.hidden = true;
    }
    syncOverlay();
  }

  popupBackdrop.addEventListener('mousedown', function (event) {
    if (isOverlay && event.target === popupBackdrop) {
      closePopup('');
    }
  });

  document.addEventListener('keydown', function (event) {
    if (event.key !== 'Escape') {
      return;
    }
    if (isOverlay) {
      if (state.popup) {
        closePopup('');
      } else if (!menu.hidden) {
        closeMenu();
      }
      return;
    }
    shellEvent({ kind: 'close', force: false });
  });

  // Toast (base mode) -------------------------------------------------------

  function toast(text) {
    if (isOverlay || !text) {
      return;
    }
    toastEl.textContent = text;
    toastEl.hidden = false;
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => { toastEl.hidden = true; }, 2800);
  }

  // Commands from Qiro / Rust ----------------------------------------------

  function command(cmd) {
    if (!cmd || typeof cmd !== 'object') {
      return;
    }
    switch (cmd.kind) {
      case 'load':
        state.theme = cmd.theme || state.theme;
        state.headerColor = '';
        state.backgroundColor = '';
        state.bottomBarColor = '';
        applyTheme();
        state.menu = Array.isArray(cmd.menu) ? cmd.menu : [];
        if (isOverlay) {
          closeOverlays();
        } else {
          state.main = null;
          state.secondary = null;
          renderButtons();
          backButton.hidden = true;
          clearTimeout(state.toastTimer);
          toastEl.hidden = true;
          menuButton.setAttribute('aria-expanded', 'false');
          setTitle(cmd.title);
          showLoadingState();
          reportLayout();
        }
        break;
      case 'set_title':
        if (!isOverlay) {
          setTitle(cmd.title);
        }
        break;
      case 'set_theme':
        state.theme = cmd.theme;
        applyTheme();
        break;
      case 'set_menu':
        state.menu = Array.isArray(cmd.menu) ? cmd.menu : [];
        if (isOverlay && !menu.hidden) {
          if (state.menu.length) {
            renderMenu();
          } else {
            closeMenu();
          }
        }
        break;
      case 'main_button':
        state.main = cmd.button;
        renderButtons();
        break;
      case 'secondary_button':
        state.secondary = cmd.button;
        renderButtons();
        break;
      case 'back_button':
        if (!isOverlay) {
          backButton.hidden = !cmd.visible;
        }
        break;
      case 'header_color':
        state.headerColor = isHex(cmd.color) ? cmd.color : '';
        applyTheme();
        break;
      case 'background_color':
        state.backgroundColor = isHex(cmd.color) ? cmd.color : '';
        applyTheme();
        break;
      case 'bottom_bar_color':
        state.bottomBarColor = isHex(cmd.color) ? cmd.color : '';
        applyTheme();
        break;
      case 'closing_confirmation':
        // Qiro keeps the flag; the close path asks it first.
        break;
      case 'show_popup':
        showPopup(cmd.popup);
        break;
      case 'toast':
        toast(cmd.text);
        break;
      case 'reload':
        if (isOverlay) {
          closeOverlays();
        } else {
          showLoadingState();
        }
        break;
      case 'loading':
        if (!isOverlay) {
          if (cmd.visible) {
            showLoadingState();
          } else {
            loading.hidden = true;
          }
        }
        break;
      case 'load_error':
        showErrorState(cmd.message);
        break;
      case 'open_menu':
        openMenu();
        break;
      case 'menu_expanded':
        if (!isOverlay) {
          menuButton.setAttribute('aria-expanded', cmd.open ? 'true' : 'false');
        }
        break;
      default:
        break;
    }
  }

  let resizeRaf = 0;
  window.addEventListener('resize', function () {
    if (isOverlay) {
      return;
    }
    if (resizeRaf) {
      cancelAnimationFrame(resizeRaf);
    }
    resizeRaf = requestAnimationFrame(function () {
      resizeRaf = 0;
      reportLayout();
    });
  });

  window.addEventListener('load', function () {
    reportLayout(true);
  });

  document.addEventListener('contextmenu', function (event) {
    event.preventDefault();
  });

  window.addEventListener('focus', focusActiveOverlay);

  window.__qiroShell = { command: command };
  if (!isOverlay) {
    header.hidden = false;
    // The bot's userpic, served by the helper when Qiro passed one.
    const showAvatar = function () { avatarImg.hidden = !avatarImg.naturalWidth; };
    avatarImg.addEventListener('load', showAvatar);
    if (avatarImg.complete) {
      showAvatar();
    }
    // The header is the window's title bar: a press on its empty part
    // moves the window (frameless window).
    header.addEventListener('mousedown', function (event) {
      if (event.button === 0 && !event.target.closest('button')) {
        event.preventDefault();
        shellInternal('drag_window');
      }
    });
  }
  ipc({ t: 'shell_ready' });
  reportLayout();
})();
