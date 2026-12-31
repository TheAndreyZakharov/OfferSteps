// Run `npm run build && node tests/transfer.mjs`. Only synthetic IPC is used.
import assert from 'node:assert/strict'
import { chromium } from 'playwright'
const browser=await chromium.launch()
try {
 for(const locale of ['en','ru']){
  const page=await browser.newPage({locale,viewport:{width:780,height:560}})
  page.setDefaultTimeout(5000)
  const errors=[];page.on('pageerror',e=>errors.push(e.message))
  await page.route('https://offersteps.test/**',route=>{const p=new URL(route.request().url()).pathname;return route.fulfill({path:'dist'+(p==='/'?'/index.html':p)})})
  await page.addInitScript(lang=>{
   localStorage.setItem('offersteps.language',lang);window.transferCalls=[];window.nextImport='ok';window.nextExport='ok'
   window.__TAURI_INTERNALS__={invoke:async(name,args)=>{
    if(name==='list')return {items:[],total:0};if(name==='backups'||name==='custom_statuses')return []
    if(['inspect_import','apply_import','export_data'].includes(name))window.transferCalls.push({name,args})
    if(name==='inspect_import'){if(window.nextImport==='cancel')return null;if(window.nextImport==='occupied')throw 'occupied';return {format:'csv',token:2,counts:{applications:4,skipped:2,related:0}}}
    if(name==='apply_import')return args.confirm?{applications:4,skipped:2,related:0}:null
    if(name==='export_data')return window.nextExport==='ok'?{applications:7,skipped:0,related:args.format==='workbook'?13:0}:null
    return undefined
   }}
  },locale)
  await page.goto('https://offersteps.test/');await page.locator('nav #backups').click()
  await page.locator('#view > .data-transfer:first-child').waitFor()
  const view=page.locator('.data-transfer'),msg=view.getByRole('status'),out=view.locator('[data-export]'),input=view.locator('[data-import]')
  assert(await view.locator('[data-scope]').isDisabled());assert.equal(await view.locator('[data-format]').inputValue(),'workbook');await view.locator('[data-guide]').filter({hasText:locale==='en'?'not for importing':'не для импорта'}).waitFor();await out.click();await msg.filter({hasText:'13'}).waitFor();assert.deepEqual(await page.evaluate(()=>window.transferCalls.at(-1)),{name:'export_data',args:{format:'workbook',scope:'all'}})
  await page.evaluate(()=>{window.nextExport='cancel'});await out.click();await msg.filter({hasText:locale==='en'?'Cancelled':'Отменено'}).waitFor();await page.evaluate(()=>{window.nextExport='ok'});await view.locator('[data-format]').selectOption('json');assert(await view.locator('[data-scope]').isDisabled());await out.click();await msg.filter({hasText:'7'}).waitFor();assert.deepEqual(await page.evaluate(()=>window.transferCalls.at(-1)),{name:'export_data',args:{format:'json',scope:'all'}})
  await view.locator('[data-format]').selectOption('xlsx');await view.locator('[data-scope]').selectOption('archived');await out.click()
  await msg.filter({hasText:'7'}).waitFor();assert.deepEqual(await page.evaluate(()=>window.transferCalls.at(-1)),{name:'export_data',args:{format:'xlsx',scope:'archived'}})
  await input.click();const dlg=view.getByRole('dialog');await dlg.waitFor();assert.equal(await dlg.locator('dd').allTextContents().then(a=>a.join(',')),'4,2');assert.equal(await page.evaluate(()=>document.activeElement.dataset.cancel),'');await page.keyboard.press('Escape');await dlg.waitFor({state:'hidden'});assert.deepEqual(await page.evaluate(()=>window.transferCalls.at(-1)),{name:'apply_import',args:{token:2,confirm:false}})
  await input.click();await dlg.locator('[data-confirm]').click();await msg.filter({hasText:'4'}).waitFor();assert.equal(await page.evaluate(()=>window.transferCalls.at(-1).args.confirm),true)
  await page.evaluate(()=>{window.nextImport='occupied'});await input.click();await msg.filter({hasText:locale==='en'?'empty database':'пустую базу'}).waitFor()
  await page.evaluate(()=>{window.nextImport='cancel'});await input.click();await msg.filter({hasText:locale==='en'?'Cancelled':'Отменено'}).waitFor();assert(!await dlg.isVisible());assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));assert.deepEqual(errors,[]);await page.close()
 }
 console.log('Transfer UI: EN/RU scope, preview, cancellation, commit, conflict and narrow layout passed')
} finally{await browser.close()}
