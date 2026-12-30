// This local Plex document only owns a button and a one-shot intent to open
// the picker. No app data or request handler enters the Plex page.
(() => {
  const shown = element => element.getClientRects().length && !element.closest('[hidden],[aria-hidden="true"]');
  const visible = selector => [...document.querySelectorAll(selector)].filter(shown);
  const main = visible('[data-testid="preplay-mainTitle"],[class*="PrePlayPrimaryTitle-primaryTitle"]:not([class*="PrePlaySecondaryTitle"])');
  const secondary = visible('[data-testid="preplay-secondTitle"],[class*="PrePlaySecondaryTitle-secondaryTitle"]');
  // Discover and some narrow layouts use a heading instead of the desktop title.
  const headings = main.length ? main : /\/(details|movie|show|season|episode)(?:[/?]|$)/i.test(location.hash)
    ? visible('[role="dialog"] h1,main h1,[role="main"] h1') : [];
  const text = element => (element?.innerText || '').replace(/\s+/g,' ').trim();
  let button = document.getElementById('bv-title-download');
  const clear = () => {button?.remove(); return null};
  if (headings.length !== 1 || document.fullscreenElement) return clear();
  const first = headings[0];
  const left = first.querySelector('[class*="PrePlayLeftTitle"],[data-testid="metadataTitleLink"]');
  let title = text(left || first);
  const sub = text(secondary[0]);
  const season = Number((sub.match(/\b(?:season\s*|s)(\d{1,4})(?:\b|e\d)/i) || [])[1]) || null;
  const episode = season ? Number((sub.match(/(?:\bepisode\s*|\be|s\d{1,4}e)(\d{1,4})\b/i) || [])[1]) || null : null;
  const year = Number((sub.match(/\b(?:18|19|20)\d{2}\b/) || [])[0]) || null;
  if (!title || title.length > 140) return clear();
  const play = visible('[data-testid="preplay-play"]');
  const anchor = (play.length === 1 && play[0].closest('a,button,[role="button"]')) || first.closest('a,button,h1') || first;
  const item = {title, year:season ? null : year, season, episode};
  const key = JSON.stringify(item);
  if (button?.previousElementSibling !== anchor || button?.bvTitle !== key || !button.bvCurrent?.()) {
    clear();
    button = document.createElement('button');
    button.id = 'bv-title-download';
    button.type = 'button';
    button.bvTitle = key;
    button.textContent = '↓ Download';
    button.setAttribute('aria-label','Download options for '+title);
    button.style.cssText = 'display:inline-flex;align-items:center;justify-content:center;min-height:44px;padding:8px 16px;margin:4px 8px;flex:none;white-space:nowrap;border:1px solid #ffffff40;border-radius:8px;background:#252529;color:white;font:600 15px system-ui;cursor:pointer;transition:background .15s,color .15s';
    button.onmouseenter = button.onfocus = () => {button.style.background='#ffbf33';button.style.color='#171717'};
    button.onmouseleave = button.onblur = () => {button.style.background='#252529';button.style.color='white'};
    button.onpointerdown = () => button.style.background='#d69814';
    button.onpointerup = button.onmouseenter;
    const page = location.href;
    button.bvCurrent = () => page === location.href;
    button.onclick = event => {
      event.preventDefault();
      event.stopPropagation();
      if (!event.isTrusted || page !== location.href) return;
      button.bvOpen = true;
      button.textContent = 'Opening…';
    };
    anchor.after(button);
  }
  if (button.bvOpen === true) {
    button.bvOpen = false;
    button.textContent = '↓ Download';
    item.openPicker = true;
  }
  return item;
})()
