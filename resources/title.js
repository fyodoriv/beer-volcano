// Runs in an isolated WebKit content world. Only read the visible heading and year.
(()=>{
 const findTitle=()=>{
  const route=location.hash+location.pathname;
  if(!/details|discover\/(movie|show)|\/movie\/|\/show\//i.test(route))return null;
  return [...document.querySelectorAll('main h1,[data-testid="preplay-title"],[class*="PrePlay"] h1,[class*="PrePlayTitle"],h1')].find(el=>el.offsetWidth&&el.textContent.trim()&&el.textContent.trim().length<=140)
 };
 function refresh(){
  const title=findTitle(),old=document.getElementById('ps-request');
  if(!title){old?.remove();return}
  if(old&&old.previousElementSibling===title)return;
  old?.remove();
  const b=document.createElement('button');b.id='ps-request';b.type='button';b.textContent='＋ Request';
  b.style.cssText='display:inline-flex;align-items:center;justify-content:center;min-height:44px;margin:8px 0;padding:8px 16px;background:#ffc261;color:#211703;border:0;border-radius:23px;font:600 15px -apple-system,sans-serif;cursor:pointer;transition:filter .15s';
  b.onmouseenter=()=>b.style.filter='brightness(1.13)';
  b.onmouseleave=()=>b.style.filter='';
  b.onmousedown=()=>b.style.filter='brightness(.8)';
  b.onmouseup=()=>b.style.filter='';
  b.onclick=e=>{
   if(!e.isTrusted||findTitle()!==title)return;
   e.preventDefault();e.stopPropagation();
   const context=title.parentElement?.parentElement?.innerText||'';
   const year=Number(context.match(/\b(?:19|20)[0-9]{2}\b/)?.[0]||0);
   window.webkit.messageHandlers.titleRequest.postMessage({term:title.innerText.trim().slice(0,140),year})
  };
  title.after(b)
 }
 refresh();setInterval(refresh,1200)
})()
