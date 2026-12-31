import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium, webkit } from 'playwright'

const engine=process.env.OFFERSTEPS_WEBKIT==='1'?webkit:chromium
const browser=await engine.launch()
try {
  for(const language of ['en','ru']){
    const page=await browser.newPage({viewport:{width:860,height:710},locale:language})
    const errors=[];page.on('pageerror',e=>errors.push(e.message))
    await page.route('https://offersteps.test/**',async route=>{
      const path=new URL(route.request().url()).pathname
      const file=path==='/'?'/index.html':path
      return route.fulfill({body:await readFile('dist'+file),contentType:file.endsWith('.js')?'text/javascript':file.endsWith('.css')?'text/css':'text/html'})
    })
    await page.addInitScript(({language})=>{
      localStorage.setItem('offersteps.language',language)
      window.__calls=[]
      const base={
        summary:{submitted:33,offers:3,replyN:2,replyMean:2.5,replyMedian:2.5,offerN:3,offerMean:7,meanStages:2,completedInterviews:2,interviewN:2,interviewMean:30,interviewSum:60},
        milestones:[33,4,2,3,1],adjacent:[4,2,1,1],sources:[['Board',33,4,3]],resumes:[['CV',33,4,3]],
        outcomes:[['rejected',9],['open',24]],trend:[['2026-01',5,2],['2026-03',28,1]],days:[['2026-03-01',3]],
        waits:[['0',1],['4-7',1]],flow:[['applied','invited',4],['invited','interviewed',3]],
        stages:[['Synthetic screen',6,2,4,0,0,30,4,1,4,2]],paths:[['Screen','Test',2,4]],
        salary:[['USD','net',2,100]],ratings:[['company',1,5]],scatter:[[3,4,2]],reasons:[['<budget>','employer',1]],
        questions:[['<script>literal?</script>',2]]
      }
      const item={id:1,company:'Synthetic company',position:'Engineer',status:'saved',notes:'',details:{},archived:false}
      window.__TAURI_INTERNALS__={invoke:async(command,args={})=>{
        window.__calls.push([command,args])
        if(command==='insights'){
          if(args.filter.company==='error')throw new Error('synthetic')
          if(args.filter.company==='empty')return {...base,summary:{...base.summary,submitted:0}}
          if(args.filter.company==='slow')await new Promise(r=>setTimeout(r,260))
          return structuredClone(base)
        }
        if(command==='insight_members')return Array.from({length:args.offset?3:31},(_,i)=>[args.offset+i+1,'Synthetic company '+(args.offset+i+1),'Engineer','2026-03-01'])
        if(command==='application')return item
        if(command==='list')return {items:[],total:0}
        if(command==='funnel'){
          const names=args.filter.source?[args.filter.source]:Array.from({length:20},(_,i)=>'Source '+i)
          return {counts:[21,0,0,0,0],overlap:[0,0,0,0],sources:names.map(name=>({name,count:1,invited:0,offers:0})),resumes:[],
            source_total:args.filter.source?1:21,resume_total:0,open:21,rejected:0,withdrawn:0,silent:0}
        }
        if(command==='funnel_groups'){
          if(window.__calls.filter(([c])=>c==='funnel_groups').length===1)throw new Error('synthetic group failure')
          return [{name:'Last source',count:1,invited:0,offers:0}]
        }
        if(command==='stages')return null
        if(command==='dashboard')return {active:0,offers:0,awaiting:0,activity:[],upcoming:[],recent:[]}
        return []
      }}
    },{language})
    await page.goto('https://offersteps.test/');await page.locator('#analytics').click()
    const root=page.locator('.insights'),dialog=root.locator('dialog')
    const sources=page.locator('.funnel .report details').first(),more=sources.locator(':scope>button')
    await more.click();await more.filter({hasText:language==='en'?'Retry':'Повторить'}).click()
    await sources.getByRole('button',{name:'Last source',exact:true}).waitFor()
    assert.equal(await sources.locator('tbody tr').count(),21)
    assert(await more.isHidden())
    await sources.getByRole('button',{name:'Last source',exact:true}).click()
    await page.locator('.funnel .chips').getByRole('button',{name:/Last source/}).waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([cmd,a])=>cmd==='funnel_groups'&&a.offset===20&&a.dimension==='source')))
    await page.locator('.funnel header button').click()
    await root.locator('.ins-kpis button').first().click();await dialog.locator('.ins-members button').first().waitFor()
    assert.equal(await dialog.locator('.ins-members button').count(),30)
    await dialog.locator(':scope>button').click()
    await dialog.getByRole('button',{name:/Synthetic company 33/}).waitFor()
    await page.keyboard.press('Escape')
    await root.locator('.ins-tabs [data-tab=stages]').click()
    await root.locator('.ins-plot [role=button]').first().focus()
    await page.keyboard.press('Enter');await dialog.waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([cmd,a])=>cmd==='insight_members'&&a.facet.kind==='flow'&&a.facet.key==='applied')))
    await page.keyboard.press('Escape')
    await root.locator('.ins-tabs [data-tab=signals]').click()
    await root.getByText('<script>literal?</script>',{exact:true}).click()
    await dialog.locator('.ins-members button').first().click()
    await page.locator('#editor[open]').waitFor();await page.keyboard.press('Escape')
    await page.locator('#analytics').click();await root.locator('.ins-kpis').waitFor()
    await root.locator('[name=from]').fill('2026-03-01');await root.locator('[name=until]').fill('2026-03-07')
    await root.locator('.ins-actions button').last().click()
    await root.locator('.ins-compare').waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([c,a])=>c==='insights'&&a.filter.from==='2026-02-22'&&a.filter.until==='2026-02-28')))
    await root.locator('.ins-compare button').first().click();await dialog.locator('.ins-members button').first().waitFor()
    assert(await page.evaluate(()=>window.__calls.filter(([c])=>c==='insight_members').at(-1)[1].filter.from==='2026-02-22'))
    await page.keyboard.press('Escape')
    await root.locator('form summary').click()
    const company=root.locator('[name=company]'),apply=root.locator('button[type=submit]')
    await company.fill('slow');await apply.click()
    await company.fill('empty');await apply.click()
    await root.locator('.ins-results h3').filter({hasText:language==='en'?'No submissions':'Нет откликов'}).waitFor()
    await page.waitForTimeout(320);assert.equal(await root.locator('.ins-kpis').count(),0)
    await company.fill('error');await apply.click()
    await root.locator('.ins-results button').first().waitFor()
    assert.equal(await root.locator('.ins-kpis').count(),0)
    await root.locator('.ins-actions button').nth(1).click()
    await root.locator('.ins-kpis').waitFor()
    await page.setViewportSize({width:650,height:640})
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),language+' layout overflow')
    assert.deepEqual(errors,[])
    await page.close()
  }
  console.log('Insights: bilingual cohorts, dates, stale responses, errors, empty data, charts, pagination, keyboard and application opening passed.')
}finally{await browser.close()}
