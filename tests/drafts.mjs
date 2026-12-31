import assert from 'node:assert/strict'
import {chromium} from 'playwright'

const browser=await chromium.launch()
try{
  const page=await browser.newPage({locale:'en-GB'})
  page.setDefaultTimeout(4500)
  await page.route('https://offersteps.test/**',route=>{
    const pathname=new URL(route.request().url()).pathname
    return route.fulfill({path:'dist'+(pathname==='/'?'/index.html':pathname)})
  })
  await page.addInitScript(()=>{
    const item={id:1,archived:false,company:'Example company',position:'Synthetic role',status:'saved',notes:'Original',details:{}}
    window.__TAURI_INTERNALS__={invoke:async(command,args)=>{
      if(command==='custom_statuses'||command==='history')return []
      if(command==='list')return {items:[{...item,passed:0,total:0,current:null}],total:1}
      if(command==='application')return item
      if(command==='stages')return {version:8,items:[]}
      if(command==='save'){Object.assign(item,args.item);return item.id}
      throw Error(command)
    }}
  })
  await page.goto('https://offersteps.test/')
  await page.getByRole('button',{name:'Example company',exact:true}).click()
  await page.locator('#notes').fill('Interrupted edit')
  await page.locator('#steps summary').first().click()
  await page.getByRole('button',{name:'＋ Technical interview'}).click()
  await page.reload()
  await page.getByRole('button',{name:'Example company',exact:true}).click()
  assert.equal(await page.locator('#notes').inputValue(),'Original')
  await page.getByRole('button',{name:'Recover draft'}).click()
  assert.equal(await page.locator('#notes').inputValue(),'Interrupted edit')
  assert.equal(await page.locator('#steps input[name=name]').inputValue(),'Technical interview')
  await page.locator('#cancel').click()
  await page.getByRole('button',{name:'Example company',exact:true}).click()
  assert.equal(await page.locator('#draft-notice').isVisible(),false)
  assert.equal(await page.locator('#notes').inputValue(),'Original')
  await page.locator('#cancel').click()
  await page.click('#add')
  await page.fill('#company','New fixture')
  await page.fill('#position','Engineering role')
  await page.reload()
  await page.click('#add')
  await page.getByRole('button',{name:'Recover draft'}).click()
  assert.equal(await page.inputValue('#company'),'New fixture')
  await page.locator('#editor .primary').click()
  await page.waitForSelector('#editor',{state:'hidden'})
  assert.deepEqual(await page.evaluate(()=>Object.keys(localStorage).filter(k=>k.includes('editor-draft'))),[])
  console.log('Draft recovery: interruption, stage reconstruction, explicit cancel, new-card recovery and cleanup passed')
}finally{await browser.close()}
