(async () => {
  const url = new URL(location.href);
  url.pathname = url.pathname.replace(/(?:[^/]+\.html)?$/, name => (name || "index.html").slice(0,-5) + ".figures.json.gz");
  const response = await fetch(url);
  if (!response.ok) throw Error(response.statusText);
  const blob = await response.blob();
  const bytes = new Uint8Array(await blob.slice(0,2).arrayBuffer());
  const data = bytes[0] === 31 && bytes[1] === 139
    ? await new Response(blob.stream().pipeThrough(new DecompressionStream("gzip"))).json()
    : JSON.parse(await blob.text());
  const shared = document.createElementNS("http://www.w3.org/2000/svg","svg");
  shared.style.cssText = "position:absolute;width:0;height:0";
  shared.setAttribute("aria-hidden","true");
  shared.innerHTML = "<defs>" + data.symbols + "</defs>";
  document.body.prepend(shared);
  for (const slot of document.querySelectorAll("svg[data-illustration]"))
    slot.innerHTML = data.figures[slot.dataset.illustration];
})().catch(error => {
  console.error(error);
  for (const slot of document.querySelectorAll("svg[data-illustration]"))
    slot.replaceWith("Illustration unavailable. Please open the PDF.");
});
