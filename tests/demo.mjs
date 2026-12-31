// Only the trusted native build profile can identify the isolated workspace.
import assert from 'node:assert/strict'
import { chromium, webkit } from 'playwright'

const engine=process.env.OFFERSTEPS_WEBKIT==='1'?webkit:chromium
const browser=await engine.launch()
try{
  for(const language of ['en','ru']){
    for(const mode of ['demo','production']){
      const page=await browser.newPage({locale:language,viewport:{width:780,height:520},colorScheme:language==='ru'?'dark':'light',reducedMotion:'reduce'})
      const errors=[];page.on('pageerror',e=>errors.push(e.message))
      await page.route('https://offersteps.test/**',route=>{
        const path=new URL(route.request().url()).pathname
        return route.fulfill({path:'dist'+(path==='/'?'/index.html':path)})
      })
      await page.addInitScript(({mode,language})=>{
        localStorage.setItem('offersteps.language',language)
        if(mode==='production'){
          localStorage.setItem('offersteps.demo.last-view','dashboard')
          localStorage.setItem('offersteps.mode','demo')
        }
        window.__calls=[]
        const item={id:1,company:'Synthetic studio',position:'Engineer',status:'offer',archived:false,notes:'',details:{},total:0,passed:0,current:null}
        window.__TAURI_INTERNALS__={invoke:async(command,args={})=>{
          window.__calls.push(command)
          if(command==='app_mode')return mode
          if(command==='custom_statuses'||command==='backups'||command==='history')return []
          if(command==='stages')return null
          if(command==='list')return {items:[item],total:1}
          if(command==='application')return item
          if(command==='dashboard')return {active:1,offers:1,awaiting:0,active_jobs:[[1,item.company,item.position,item.status]],funnel_counts:[5,3,2,1,0],activity:[],upcoming:[],recent:[]}
          if(command==='funnel')return {counts:[5,3,2,1,0],overlap:[3,2,1,0],sources:[],resumes:[],open:1,rejected:4,withdrawn:0,silent:0}
          if(command==='insights')throw Error('Unrelated report data excluded from shell fixture')
          if(command==='export_data')throw Error('No export should be written by shell navigation')
          throw new Error(command)
        }}
      },{mode,language})
      await page.goto('https://offersteps.test/?demo=1')
      if(mode==='demo'){
        await page.locator('.demo-welcome').waitFor()
        assert.equal(await page.locator('#demo-indicator b').textContent(),'DEV')
        assert.equal(await page.locator('#dashboard').getAttribute('aria-current'),'page')
        assert.match(await page.locator('.demo-welcome p').textContent(),language==='en'?/System notifications are disabled/:/Системные уведомления отключены/)
        await page.getByRole('button',{name:language==='en'?'Explore analytics':'Открыть аналитику'}).click()
        await page.locator('#analytics[aria-current=page]').waitFor()
        assert.equal(await page.locator('#demo-indicator').isVisible(),true)
        await page.reload()
        await page.locator('#analytics[aria-current=page]').waitFor()
        assert.equal(await page.locator('.demo-welcome').count(),0)
      }else{
        await page.locator('#active[aria-current=page]').waitFor()
        assert.equal(await page.locator('#demo-indicator').isVisible(),false)
        assert.equal(await page.locator('.demo-welcome').count(),0)
      }
      // Export navigation focuses the format chooser. No export/write method.
      await page.locator('#export-data').click()
      await page.locator('#backups[aria-current=page]').waitFor()
      await page.locator('[data-format]:focus').waitFor()
      assert.equal(await page.evaluate(()=>window.__calls.includes('export_data')),false)
      await page.locator('#dashboard').click()
      await page.locator('.dashboard').waitFor()
      assert.equal(await page.locator('#demo-indicator').isVisible(),mode==='demo')
      assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),'Minimum-size layout must not overflow')
      if(mode==='demo'){
        await page.getByRole('button',{name:language==='en'?'Export sample data':'Выгрузить примеры'}).click()
        await page.locator('[data-format]:focus').waitFor()
        assert.equal(await page.evaluate(()=>window.__calls.includes('export_data')),false)
      }
      assert.deepEqual(errors,[])
      await page.close()
    }
  }
  console.log('Demo shell: trusted mode badge, separate first launch, persistent demo navigation, spoofed production rejection and bilingual non-writing export shortcuts passed.')
}finally{await browser.close()}
