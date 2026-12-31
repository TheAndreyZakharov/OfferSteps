// Exercise transitions that need a larger fixture than the single-card editor.
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {chromium,webkit} from 'playwright'

const engine=process.env.OFFERSTEPS_WEBKIT==='1'?webkit:chromium
const browser=await engine.launch()
try{
  const page=await browser.newPage({locale:'en-US',viewport:{width:780,height:520},reducedMotion:'reduce'})
  page.setDefaultTimeout(5000)
  await page.route('https://offersteps.test/**',async route=>{
    const path=new URL(route.request().url()).pathname
    const file=path==='/'?'/index.html':path
    await route.fulfill({body:await readFile('dist'+file),contentType:file.endsWith('.js')?'text/javascript':file.endsWith('.css')?'text/css':'text/html'})
  })
  await page.addInitScript(()=>{
    const records=Array.from({length:101},(_,i)=>({id:i+1,company:'Fixture '+(i+1),position:'Synthetic role',status:'saved',archived:false,details:{},notes:'',total:0,passed:0,current:null}))
    window.__TAURI_INTERNALS__={invoke:async(command,args)=>{
      if(command==='custom_statuses'||command==='reminders')return []
      if(command==='history')return Array.from({length:205},(_,i)=>[1780000000-i,'saved']).slice(args.offset??0,(args.offset??0)+101)
      if(command==='board')return Object.fromEntries(args.limits.map(lane=>{
        if(lane.limit>20)throw Error('Unbounded board query')
        const items=records.filter(r=>lane.states.includes(r.status))
        return [lane.states[0],{total:items.length,items:items.slice(lane.offset,lane.offset+lane.limit)}]
      }))
      if(command==='stages')return null
      if(command==='list'){
        const {archived,offset,query}=args.filter
        const rows=records.filter(r=>r.archived===archived&&r.company.includes(query))
        return {items:rows.slice(offset,offset+100),total:rows.length}
      }
      if(command==='application')return records.find(r=>r.id===args.id)
      if(command==='save'){
        await new Promise(resolve=>{window.finishSave=resolve})
        records[0]={...records[0],...args.item};return records[0].id
      }
      throw Error(command)
    }}
  })
  await page.goto('https://offersteps.test/')
  const pager=page.locator('#pager')
  await pager.waitFor()
  await page.click('#reminders')
  await pager.waitFor({state:'hidden'})
  await page.click('#archive')
  await page.getByRole('heading',{name:'Your archive is empty'}).waitFor()
  assert.equal(await pager.isVisible(),false)
  await page.click('#active')
  await page.click('#next')
  await page.getByRole('button',{name:'Fixture 101',exact:true}).waitFor()
  assert.equal(await page.locator('#pager span').textContent(),'2')
  await page.click('#prev')
  await page.getByRole('button',{name:'Fixture 1',exact:true}).click()
  await page.getByRole('dialog',{name:'Application details'}).waitFor()
  await page.locator('#history summary').click()
  await page.locator('#history li').first().waitFor()
  assert.equal(await page.locator('#history li').count(),100)
  await page.locator('#history').getByRole('button',{name:'Next'}).click()
  await page.waitForFunction(()=>document.querySelector('#history ol').start===101)
  await page.locator('#history').getByRole('button',{name:'Next'}).click()
  await page.waitForFunction(()=>document.querySelectorAll('#history li').length===5)
  await page.locator('#history summary').click()
  await page.fill('#position','Edited role')
  await page.click('#editor .primary')
  await page.waitForFunction(()=>typeof window.finishSave==='function')
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('#editor').isVisible(),true)
  await page.evaluate(()=>window.finishSave())
  await page.getByRole('button',{name:'Edited role'}).waitFor()
  await page.keyboard.press('Control+f')
  assert.equal(await page.locator(':focus').getAttribute('id'),'search')
  await page.fill('#search','No such fixture')
  await page.getByRole('heading',{name:'No matches'}).waitFor()
  await page.getByRole('button',{name:'Clear filters',exact:true}).click()
  await page.locator('.settings').click()
  await page.getByRole('dialog',{name:'Columns'}).waitFor()
  await page.keyboard.press('Escape')
  await page.click('#reminders')
  await page.locator('.tasks header button').click()
  await page.getByRole('dialog',{name:'Reminder'}).waitFor()
  await page.keyboard.press('Escape')
  await page.click('#board')
  const firstLane=page.locator('.lane').first()
  await firstLane.locator('.job').first().waitFor()
  assert.equal(await firstLane.locator('.job').count(),20)
  await firstLane.getByRole('button',{name:'Saved · Next'}).click()
  await firstLane.getByRole('button',{name:'Fixture 21',exact:true}).waitFor()
  assert.equal(await firstLane.locator('.job').count(),20)
  console.log('Workspace paging, save race, search shortcut and modal names passed in '+engine.name())
}finally{await browser.close()}
