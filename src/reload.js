(() => {
  const key = "typdoc.scroll:" + location.pathname;
  const scroll = sessionStorage.getItem(key);
  if (scroll !== null) {
    sessionStorage.removeItem(key);
    addEventListener("load", () => requestAnimationFrame(() => scrollTo(0, Number(scroll))));
  }
  const message = document.createElement("pre");
  message.style.cssText = "position:fixed;bottom:0;left:0;right:0;max-height:40vh;overflow:auto;white-space:pre-wrap;background:#451721;color:white;padding:16px;margin:0;z-index:9999";
  message.hidden = true;
  document.body.append(message);
  async function check() {
    try {
      const state = await (await fetch("/__typdoc_status", {cache:"no-store"})).json();
      if (state.revision !== REVISION) {
        sessionStorage.setItem(key, scrollY);
        location.reload();
        return;
      }
      message.hidden = !state.error;
      message.textContent = state.error || "";
    } catch { /* Reconnect when the preview server returns. */ }
    setTimeout(check, 350);
  }
  check();
})();
