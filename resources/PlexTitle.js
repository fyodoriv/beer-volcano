// Read visible headings only. No listeners, stored state or link to the app.
// The host checks the local Plex URL before and after this one-shot read.
(() => {
  const shown = element => element.getClientRects().length && !element.closest('[hidden],[aria-hidden="true"]');
  const visible = selector => [...document.querySelectorAll(selector)].filter(shown);
  const main = visible('[data-testid="preplay-mainTitle"],[class*="PrePlayPrimaryTitle-primaryTitle"]:not([class*="PrePlaySecondaryTitle"])');
  const secondary = visible('[data-testid="preplay-secondTitle"],[class*="PrePlaySecondaryTitle-secondaryTitle"]');
  // Discover and some narrow layouts use a heading instead of the desktop title.
  const headings = main.length ? main : /\/(details|movie|show|season|episode)(?:[/?]|$)/i.test(location.hash)
    ? visible('[role="dialog"] h1,main h1,[role="main"] h1') : [];
  const text = element => (element?.innerText || '').replace(/\s+/g,' ').trim();
  if (headings.length !== 1) return null;
  const first = headings[0];
  const left = first.querySelector('[class*="PrePlayLeftTitle"],[data-testid="metadataTitleLink"]');
  let title = text(left || first);
  const sub = text(secondary[0]);
  const season = Number((sub.match(/\b(?:season\s*|s)(\d{1,4})(?:\b|e\d)/i) || [])[1]) || null;
  const year = Number((sub.match(/\b(?:18|19|20)\d{2}\b/) || [])[0]) || null;
  if (!title || title.length > 140) return null;
  return {title, year:season ? null : year, season};
})()
