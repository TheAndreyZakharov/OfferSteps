// Exercise the built application entry point on synthetic local data only.
// The IPC simulator returns metadata, never real PDF contents or paths.
import assert from 'node:assert/strict'
import {chromium,webkit} from 'playwright'
const engine=process.env.OFFERSTEPS_WEBKIT==='1'?webkit:chromium
const browser=await engine.launch()
try{
 for(const lang of ['en','ru']){
  const page=await browser.newPage({locale:lang,viewport:{width:lang==='ru'?580:1050,height:720},colorScheme:lang==='ru'?'dark':'light',reducedMotion:'reduce'})
  page.setDefaultTimeout(5000)
  const errors=[];page.on('pageerror',e=>errors.push(e.message))
  await page.route('https://offersteps.test/**',route=>{const f=new URL(route.request().url()).pathname;return route.fulfill({path:'dist'+(f==='/'?'/index.html':f)})})
  await page.addInitScript(()=>{
    const initial={profiles:[{id:1,name:'Design',archived:false},{id:2,name:'Data',archived:false}],versions:[
      {id:10,profile_id:1,label:'v1',archived:false,has_pdf:true,pdf_bytes:823},
      {id:11,profile_id:1,label:'v2',archived:false,has_pdf:false,pdf_bytes:0},
      {id:20,profile_id:2,label:'v1',archived:false,has_pdf:true,pdf_bytes:625},
      {id:21,profile_id:2,label:'old',archived:true,has_pdf:true,pdf_bytes:575}]}
    const app=(id,company,version)=>({id,company,position:'Role',archived:false,status:'applied',notes:'',details:{resume:'Legacy '+id,resume_version_id:version},total:0,passed:0,current:null})
    const database=JSON.parse(sessionStorage.getItem('test.db')??'null')??{...initial,jobs:[app(1,'One',10),app(2,'Two',11),app(3,'None',null),app(4,'Old',21)]}
    const persist=()=>sessionStorage.setItem('test.db',JSON.stringify(database))
    window.log=[]
    function subset(s){return database.jobs.filter(r=>!s||s.kind==='all'||(s.kind==='unassigned'?r.details.resume_version_id==null:s.kind==='version'?r.details.resume_version_id===s.id:database.versions.find(v=>v.id===r.details.resume_version_id)?.profile_id===s.id))}
    window.__TAURI_INTERNALS__={invoke:async(cmd,a={})=>{
      window.log.push([cmd,structuredClone(a)]);const cp=x=>structuredClone(x)
      if(cmd==='app_mode')return 'production'
      if(cmd==='resume_catalog')return cp({profiles:database.profiles,versions:database.versions})
      if(['custom_statuses','history','companies','offers','reminders','timeline','schedule','schedule_days','backups'].includes(cmd))return []
      if(cmd==='board')return Object.fromEntries(a.limits.map(l=>{const jobs=subset(a.scope).filter(j=>l.states.includes(j.status));return [l.states[0],{items:cp(jobs),total:jobs.length}]}))
      if(cmd==='list'){
        const jobs=subset(a.scope).filter(j=>j.archived===a.filter.archived&&(!a.filter.status||a.filter.status===j.status))
        return {items:cp(jobs),total:jobs.length}
      }
      if(cmd==='dashboard')return {active:0,offers:1,awaiting:0,activity:[['2026-12-31',0]],upcoming:[],recent:[]}
      if(cmd==='stages')return null
      if(cmd==='application')return cp(database.jobs.find(r=>r.id===a.id))
      if(cmd==='save'){
        if(window.deferSave)await new Promise(resolve=>{window.releaseSave=resolve})
        const item=cp(a.item),old=database.jobs.find(j=>j.id===item.id)
        if(old){const details={...old.details,...item.details};Object.assign(old,item,{details})}
        else{item.id=100+database.jobs.length;database.jobs.push(item)}
        persist();return item.id
      }
      if(cmd==='save_resume_profile'||cmd==='save_resume_version'){
        const role=cmd==='save_resume_profile',rows=role?database.profiles:database.versions
        const id=a.id??60+rows.length,entry=rows.find(v=>v.id===id)??{id}
        Object.assign(entry,role?{name:a.name}:{profile_id:a.profileId,label:a.label,has_pdf:entry.has_pdf??false,pdf_bytes:entry.pdf_bytes??0},{archived:a.archived})
        if(!rows.includes(entry))rows.push(entry);persist();return id
      }
      if(cmd==='import_resume_pdf'){
        if(!window.choosePdf)return false
        const row=database.versions.find(v=>v.id===a.id);if(row.has_pdf)throw Error('pdf_locked')
        row.has_pdf=true;row.pdf_bytes=555;persist();return true
      }
      if(cmd==='export_resume_pdf')return true
      throw Error(cmd)
    }}
  })
  await page.goto('https://offersteps.test/')
  const select=(id,value)=>page.locator(id).selectOption(value)
  const value=id=>page.locator(id).inputValue()
  const names=()=>page.locator('.applications tbody .pen').count()
  async function count(n){await page.waitForFunction(n=>document.querySelectorAll('.applications tbody .pen').length===n,n);assert.equal(await names(),n)}
  const app=()=>page.locator('#application-resume')
  const existing=name=>page.locator('.applications').getByRole('button',{name,exact:true}).click()
  const choose=(v)=>select('#global-resume',v)
  const use=(v)=>select('#page-resume',v)
  await count(4)
  await choose('version:10');await count(1);await existing('One');assert.equal(await app().inputValue(),'10')
  await page.locator('#resume-assignment button').click()
  assert.deepEqual(await page.evaluate(()=>window.log.findLast(([c])=>c==='export_resume_pdf')[1]),{id:10})
  await page.click('#cancel')
  await use('version:11');await existing('Two');assert.equal(await app().inputValue(),'11')
  assert.equal(await value('[name=resume]'),'Legacy 2')
  await page.click('#cancel');await page.click('#add');assert.equal(await app().inputValue(),'10')
  await page.fill('#company','New');await page.fill('#position','Role')
  await page.evaluate(()=>window.deferSave=true)
  await page.locator('#editor form>.primary, #editor footer>.primary').last().click()
  await page.waitForFunction(()=>!!window.releaseSave);await page.keyboard.press('Escape');assert(await page.locator('#editor').isVisible())
  await page.evaluate(()=>{window.deferSave=false;window.releaseSave()});await page.locator('#resume-saved').waitFor()
  assert.equal(await page.evaluate(()=>window.log.findLast(([c])=>c==='save')[1].item.details.resume_version_id),10)
  await page.click('#board');assert.equal(await value('#page-resume'),'inherit')
  await page.locator('.job').first().waitFor();assert.equal(await page.locator('.job').count(),2)
  await use('unassigned');await page.locator('.job button').getByText('None',{exact:true}).waitFor()
  await page.click('#active');assert.equal(await value('#page-resume'),'version:11')
  await page.reload();await existing('Two');await page.fill('#notes','Changed');await page.locator('#editor footer .primary').click()
  await page.locator('#editor').waitFor({state:'hidden'})
  assert.equal(await page.evaluate(()=>Object.hasOwn(window.log.findLast(([c])=>c==='save')[1].item.details,'resume_version_id')),false)
  await page.click('#scope-reset');await count(2);await choose('profile:1');await count(3)
  await page.click('#add');assert.equal(await app().inputValue(),'');assert.equal(await app().evaluate(x=>x.validity.valueMissing),true)
  await app().selectOption('unassigned');await page.click('#cancel')
  await choose('version:21');await existing('Old');assert.equal(await app().inputValue(),'21')
  await select('#application-resume','20');await page.locator('#editor footer .primary').click();await page.locator('#resume-saved').waitFor()
  await page.click('#add');assert.equal(await app().locator('option[value="21"]').count(),0);await page.click('#cancel')
  await choose('version:10');await use('version:11')
  await page.click('#dashboard');await use('version:20')
  await page.locator('.outcomes button').last().click()
  assert.equal(await value('#page-resume'),'version:20');assert.equal(await value('#global-resume'),'version:10')
  await page.locator('#resume-scope button').last().click();assert.equal(await page.locator('body').getAttribute('data-view'),'dashboard')
  await page.click('#active');assert.equal(await value('#page-resume'),'version:11')
  await page.click('#profiles');await page.click('[data-resume-action=add-role]')
  await page.fill('#resume-name','Accessibility');await page.locator('.resume-library dialog .primary').click()
  const addVersion=page.locator('[data-resume-action="add-version-62"]')
  await addVersion.click();assert.equal(await value('#resume-name'),'v1');await page.locator('.resume-library dialog .primary').click()
  const row=page.locator('[data-resume-version="64"]')
  await row.locator('[data-resume-action="attach-64"]').click();assert(await row.locator('[data-resume-action="attach-64"]').isVisible())
  await page.evaluate(()=>window.choosePdf=true);await row.locator('[data-resume-action="attach-64"]').click()
  await row.locator('[data-resume-action="download-64"]').waitFor()
  await row.locator('[data-resume-action="use-version:64"]').click();assert.equal(await value('#global-resume'),'version:64')
  await row.getByRole('button',{name:lang==='ru'?'В архив':'Archive',exact:true}).click()
  await page.click('#add');assert.equal(await app().inputValue(),'');assert.equal(await app().locator('option[value="64"]').count(),0);await page.click('#cancel')
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth+1))
  await page.evaluate(()=>window.dispatchEvent(new Event('offersteps-imported')))
  await page.waitForFunction(()=>!document.getElementById('add').disabled)
  assert.equal(await value('#global-resume'),'version:64')
  await page.evaluate(()=>window.dispatchEvent(new CustomEvent('offersteps-imported',{detail:{replaced:true}})))
  await page.waitForFunction(()=>!document.getElementById('add').disabled)
  assert.equal(await value('#global-resume'),'all');await page.click('#active');assert.equal(await value('#page-resume'),'inherit')
  assert.deepEqual(errors,[])
  await page.close()
 }
 console.log('Résumé roles, version assignment, scope inheritance, drill return, native-dialog IPC, migration/restore and save races passed in '+engine.name())
}finally{await browser.close()}
