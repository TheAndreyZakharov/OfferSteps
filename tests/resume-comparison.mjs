// Synthetic IPC fixture; no profile, PDF or application data is read from the user's database.
import assert from 'node:assert/strict'
import {readFile} from 'node:fs/promises'
import {chromium,webkit} from 'playwright'
const browser=await (process.env.OFFERSTEPS_WEBKIT==='1'?webkit:chromium).launch()
try{
  for(const language of ['en','ru']){
    const page=await browser.newPage({locale:language,viewport:{width:830,height:680},colorScheme:language==='ru'?'dark':'light'})
    const errors=[];page.on('pageerror',e=>errors.push(e.message))
    page.setDefaultTimeout(6000)
    await page.route('https://offersteps.test/**',async route=>{
      const path=new URL(route.request().url()).pathname,file=path==='/'?'/index.html':path
      await route.fulfill({body:await readFile((process.env.OFFERSTEPS_TEST_DIST||'dist')+file),contentType:file.endsWith('.js')?'text/javascript':file.endsWith('.css')?'text/css':'text/html'})
    })
    await page.addInitScript(({language})=>{
      localStorage.setItem('offersteps.language',language)
      const catalog={profiles:[{id:1,name:'Engineer'},{id:2,name:'Design'}],
        versions:[[11,1,'v1'],[12,1,'v2'],[19,1,'empty'],[21,2,'v1']].map(([id,profile_id,label])=>({id,profile_id,label,archived:false}))}
      const cards=[
        [1,11,'2026-01-13','offer'],[2,11,'2026-01-16','offer'],[3,11,'2026-03-18','silent'],
        [4,12,'2026-01-12','invited'],[5,12,'2026-02-16','offer'],[6,21,'2026-03-02','offer'],
        [7,null,'2026-02-26','applied'],[8,21,'2026-03-03','silent']
      ].map(([id,v,applied,status])=>({id,v,applied,status,company:'Company '+id,position:'Engineer'}))
      const accept=(s,r)=>s.kind==='all'||(s.kind==='unassigned'&&!r.v)||(s.kind==='version'&&s.id===r.v)||(s.kind==='profile'&&catalog.versions.some(v=>v.id===r.v&&v.profile_id===s.id))
      const step=(r,i)=>i===0||r.status===(['','invited','interviewed','offer','accepted','silent'][i])
      window.__calls=[]
      window.__TAURI_INTERNALS__={invoke:async(cmd,args={})=>{
        window.__calls.push([cmd,args])
        if(cmd==='resume_catalog')return catalog
        if(cmd==='list')return {items:[],total:0}
        if(cmd==='insights')return {summary:{submitted:0}}
        if(cmd==='funnel'||cmd==='funnel_members'){
          const {scope,filter:f}=args;if(!scope)throw Error('missing scope')
          const rows=cards.filter(r=>accept(scope,r)&&(!f.from||r.applied>=f.from)&&(!f.until||r.applied<=f.until))
          if(cmd==='funnel_members')return rows.filter(r=>step(r,args.step)).slice(args.offset,args.offset+50)
          const counts=Array.from({length:5},(_,i)=>rows.filter(r=>step(r,i)).length)
          const trend=Array.from(new Set(rows.map(r=>r.applied.slice(0,7)))).sort().map(m=>{const bucket=rows.filter(r=>r.applied.startsWith(m));return [m,bucket.length,bucket.filter(r=>step(r,3)).length]})
          return {counts,trend,overlap:[counts[1],0,0,0],open:0,rejected:0,withdrawn:0,silent:rows.filter(r=>step(r,5)).length,source_total:0,resume_total:0,sources:[],resumes:[],
            progress:{attention_days:f.attentionDays,as_of:'2026-03-31',rows:[]}}
        }
        return []
      }}
    },{language})
    await page.goto('https://offersteps.test/');await page.locator('#analytics').click()
    await page.selectOption('#global-resume','version:11')
    const panel=page.locator('.resume-compare'),picker=panel.locator('.resume-compare-picker select'),add=panel.locator('.resume-compare-picker button')
    await panel.locator('summary').click()
    const addScope=async key=>{await picker.selectOption(key);await add.click()}
    await addScope('version:12');await addScope('version:21')
    const legend=panel.locator('.resume-compare-legend button')
    await legend.nth(2).waitFor()
    const colors=language==='ru'?['rgb(144, 183, 255)','rgb(255, 175, 118)','rgb(133, 215, 189)']:['rgb(36, 85, 164)','rgb(164, 73, 18)','rgb(35, 118, 96)']
    assert.deepEqual(await panel.locator('.resume-plot-scroll svg > path').evaluateAll(nodes=>nodes.map(n=>getComputedStyle(n).stroke)),colors)
    assert.deepEqual(await legend.locator('i').evaluateAll(nodes=>nodes.map(n=>getComputedStyle(n).color)),colors)
    assert(await add.isDisabled())
    assert.deepEqual((await legend.allTextContents()).map(t=>t.replace(/^[●◆■]/,'')),['Engineer · v1 · n = 3','Engineer · v2 · n = 2','Design · v1 · n = 2'])
    assert(await panel.locator('.resume-compare-note').isHidden())
    const table=panel.locator('.resume-compare-table'),mode=panel.locator('.resume-compare-controls select').first(),units=panel.locator('.resume-compare-controls select').last()
    assert.equal(await table.locator('tbody tr').count(),6)
    await table.locator('tbody tr').nth(5).locator('td button').first().click()
    const dialog=panel.locator('dialog')
    await dialog.getByText('Company 3',{exact:true}).waitFor();assert.equal(await dialog.locator('.ins-members button').count(),1)
    await page.keyboard.press('Escape')
    // Changing a date/attention setting must update every selected cohort. A chart drill clips the first month to the selected bounds.
    await page.locator('.funnel .period input').first().fill('2026-01-14')
    await page.locator('.funnel .period input').last().fill('2026-03-20')
    await page.locator('.funnel .period select').selectOption('30')
    await mode.selectOption('months')
    await table.locator('tbody tr').first().locator('button').first().filter({hasText:/1 \/ 1/}).waitFor()
    assert.equal(await table.locator('tbody tr').count(),3)
    const january=table.locator('tbody tr').first()
    assert.match(await january.locator('td button').nth(2).innerText(),/0 \/ 0 · —/)
    await january.locator('td button').first().click()
    await dialog.getByText('Company 2',{exact:true}).waitFor();await page.keyboard.press('Escape')
    assert(await page.evaluate(()=>window.__calls.some(([cmd,a])=>cmd==='funnel_members'&&a.scope.id===11&&a.filter.from==='2026-01-14'&&a.filter.until==='2026-01-31'&&a.filter.attentionDays===30&&a.step===3)))
    assert(await page.evaluate(()=>window.__calls.some(([cmd,a])=>cmd==='funnel'&&a.scope.id===21&&a.asOf==='2026-03-31'&&a.filter.from==='2026-01-14'&&a.filter.until==='2026-03-20'&&a.filter.attentionDays===30)))
    const mark=panel.locator('svg g[aria-label*="Design · v1"][role=button]').first()
    await mark.focus();await page.keyboard.press('Enter');await dialog.getByText('Company 6',{exact:true}).waitFor();await page.keyboard.press('Escape')
    await mark.hover();await page.locator('.chart-tooltip').filter({hasText:/Design · v1.*1 \/ 2/}).waitFor()
    await legend.nth(2).click();assert.equal(await panel.locator('svg g[aria-label*="Design · v1"]').count(),0)
    assert.equal(await legend.nth(2).getAttribute('aria-pressed'),'false')
    await units.selectOption('count');await legend.nth(2).click()
    assert.equal(await panel.locator('svg g[aria-label*="Design · v1"]').count(),3)
    assert.equal(await page.inputValue('#global-resume'),'version:11');assert.equal(await page.inputValue('#page-resume'),'inherit')
    // Page primary may be empty while overlays still contain valid data; an aggregate overlaps its versions but is never added to them.
    await page.selectOption('#page-resume','version:19')
    await legend.first().filter({hasText:'empty · n = 0'}).waitFor()
    await mode.selectOption('milestones')
    assert.match(await table.locator('tbody tr').first().locator('td button').first().innerText(),/0 \/ 0 · —/)
    await panel.locator('.resume-compare-chips button').first().click()
    await addScope('profile:2')
    await panel.locator('.resume-compare-note').waitFor();assert.match(await legend.nth(2).textContent(),/Design · v1/)
    await page.setViewportSize({width:480,height:620});await table.scrollIntoViewIfNeeded()
    const width=await table.evaluate(n=>({own:n.clientWidth,window:innerWidth}));assert(width.own<=width.window)
    await page.evaluate(()=>window.dispatchEvent(new CustomEvent('offersteps-imported',{detail:{replaced:true}})))
    assert(!(await panel.evaluate(n=>n.open)))
    assert.deepEqual(errors,[])
    await page.close()
  }
  console.log('Résumé comparison: shared filters, IDs, denominators, accessible overlays and exact drills verified (RU/EN).')
}finally{await browser.close()}
