import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const browser = await chromium.launch()
try {
  const page = await browser.newPage({ viewport: {width:780,height:520} })
  page.setDefaultTimeout(4500)
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  await page.route('https://offersteps.test/**',route=>{
    const path=new URL(route.request().url()).pathname
    return route.fulfill({path:'dist'+(path==='/'?'/index.html':path)})
  })
  await page.addInitScript(()=>{
    let saved
    window.__TAURI_INTERNALS__={invoke:async(command,args)=>{
      if(command==='list')return saved?{items:[saved.item],total:1}:{items:[],total:0}
      if(command==='save'){
        saved=structuredClone(args)
        saved.item.id=1
        return 1
      }
      if(command==='history')return [[1,'saved']]
      if(command==='stages')return saved.stages
      throw new Error(command)
    }}
  })
  await page.goto('https://offersteps.test/')
  await page.click('#add')
  assert.equal(await page.textContent('dialog h2'),'Новая вакансия')
  await page.fill('#company','Synthetic')
  await page.fill('#position','Engineer')
  await page.getByText('Зарплата в месяц').click()
  await page.fill('[name=salary_min]','120')
  await page.fill('[name=salary_max]','100')
  await page.click('form .primary')
  assert(await page.isVisible('dialog'))
  await page.fill('[name=salary_max]','150')
  await page.click('#steps>summary')
  await page.getByText('＋ HR-скрининг').click()
  await page.locator('.stage-grid select').selectOption('passed')
  await page.getByLabel('Вопросы').fill('Sample question')
  await page.getByText('＋ Техинтервью').click()
  await page.getByText('↑ Выше').last().click()
  await page.click('form .primary')
  await page.getByText('Synthetic').click()
  await page.click('#steps>summary')
  await page.waitForSelector('#steps details')
  assert.match(await page.locator('#steps details summary').first().textContent(),/Техническое интервью/)
  assert.equal(await page.getByLabel('Вопросы').last().inputValue(),'Sample question')
  assert.equal(await page.inputValue('[name=salary_max]'),'150')
  assert.deepEqual(errors,[])
  console.log('Editor checks passed')
} finally {
  await browser.close()
}
