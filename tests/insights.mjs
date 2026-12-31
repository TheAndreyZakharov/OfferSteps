import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import { chromium, webkit } from 'playwright'

const engine=process.env.OFFERSTEPS_WEBKIT==='1'?webkit:chromium
const browser=await engine.launch()
try {
  for(const language of ['en','ru']){
    const page=await browser.newPage({viewport:{width:860,height:710},locale:language})
    page.setDefaultTimeout(6500)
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
        outcomes:[['rejected',9],['open',24]],trend:[['2026-01',2,2],['2026-03',31,1]],days:[['2026-03-01',3]],
        waits:[['0',1],['4-7',1]],flow:[['applied','invited',4],['invited','interviewed',3],['constructor','__proto__',1]],
        stages:[['Synthetic screen',6,2,4,0,0,30,4,1,4,2]],paths:[['Screen','Test',2,4]],
        salary:[['USD','net',2,100]],ratings:[['company',1,5]],scatter:[[3,4,2]],reasons:[['<budget>','employer',1]],
        questions:[['<script>literal?</script>',2]]
      }
      const item={id:1,company:'Synthetic company',position:'Engineer',status:'saved',notes:'',details:{},archived:false}
      window.__TAURI_INTERNALS__={invoke:async(command,args={})=>{
        window.__calls.push([command,args])
        if(command==='insights'){
          if(args.filter.company==='rare')return {...base,summary:{...base.summary,submitted:10000},outcomes:[['rejected',9999],['open',1]]}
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
          const large=args.filter.attentionDays===60,rows=large?
            [{phase:0,bucket:'stale',count:51},{phase:3,bucket:'overdue',count:1},{phase:5,bucket:'unmapped',count:9949}]:
            [{phase:0,bucket:'active',count:4},{phase:0,bucket:'stale',count:3},{phase:1,bucket:'scheduled',count:2},{phase:2,bucket:'overdue',count:1},{phase:3,bucket:'active',count:1},{phase:3,bucket:'rejected',count:2},{phase:4,bucket:'accepted',count:1},{phase:5,bucket:'unmapped',count:7}]
          return {counts:[large?10001:21,5,2,4,1],overlap:[5,2,1,1],
            progress:{as_of:'2026-12-31',attention_days:args.filter.attentionDays,rows},sources:names.map(name=>({name,count:1,invited:0,offers:0})),resumes:[],
            source_total:args.filter.source?1:21,resume_total:0,open:21,rejected:0,withdrawn:0,silent:0}
        }
        if(command==='funnel_members'){
          const count=args.bucket==='stale'?(args.filter.attentionDays===60?51:3):1
          return Array.from({length:Math.min(50,count-args.offset)},(_,i)=>({id:i+args.offset+1,company:'Pipeline company '+(i+args.offset+1),position:'Engineer',applied:'2026-03-01',status:'applied',last_activity:'2026-03-01'}))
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
    // Historical bands can widen if the recorded history skipped an earlier
    // milestone. The separate current map accounts for every submitted card.
    const bands=page.locator('.funnel-tier'),map=page.locator('.pipeline-map')
    await bands.nth(4).waitFor()
    assert.equal(await bands.count(),5)
    const width=async i=>(await bands.nth(i).locator('i').boundingBox()).width
    assert(await width(3)>await width(2))
    await bands.nth(3).hover()
    await page.locator('.chart-tooltip').filter({hasText:/4 \/ 21/}).waitFor()
    await bands.nth(3).click()
    await page.locator('button.step').nth(3).filter({hasText:language==='ru'?'Офферы':'Offers'}).waitFor()
    assert.equal(await bands.nth(3).getAttribute('aria-pressed'),'true')
    await map.waitFor()
    assert.equal(await map.locator('.pipeline-dots i').count(),21)
    const states=map.locator('.pipeline-state-heading b')
    const total=(await states.allTextContents()).reduce((sum,text)=>sum+Number(text.replaceAll(/\s/g,'')),0)
    assert.equal(total,21)
    const stale=map.locator('[data-bucket=stale]')
    await page.emulateMedia({colorScheme:'dark'})
    await stale.scrollIntoViewIfNeeded();await stale.hover()
    await page.locator('.chart-tooltip').filter({hasText:/14/}).waitFor()
    await stale.focus();await page.keyboard.press('Enter')
    const members=map.locator('.pipeline-members')
    await members.getByRole('button',{name:/Pipeline company 1/}).waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([c,a])=>c==='funnel_members'&&a.step===0&&a.bucket==='stale'&&a.asOf==='2026-12-31'&&a.filter.attentionDays===14)))
    assert.equal(await page.evaluate(()=>document.activeElement?.tagName),'H4')
    await page.keyboard.press('Escape');assert(await members.isHidden())
    assert(await stale.evaluate(n=>n===document.activeElement))
    await page.emulateMedia({colorScheme:'light'})
    await page.locator('.period select').selectOption('60')
    const large=map.locator('[data-bucket=stale]')
    await large.locator('.pipeline-state-heading b').filter({hasText:'51'}).waitFor()
    assert(await map.locator('.pipeline-dots i').count()<210)
    assert.equal(await large.locator('.pipeline-dots i').first().evaluate(n=>n.style.getPropertyValue('--part')),'100%')
    await large.click()
    await members.getByRole('button',{name:/Pipeline company 50 /}).waitFor()
    await members.locator(':scope>button').last().click()
    await members.getByRole('button',{name:/Pipeline company 51 /}).waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([c,a])=>c==='funnel_members'&&a.bucket==='stale'&&a.offset===50&&a.filter.attentionDays===60)))
    await page.locator('.funnel header button').click()
    await map.locator('[data-bucket=stale] b').filter({hasText:'3'}).waitFor()

    const donut=root.locator('.ins-donut'),trend=root.locator('.ins-trend')
    await trend.waitFor()
    // All chart numbers are visible without hovering, and equal-valued points
    // remain individually keyboard selectable.
    assert(await trend.getByText('0',{exact:true}).isVisible())
    assert(await trend.getByText('40',{exact:true}).isVisible())
    assert.equal(await root.locator('.ins-trend-key .ins-swatch').count(),2)
    assert.equal(await trend.locator('[role=button]').count(),4)
    assert.equal(await root.locator('.ins-weekday').count(),7)
    assert.equal(await root.locator('.ins-day').count(),91)
    assert.equal(await root.locator('.ins-heat-key .ins-swatch').count(),4)
    const activeDay=root.locator('button.ins-day').first(),zeroDay=root.locator('span.ins-day').first()
    for(const colorScheme of ['light','dark']){
      await page.emulateMedia({colorScheme})
      assert.notEqual(await activeDay.evaluate(n=>getComputedStyle(n).backgroundColor),await zeroDay.evaluate(n=>getComputedStyle(n).backgroundColor),colorScheme+' heatmap fill')
    }
    await page.emulateMedia({colorScheme:'light'})
    const openColor=await donut.locator('[data-outcome=open]').evaluate(n=>getComputedStyle(n).stroke)
    const openKey=root.locator('.ins-outcome-key [data-outcome=open]')
    assert.equal(openColor,await openKey.locator('.ins-swatch').evaluate(n=>getComputedStyle(n).backgroundColor))
    assert.equal(await openKey.locator('strong').evaluate(n=>getComputedStyle(n).marginBottom),'0px')
    const marker=donut.locator('[data-outcome=open]')
    await marker.focus();await page.keyboard.press('Tab');await page.keyboard.press('Shift+Tab')
    assert.equal(await marker.evaluate(n=>getComputedStyle(n).strokeWidth),'15px')
    await page.keyboard.press('Enter');await dialog.waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([c,a])=>c==='insight_members'&&a.facet.kind==='outcome'&&a.facet.key==='open')))
    await page.keyboard.press('Escape')
    await root.locator('.ins-kpis button').first().click();await dialog.locator('.ins-members button').first().waitFor()
    assert.equal(await dialog.locator('.ins-members button').count(),30)
    await dialog.locator(':scope>button').click()
    await dialog.getByRole('button',{name:/Synthetic company 33/}).waitFor()
    await page.keyboard.press('Escape')
    await root.locator('.ins-tabs [data-tab=stages]').click()
    await root.locator('.ins-flow [role=button][aria-label*="constructor → __proto__"]').waitFor()
    await root.locator('.ins-plot [role=button]').first().focus()
    await page.keyboard.press('Enter');await dialog.waitFor()
    assert(await page.evaluate(()=>window.__calls.some(([cmd,a])=>cmd==='insight_members'&&a.facet.kind==='flow'&&a.facet.key==='applied')))
    await page.keyboard.press('Escape')
    await root.locator('.ins-tabs [data-tab=signals]').click()
    await root.getByRole('button',{name:language==='ru'?'USD · на руки':'USD · net',exact:true}).waitFor()
    await root.getByText('<script>literal?</script>',{exact:true}).click()
    await dialog.locator('.ins-members button').first().click()
    await page.locator('#editor[open]').waitFor();await page.keyboard.press('Escape')
    await page.locator('#analytics').click();await root.locator('.ins-kpis').waitFor()
    await root.locator('[name=from]').fill('2026-03-01');await root.locator('[name=until]').fill('2026-03-07')
    await root.locator('.ins-actions button').last().click()
    await root.locator('.ins-compare').waitFor()
    // Days outside the selected seven-day period are not misrepresented
    // as zero-count observations.
    assert.equal(await root.locator('.ins-day').count(),7)
    assert.equal(await root.locator('.ins-day').first().getAttribute('data-day'),'2026-03-01')
    assert.equal(await root.locator('.ins-day').last().getAttribute('data-day'),'2026-03-07')
    assert.equal(await root.locator('.ins-day[data-count="0"]').count(),6)
    assert((await root.locator('.ins-day').first().boundingBox()).width<35)
    assert(await page.evaluate(()=>window.__calls.some(([c,a])=>c==='insights'&&a.filter.from==='2026-02-22'&&a.filter.until==='2026-02-28')))
    await root.locator('.ins-compare button').first().click();await dialog.locator('.ins-members button').first().waitFor()
    assert(await page.evaluate(()=>window.__calls.filter(([c])=>c==='insight_members').at(-1)[1].filter.from==='2026-02-22'))
    await page.keyboard.press('Escape')
    await root.locator('form summary').click()
    const company=root.locator('[name=company]'),apply=root.locator('button[type=submit]')
    await company.fill('rare');await apply.click()
    await root.locator('.ins-outcome-key [data-outcome=open] strong').getByText('1',{exact:true}).waitFor()
    // The rare segment stays proportional rather than receiving a fabricated
    // minimum circumference; color is stable when outcome ordering changes.
    const segment=root.locator('.ins-donut [data-outcome=open]')
    const ratio=await segment.evaluate(n=>n.getTotalLength()/(2*Math.PI*42))
    assert(Math.abs(ratio-.0001)<.00001,ratio+' rare arc ratio')
    assert((await root.locator('.ins-outcome-key [data-outcome=open]').innerText()).includes('<'), 'a positive rare share must not be displayed as zero')
    assert.equal(await segment.evaluate(n=>getComputedStyle(n).stroke),openColor)
    await page.emulateMedia({colorScheme:'dark'})
    assert.equal(await segment.evaluate(n=>getComputedStyle(n).stroke),await root.locator('.ins-outcome-key [data-outcome=open] .ins-swatch').evaluate(n=>getComputedStyle(n).backgroundColor))
    await page.emulateMedia({colorScheme:'light'})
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
