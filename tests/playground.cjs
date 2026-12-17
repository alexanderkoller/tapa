// Run against Typdoc's own manual with Playwright and Chromium (see README).
const assert = require('node:assert/strict')
const { chromium } = require('playwright')

async function check(page, base) {
  const button = action => page.locator('[data-action="' + action + '"]')
  const editor = page.locator('.cm-content')
  const live = page.locator('.render img')
  async function replace(text) {
    await editor.press('ControlOrMeta+a')
    await page.keyboard.insertText(text)
  }

  await page.goto(base)
  const symbols = await page.locator('.symbols a').evaluateAll(links => links.map(a => a.href))
  assert(symbols.some(url => url.includes('/api/manual/')))
  for (const url of [base, ...symbols]) {
    console.log(url)
    await page.goto(url)
    await page.waitForSelector('.try')
    for (const box of await page.locator('[data-example]').all()) {
      const open = box.locator('.try')
      const svg = box.locator('figure svg:visible')
      const dimensions = () => svg.evaluate(el => {
        const { width, height } = el.getBoundingClientRect()
        return [width, height]
      })
      for (const width of [1440, 390]) {
        await page.setViewportSize({ width, height: 980 })
        await svg.locator('path, use').first().waitFor({ state: 'attached' })
        const original = await svg.elementHandle()
        const size = await dimensions()
        const markup = await svg.evaluate(el => el.outerHTML)
        async function unchanged() {
          await page.locator('.render figure svg:visible').waitFor()
          assert(await svg.evaluate((el, before) => el === before, original), url)
          assert.equal(await svg.evaluate(el => el.outerHTML), markup, url)
          assert.deepEqual(await dimensions(), size, url)
          assert.equal(await live.count(), 0)
        }

        await open.click()
        await unchanged()
        // Exercise the actual browser compiler after an edit.
        if (await page.locator('[data-tab="sizes.csv"]').count()) {
          await replace('12\n6\n18')
        } else {
          await editor.press('ControlOrMeta+End')
          await page.keyboard.insertText(' ')
        }
        await page.waitForSelector('.render img, .output [role=alert]:visible')
        assert(await live.isVisible(), url + ' ' + await page.locator('.output').innerText())
        await live.evaluate(img => img.decode())
        assert.equal(await live.evaluate(img => img.naturalWidth), width === 390 ? 240 : 440)
        assert.equal(await svg.count(), 0)
        await editor.press('ControlOrMeta+z')
        await unchanged()
        // Reset during the debounce period must cancel the pending edit.
        await page.keyboard.insertText(' ')
        await button('reset').click()
        await unchanged()
        await button('done').click()
        assert.deepEqual(await dimensions(), size)
        await original.dispose()
      }
    }
  }

  // Edited inputs belong to one example, even when the worker is reused.
  await page.goto(base)
  const csv = page.locator('.example').filter({ hasText: '12\n24\n18' }).locator('.try')
  await csv.click()
  await button('expand').click()
  await page.locator('dialog .render figure svg:visible').waitFor()
  await replace('12\n6')
  await live.waitFor()
  await button('done').click()
  await page.locator('.try').first().click()
  await replace('#read("sizes.csv")')
  await page.locator('.output [role=alert]:visible').waitFor()
  await button('done').click()
  await csv.click()
  await live.waitFor()
  assert.equal(await editor.innerText(), '12\n6')
  await button('reset').click()
  await page.locator('.render figure svg:visible').waitFor()
}

async function main() {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(10000)
    await check(page, process.argv[2] || 'http://127.0.0.1:8798/')
    console.log('Playground checks passed')
  } finally {
    await browser.close()
  }
}

main().catch(error => {
  console.error(error)
  process.exitCode = 1
})
