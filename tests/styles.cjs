// Styling and publication regressions. Run from the repository root with node --test tests/styles.cjs.
const { before, after, test } = require('node:test')
const assert = require('node:assert/strict')
const { execFileSync } = require('node:child_process')
const fs = require('node:fs')
const path = require('node:path')
const { chromium } = require('playwright')

const fixture = 'tests/fixtures/atlas'
const root = fs.mkdtempSync(path.resolve('target/atlas-'))
const site = path.join(root, 'site')
const symbol = 'api/scale-bar/index.html'
const origin = 'https://atlas.test/'
let browser

function build(source, out, ...args) {
  execFileSync(process.env.TYPDOC || 'target/debug/typdoc', ['build', source, '--out', out, ...args],
    { stdio: ['ignore', 'ignore', 'inherit'] })
}

before(async () => {
  // A shared theme and scripts, but different author CSS and PDFs in each edition.
  build(fixture + '/manual.typ', site, '--release', '1.0.0')
  build(fixture + '/manual.typ', site)
  browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
})

after(async () => {
  await browser?.close()
  fs.rmSync(root, { recursive: true, force: true })
})

async function open(t, route, width, directory = site, javaScriptEnabled = true) {
  const page = await browser.newPage({ viewport: { width, height: 700 }, javaScriptEnabled })
  t.after(() => page.close())
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', e => errors.push(e.message))
  await page.route('**/*', req => {
    const url = new URL(req.request().url())
    const file = path.resolve(directory, '.' + decodeURIComponent(url.pathname))
    if (url.origin + '/' !== origin || !file.startsWith(directory + path.sep) || !fs.existsSync(file)) {
      errors.push(url.href)
      return req.fulfill({ status: 404 })
    }
    return req.fulfill({ path: file })
  })
  await page.goto(origin + route)
  await page.evaluate(() => document.fonts.ready)
  t.after(() => assert.deepEqual(errors, []))
  return page
}

async function capture(page, name) {
  const dir = 'target/style-evidence'
  fs.mkdirSync(dir, { recursive: true })
  await page.screenshot({ path: dir + '/' + name + '.png', animations: 'disabled' })
}

// Reduce a real broken cross-reference to two independent inputs. Use the
// same library, compiler, HTML exporter and browser in all four cases.
for (const numbered of [false, true]) {
  for (const chapter of [false, true]) {
    const name = (numbered ? 'numbered' : 'plain') + (chapter ? '-api' : '-guide')
    test(name + ': every signature argument reaches its own description', async t => {
      const dir = path.join(root, name)
      fs.mkdirSync(dir)
      fs.copyFileSync(fixture + '/lib.typ', path.join(dir, 'lib.typ'))
      const reference = '#reference(tidy.parse-module(read("lib.typ")), show-outline: false)'
      const source = path.join(dir, 'manual.typ')
      fs.writeFileSync(source, [
        '#import "/package/lib.typ": manual, api, reference',
        '#import "@preview/tidy:0.4.3"',
        numbered ? '#set heading(numbering: "1.1")' : '',
        '#show: manual',
        chapter ? '#api[' + reference + ']' : reference
      ].join('\n'))
      const out = path.join(dir, 'web')
      build(source, out, '--no-playground')
      const page = await open(t, 'api/index.html', 1024, out)
      await page.locator('main .entries a').click()
      assert.equal(await page.locator('main :target').getAttribute('id'), 'scale-bar')
      const links = await page.locator('.signature a').evaluateAll(nodes => nodes.map(a => {
        const heading = document.getElementById(a.hash.slice(1))
        return [a.textContent, a.hash, heading?.closest('.parameter')?.querySelector('p')?.textContent]
      }))
      assert.deepEqual(links, [
        ['radius', '#radius', 'Radius of the outer circle.'],
        ['fallback', '#fallback', 'Identifier used when measurements are missing.'],
        ['grid', '#grid', 'Display options for the grid.'],
        ['horizontalCoordinateReferenceSystem', '#horizontalcoordinatereferencesystem', 'Reference for axis labels.']
      ])
    })
  }
}

test('author markup survives the API heading promotion performed by site.js', async t => {
  const raw = await open(t, symbol, 1280, site, false)
  const live = await open(t, symbol, 1280)
  assert.equal(await raw.locator('h6#radius > .unit').textContent(), 'radius')
  assert.equal(await live.locator('.signature .unit').textContent(), 'radius')
  assert.equal(await live.locator('.parameter .term').textContent(), 'outer')
  await capture(live, 'parameter')
  assert.deepEqual(await live.locator('h2#radius > .unit').allTextContents(), ['radius'])
})

test('edition switch preserves the symbol, parameter defaults and edition-specific styling', async t => {
  const page = await open(t, symbol, 1280)
  for (const [prefix, color] of [['', 'rgb(155, 52, 23)'], ['dev/', 'rgb(24, 82, 137)']]) {
    if (prefix) {
      await page.locator('.version summary').click()
      await page.locator('.version a', { hasText: 'Development' }).click()
      await page.waitForURL(origin + prefix + symbol)
    }
    for (const selector of ['.site-header', '.api-heading h1']) {
      assert.equal(await page.locator(selector).evaluate(el =>
        el.matches('header') ? getComputedStyle(el).backgroundColor : getComputedStyle(el).color), color)
    }
    assert.deepEqual(await page.locator('.param-default code').allTextContents(), [
      '8pt', '"uncalibrated_measurement_series"',
      '(stroke: 0.5pt + navy, spacing: 6pt, ticks: (0, 5, 10))', '"local"'
    ])
    assert.equal(await page.locator('.listing pre code').textContent(), '#scale-bar(radius: 12pt)')
  }
})

test('long signatures, tables and running examples stay inside the page across breakpoints', async t => {
  const page = await open(t, 'index.html', 1440)
  const issues = []
  for (const route of ['index.html', symbol]) {
    await page.goto(origin + route)
    await page.locator('figure svg path').first().waitFor({ state: 'attached' })
    for (const width of [320, 390, 600, 601, 820, 821, 980, 981, 1320, 1321, 1440]) {
      await page.setViewportSize({ width, height: 700 })
      await page.evaluate(() => document.fonts.ready)
      const overflow = await page.evaluate(() => {
        // A wide table may scroll locally. Its final cell must remain reachable.
        const table = document.querySelector('.table')
        if (table) {
          table.scrollLeft = table.scrollWidth
          const end = table.querySelector('code').getBoundingClientRect().right
          if (end > table.getBoundingClientRect().right + 1) return ['inaccessible last cell']
          table.scrollLeft = 0
        }
        const main = document.querySelector('main').getBoundingClientRect()
        const bad = []
        if (document.documentElement.scrollWidth > innerWidth) bad.push('page')
        for (const el of document.querySelectorAll('.table, .signature a, .param-default code, .listing, figure')) {
          const box = el.getBoundingClientRect()
          if (box.left < main.left - 1 || box.right > main.right + 1) bad.push(el.outerHTML.slice(0, 64))
        }
        return bad
      })
      if (overflow.length) issues.push({ route, width, overflow })
      const narrow = width <= 600 || (width > 820 && width <= 980)
      assert.equal(await page.locator('figure svg:visible').getAttribute('width'), narrow ? '240pt' : '440pt')
    }
  }
  assert.deepEqual(issues, [])
})

for (const width of [390, 1440]) {
  test('a taller header leaves the linked heading and current outline link usable at ' + width, async t => {
    const page = await open(t, 'index.html', width)
    await page.locator('main a[href="#details"]').click()
    await page.locator('aside [aria-current][href="#details"]').waitFor()
    const occlusion = () => page.evaluate(() => {
      const problems = []
      for (const selector of ['#details', 'aside [aria-current]']) {
        const el = document.querySelector(selector)
        const box = el.getBoundingClientRect()
        const x = box.left + box.width / 2
        for (const y of [box.top + 2, box.top + box.height / 2]) {
          const hit = document.elementFromPoint(x, y)
          if (!el.contains(hit)) problems.push([selector, Math.round(y), hit?.className])
        }
      }
      return problems
    })
    const covered = await occlusion()
    await capture(page, 'navigation-' + width)
    // Control for the same document, same scroll target and stock header height.
    await page.evaluate(() => document.documentElement.style.setProperty('--header-height', '67px'))
    assert.equal((await page.locator('header').boundingBox()).height, 67)
    await page.locator('#details').evaluate(el => el.scrollIntoView())
    assert.deepEqual(await occlusion(), [], 'stock header control')
    assert.deepEqual(covered, [], 'Another element covers the link or heading: ' + JSON.stringify(covered))
  })
}

// Compare actual foreground and composited backgrounds. The scroller's
// computed color alone misses CodeMirror's line and focus decorations.
async function contrast(page, selector) {
  return page.locator(selector).evaluate(node => {
    // Let the browser resolve relative CSS colors and alpha blending.
    const ctx = document.createElement('canvas').getContext('2d')
    const paint = color => {
      ctx.fillStyle = color
      ctx.fillRect(0, 0, 1, 1)
    }
    const pixel = () => [...ctx.getImageData(0, 0, 1, 1).data].slice(0, 3)
    const luminance = rgb => {
      const [r, g, b] = rgb.map(n => n / 255).map(v =>
        v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
      return 0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    const layers = []
    for (let el = node; el; el = el.parentElement) layers.unshift(getComputedStyle(el).backgroundColor)
    paint('white')
    layers.forEach(paint)
    const bg = pixel()
    const foreground = getComputedStyle(node).color
    paint(foreground)
    const a = luminance(pixel()), b = luminance(bg)
    return { foreground, background: bg.map(Math.round), ratio: (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05) }
  })
}

for (const expanded of [false, true]) {
  test('dark code theme keeps excerpt readable in ' + (expanded ? 'expanded' : 'embedded') + ' editor', async t => {
    const page = await open(t, 'index.html', 1280)
    const listing = await contrast(page, '.listing .unit')
    assert(listing.ratio >= 4.5)
    await page.locator('.try').click()
    if (expanded) await page.locator('[data-action=expand]').click()
    const line = '.cm-line.example-line'
    assert.equal(await page.locator(line).textContent(), '#circle(radius: 8pt, fill: ink)')
    const normal = await contrast(page, line + ' .unit')
    await page.locator(line).click()
    await page.locator(line + '.cm-activeLine').waitFor()
    const active = await contrast(page, line + ' .unit')
    await capture(page, expanded ? 'dialog' : 'editor')
    assert(normal.ratio >= 4.5 && active.ratio >= 4.5, JSON.stringify({ listing, normal, active }))
  })
}

test('print preserves running heads, folios, references, style and both preview images across editions', () => {
  for (const [prefix, ink] of [['1.0.0', 0x9b3417], ['dev', 0x185289]]) {
    const file = path.join(site, prefix, 'manual.pdf')
    const pages = execFileSync('pdftotext', ['-layout', file, '-'], { encoding: 'utf8' })
      .split('\f').filter(p => p.trim()).map(p => p.trim().replace(/\s+/g, ' '))
    assert.equal(pages.length, 3)
    assert.match(pages[0], /1 Field notes .*See Section 1\.1\..*1\.1 Reading a scale/)
    assert.match(pages[1], /2 Conversion .*3 Instruments 3\.1 Measuring distance .*3\.1\.1 scale-bar/)
    assert.match(pages[2], /radius .*Default: 8pt .*fallback .*grid .*horizontalCoordinateReferenceSystem/)
    assert.equal(pages.join(' ').match(/Record the location/g).length, 19)
    for (const [i, text] of pages.entries()) {
      assert(text.startsWith('Atlas / Field notes') && text.endsWith('Sheet ' + (i + 1) + ' / 3'))
      // Two pixels per point leave solid ink inside the fine header strokes.
      const ppm = execFileSync('pdftoppm', ['-r', '144', '-f', String(i + 1), '-singlefile', file],
        { maxBuffer: 5 * 1024 * 1024 })
      const header = Buffer.from('P6\n1040 1460\n255\n')
      assert(ppm.subarray(0, header.length).equals(header))
      let accent = 0, preview = 0
      for (let p = header.length; p < ppm.length; p += 3) {
        const color = ppm.readUIntBE(p, 3)
        if (color === ink && p < header.length + 116 * 1040 * 3) accent++
        if (color === 0x001f3f) preview++
      }
      assert(accent > 0, 'Missing running head ink on sheet ' + (i + 1))
      // At natural width the guide circle has radius 8pt and the API circle 12pt.
      const area = Math.PI * [16, 24, 0][i] ** 2
      assert(Math.abs(preview - area) <= area * 0.1, 'Navy area on sheet ' + (i + 1) + ': ' + preview)
    }
  }
})

test('the root listing stays literal and a Unicode symbol survives edition changes', async t => {
  const out = path.join(root, 'links')
  const source = 'tests/fixtures/links.typ'
  build(source, out, '--release', '1.0.0')
  build(source, out)
  const page = await open(t, 'index.html', 1280, out)
  const sample = '<link href="../_typdoc/style.css">'
  assert.equal(await page.locator('.listing pre code').textContent(), sample)
  await page.locator('.try').click()
  assert.equal(await page.locator('.cm-content').innerText(), sample)
  await page.locator('[data-action=done]').click()
  await page.locator('main .entries a').click()
  await page.locator('.version summary').click()
  await page.locator('.version a', { hasText: 'Development' }).click()
  await page.waitForURL(origin + 'dev/api/caf%C3%A9/index.html')
  assert.equal(await page.locator('.api-heading h1').innerText(), 'café')
})
