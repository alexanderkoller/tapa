// Run from the repository root after cargo build. No running server required.
const assert = require('node:assert/strict')
const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { chromium } = require('playwright')

function checkPrint(file) {
  const text = execFileSync('pdftotext', ['-layout', file, '-'], { encoding: 'utf8' })
  assert.equal(text.split('\f').filter(s => s.trim()).length, 1)
  assert.doesNotMatch(text, /GitHub|Issues|import|let hidden|color\.txt|\/\/ begin|\/\/ end/)
  const words = text.replace(/\s+/g, ' ')
  let cursor = 0
  for (const phrase of ['Color guide', '#paint()', 'Blue sample', '#2244cc',
    'Listing only', '#hidden + 1', 'Palette reference', 'Use these helpers to draw swatches.',
    'Draw a color swatch.', 'Parameters', 'Height of the swatch.', 'Default: 20pt']) {
    const at = words.indexOf(phrase, cursor)
    assert(at >= 0, 'Missing or misplaced ' + phrase + ' in ' + words)
    cursor = at + phrase.length
  }

  // At 72 dpi one point is one pixel. The 440pt text area fits the
  // desktop SVG at natural size. Its half-width swatch has 4pt margins.
  const ppm = execFileSync('pdftoppm', ['-r', '72', '-singlefile', file])
  const header = Buffer.from('P6\n480 640\n255\n')
  assert(ppm.subarray(0, header.length).equals(header))
  const pixels = ppm.subarray(header.length)
  for (const [color, top] of [[0xcc2244, 74], [0x2244cc, 189]]) {
    let count = 0
    for (let i = 0; i < pixels.length; i += 3) {
      if (pixels.readUIntBE(i, 3) !== color) continue
      const x = (i / 3) % 480
      const y = Math.floor(i / 3 / 480)
      assert(x >= 23 && x <= 240 && y >= top - 2 && y <= top + 21,
        'Misplaced swatch ' + color.toString(16) + ' at ' + [x, y])
      count++
    }
    assert(count >= 214 * 18 && count <= 218 * 22, 'Wrong swatch area: ' + count)
  }
}

async function localPage(browser, root, options) {
  const page = await browser.newPage(options)
  page.setDefaultTimeout(5000)
  await page.route('**/*', route => {
    const url = new URL(route.request().url())
    assert.equal(url.origin, 'https://manual.test')
    return route.fulfill({ path: path.join(root, url.pathname) })
  })
  return page
}

async function checkFallbacks(browser, root) {
  const plain = await localPage(browser, root, { javaScriptEnabled: false })
  await plain.goto('https://manual.test/inline/index.html')
  assert.equal(await plain.locator('figure svg:visible').count(), 2)
  assert.equal(await plain.locator('figure svg:visible use').count(), 12)
  await plain.close()

  const broken = await localPage(browser, root)
  await broken.route('**/*.figures.json.gz', route => route.fulfill({ status: 404 }))
  await broken.goto('https://manual.test/compressed/index.html')
  const fallback = broken.getByText('Illustration unavailable. Please open the PDF.').filter({ visible: true })
  await fallback.first().waitFor()
  assert.equal(await fallback.count(), 2)
  assert.equal(await broken.locator('main pre code').first().textContent(), '#paint()')
  assert.equal(await broken.locator('.pdf-link').getAttribute('href'), 'manual.pdf')
  await broken.close()
}

async function checkWeb(browser, root, width) {
  const page = await localPage(browser, root, { viewport: { width, height: 900 } })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', msg => { if (msg.type() === 'error') errors.push(msg.text()) })
  const loc = selector => page.locator(selector)
  const fits = async () => {
    await page.evaluate(() => document.fonts.ready)
    assert(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), page.url())
    const extras = loc('.pdf-link + .navbar-extra a')
    assert.deepEqual(await extras.evaluateAll(links => links.map(a => a.href)),
      ['https://example.org/repo', 'https://example.org/issues'])
    assert.equal(await extras.first().isVisible(), width > 440)
    assert.deepEqual(await loc('link[rel=stylesheet]').evaluateAll(links =>
      links.map(link => new URL(link.href).pathname.split('/').pop())), ['style.css', 'custom.css'])
  }
  let original
  for (const mode of ['inline', 'compressed']) {
    await page.goto('https://manual.test/' + mode + '/index.html')
    await loc('figure svg:visible use').first().waitFor({ state: 'attached' })
    await fits()
    assert.equal(await loc('.introduction p').innerText(), 'Colors & sizes')
    assert.deepEqual(await loc('main pre code').allTextContents(), ['#paint()', '#2244cc', '#hidden + 1'])
    assert.equal(await loc('figure svg:visible').count(), 2)
    const mobile = width === 390
    const pictures = loc('figure svg:visible')
    for (const [i, color] of ['#cc2244', '#2244cc'].entries()) {
      const svg = pictures.nth(i)
      assert.equal(await svg.getAttribute('width'), mobile ? '240pt' : '440pt')
      const box = await svg.boundingBox()
      const rect = await svg.locator('path[fill="' + color + '"]').boundingBox()
      assert(box.x >= 0 && box.x + box.width <= width + 1)
      const paper = await svg.locator('path[fill="#ffffff"]').boundingBox()
      assert(rect.height > 10 && Math.abs(rect.width / paper.width - 0.49) < 0.01)
      assert(await svg.locator('use').evaluateAll(nodes =>
        nodes.length === 6 && nodes.every(n => n.getBBox().width > 0)))
    }
    const screenshot = await loc('main').screenshot({ animations: 'disabled' })
    if (original) assert(screenshot.equals(original), 'Archive differs from inline at ' + width)
    original = screenshot
  }

  if (width === 390) await loc('#menu').click()
  const search = loc('nav input')
  await search.fill('PaInT')
  assert.deepEqual(await loc('nav a:visible').allTextContents(), ['paint'])
  await search.press('Enter')
  await loc('.api-heading h1').waitFor()
  await fits()
  assert.equal(await page.title(), 'paint · Swatches')
  assert.equal(await loc('.api-heading h1').innerText(), 'paint')
  assert.equal(await loc('.returns').textContent(), '→ content')
  assert.equal(await loc('.signature').textContent(), 'paint(size: 20pt)')
  assert.equal(await loc('.parameter p').innerText(), 'Height of the swatch.')
  assert.equal(await loc('.param-default code').innerText(), '20pt')
  await loc('.signature a').click()
  assert.equal(new URL(page.url()).hash, '#size')
  assert.equal(await loc('h2#size').textContent(), 'size')
  // On phones the header shows only the other section.
  if (width === 390) await loc('.guide-link').click()
  await loc('.api-link').click()
  await loc('.entries a').waitFor()
  await fits()
  assert.equal(await loc('main h2').innerText(), 'Palette reference')
  assert.equal(await loc('.entries a').innerText(), 'paint()')
  assert.deepEqual(errors, [])
  await page.close()
}

function checkStyledPrint(file) {
  const text = execFileSync('pdftotext', ['-layout', file, '-'], { encoding: 'utf8' })
  assert.match(text, /^Print title\s+Drawing/)
  assert(!text.includes('Welcome to'))
  for (const word of ['guide', 'overview', 'square', 'length']) assert(text.includes('«' + word + '»'))
  const bounds = execFileSync('pdftotext', ['-bbox', file, '-'], { encoding: 'utf8' })
  const image = execFileSync('pdftoppm', ['-r', '72', '-singlefile', file])
  const header = Buffer.from('P6\n420 600\n255\n')
  assert(image.subarray(0, header.length).equals(header))
  // Check ink inside each heading's own text bounds, including the Tidy headings.
  for (const word of ['Drawing', 'Reference', 'draw', 'Parameters', 'size']) {
    const tag = bounds.split('\n').find(line => line.includes('>' + word + '</word>'))
    assert(tag, word)
    const [left, top, right, bottom] = Array.from(tag.matchAll(/="([\d.]+)"/g), m => Number(m[1]))
    assert(right > left && bottom > top)
    if (word === 'Drawing') assert.equal(left, 30)
    let ink = 0
    for (let y = Math.floor(top); y < bottom; y++) {
      for (let x = Math.floor(left); x < right; x++) {
        if (image.readUIntBE(header.length + (420 * y + x) * 3, 3) === 0xad1144) ink++
      }
    }
    assert(ink > 0, 'Missing custom heading color on ' + word)
  }
}

async function checkTheme(browser, root, width) {
  const page = await localPage(browser, root, { viewport: { width, height: 900 } })
  const loc = selector => page.locator(selector)
  const style = (selector, property) =>
    loc(selector).evaluate((el, key) => getComputedStyle(el)[key], property)
  const open = async path => {
    await page.goto('https://manual.test/styled/' + path)
    assert.equal(await style('.brand', 'color'), 'rgb(34, 104, 85)', page.url())
    assert(!(await loc('main').innerText()).includes('Print title'))
  }
  const checkCode = async (container, token) => {
    const actual = await loc(container).evaluate(el => {
      const css = getComputedStyle(el)
      return [css.fontFamily, css.fontSize, css.lineHeight, css.color, css.backgroundColor]
    })
    assert.deepEqual(actual, ['monospace', '16px', '28px', 'rgb(32, 64, 96)', 'rgb(255, 243, 204)'], container)
    assert.equal(await style(token, 'color'), 'rgb(136, 68, 34)')
  }
  for (const edition of ['', 'dev/']) {
    await open(edition + 'index.html')
    assert.equal(await loc('.introduction').innerText(), 'Welcome to «Studio»')
    assert.match(await loc('main').innerText(), /A «guide»/)
    assert.equal(await loc('main #draw').innerText(), 'Drawing')
    assert.equal(await style('main', 'fontSize'), '17.6px')
    await checkCode('.listing pre', '.listing .syntax-number')
    await loc('.try').click()
    await checkCode('.cm-scroller', '.cm-content .syntax-number')
    await loc('[data-action=expand]').click()
    await checkCode('dialog .cm-scroller', 'dialog .cm-content .syntax-number')
    await loc('[data-action=done]').click()
    await open(edition + 'api/index.html')
    assert.match(await loc('main').innerText(), /An «overview»/)
    assert.equal(await style('main .heading', 'color'), 'rgb(17, 68, 173)')
    await open(edition + 'api/draw/index.html')
    assert.match(await loc('main').innerText(), /Draw a «square»/)
    assert.equal(await loc('.parameter p').innerText(), 'Side «length».')
    assert.equal(await style('.parameter', 'borderTopColor'), 'rgb(34, 104, 85)')
  }
  await page.close()
}

async function main() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'tapa-render-'))
  try {
    for (const mode of ['inline', 'compressed']) {
      const out = path.join(root, mode)
      execFileSync(process.env.TAPA || 'target/debug/tapa', [
        'build', 'tests/fixtures/manual.typ', '--out', out, '--no-playground',
        ...(mode === 'inline' ? ['--inline'] : [])
      ])
      checkPrint(path.join(out, 'manual.pdf'))
    }
    const styled = path.join(root, 'styled')
    execFileSync(process.env.TAPA || 'target/debug/tapa', [
      'build', 'tests/fixtures/styled.typ', '--out', styled
    ])
    checkStyledPrint(path.join(styled, 'manual.pdf'))
    const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
    try {
      await checkFallbacks(browser, root)
      for (const width of [1440, 390]) {
        await checkWeb(browser, root, width)
        await checkTheme(browser, root, width)
      }
    } finally {
      await browser.close()
    }
    console.log('Print and browser rendering checks passed')
  } finally {
    fs.rmSync(root, { recursive: true, force: true })
  }
}

main().catch(error => {
  console.error(error)
  process.exitCode = 1
})
