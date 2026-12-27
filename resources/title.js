// The isolated WebKit world owns the current page selection until navigation.
(()=>{
 const primary='[class*="PrePlayPrimaryTitle-primaryTitle"],[data-testid="preplay-title"],[class*="PrePlayTitle"]';
 let bound,button,selection;
 const visible=e=>e.getClientRects().length&&getComputedStyle(e).visibility!=='hidden'&&e.innerText?.trim()&&e.innerText.trim().length<=140;
 function title(){
  if(!/details|discover\/(movie|show)|\/movie\/|\/show\//i.test(location.hash+location.pathname))return null;
  const main=[...document.querySelectorAll(primary)].find(visible);
  if(main)return main;
  return [...document.querySelectorAll('[class*="PrePlayMetadata"] h1,main h1,[role="main"] h1,h1')].find(visible)||null
 }
 function describe(el){
  const term=el.innerText.trim().split('\n')[0].trim();
  const area=el.closest('[class*="PrePlayMetadata-container"],[class*="PrePlayMetadataInnerContent"],[data-testid="preplay"]')||el.parentElement;
  const metadata=area.querySelector('[data-testid="year"],[class*="PrePlaySecondaryTitle"],time')?.innerText||area.innerText.replace(el.innerText,'');
  const years=[...new Set(metadata.match(/\b(?:18[89]|19\d|20\d)\d\b/g)||[])];
  const show=/\bseasons?\b|\bepisodes?\b|\bTV show\b/i.test(area.innerText);
  return {term,year:years.length===1?Number(years[0]):0,show}
 }
 function render(label){
  if(!button)return;
  button.textContent=label||'↓  Download';
  button.setAttribute('aria-label',(label||'Download')+' · '+bound.innerText.trim().slice(0,140));
 }
 function matches(token){
  if(!selection||selection.token!==token||selection.href!==location.href||bound!==title())return false;
  const now=describe(bound);
  return selection.term===now.term&&selection.year===now.year
 }
 window.psCheckTitle=matches;
 window.psSetProgress=(token,label)=>{if(matches(token))render(label)};
 function refresh(){
  const el=title();
  if(!el){button?.remove();button=null;bound=null;selection=null;return}
  if(button?.isConnected&&bound===el){
   if(selection&&!matches(selection.token)){selection=null;render()}
   return
  }
  button?.remove();bound=el;
  const b=document.createElement('button');
  button=b;b.id='ps-request';b.type='button';
  b.style.cssText='display:inline-flex;align-items:center;justify-content:center;min-height:44px;margin:6px 8px 6px 0;padding:9px 18px;background:#ffc261;color:#211703;border:0;border-radius:24px;font:650 15px -apple-system,sans-serif;line-height:1.35;cursor:pointer;transition:filter .15s;white-space:nowrap;flex-shrink:0';
  b.onmouseenter=()=>b.style.filter='brightness(1.1)';
  b.onmouseleave=()=>b.style.filter='';
  b.onfocus=()=>b.style.outline='3px solid white';
  b.onblur=()=>b.style.outline='';
  b.onmousedown=()=>b.style.filter='brightness(.83)';
  b.onmouseup=()=>b.style.filter='';
  b.onclick=e=>{
   if(!e.isTrusted||title()!==el||b!==button)return;
   e.preventDefault();e.stopPropagation();
   const data=describe(el);
   if(!data.term)return;
   if(selection&&matches(selection.token)&&Date.now()-selection.at<1500)return;
   const token=crypto.randomUUID();
   selection={...data,token,href:location.href,at:Date.now()};
   render('Checking…');
   window.webkit.messageHandlers.titleRequest.postMessage({...data,token})
  };
  const anchor=el.closest('h1,a,button')||el;
  anchor.after(b);render();
 }
 refresh();
 const observer=new MutationObserver(()=>{if(!button?.isConnected||!bound?.isConnected)refresh()});
 observer.observe(document.body||document.documentElement,{childList:true,subtree:true});
 window.addEventListener('hashchange',()=>{selection=null;render();refresh()});
 setInterval(refresh,1000)
})()
