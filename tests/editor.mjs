import assert from 'node:assert/strict'
import { chromium } from 'playwright'

const browser = await chromium.launch()
try {
  const page = await browser.newPage({ locale:"ru-RU", viewport: {width:780,height:520} })
  page.setDefaultTimeout(4500)
  const checkLayout=async name=>{
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),name)
    const dir=process.env.OFFERSTEPS_SCREENSHOTS
    if(dir)await page.screenshot({path:dir+'/'+name+'.png',animations:'disabled'})
  }
  const errors=[]
  page.on('pageerror',e=>errors.push(e.message))
  await page.route('https://offersteps.test/**',route=>{
    const path=new URL(route.request().url()).pathname
    return route.fulfill({path:'dist'+(path==='/'?'/index.html':path)})
  })
  await page.addInitScript(()=>{
    const offers=['Synthetic','Second','Third'].map((company,i)=>({
      id:i+1,company,position:'Lead',status:'offer',archived:false,location:'Москва',work_mode:'Удалённо',
      terms:{salary:i?130000:null,currency:'RUB',basis:'gross',deadline:'2027-01-01',conditions:'',responsibilities:'',prospects:'',rating:null}
    }))
    let company={notes:'',rating:null}
    const reminders=[],labels=[]
    let saved
    window.__TAURI_INTERNALS__={invoke:async(command,args)=>{
      if(command==='custom_statuses')return labels
      if(command==='add_custom_status'){labels.push(args.name);return labels}
      if(command==='schedule_days')return [['2026-12-31',1]]
      if(command==='reminders')return reminders.filter(r=>r.done===args.done)
      if(command==='save_reminder'){reminders.push({...args.item,id:1,done:false});return}
      if(command==='update_reminder'){reminders[0].done=args.action==='complete';return}
      if(command==='timeline')return [{application:1,company:'Synthetic',position:'Lead',stages:['HR'],time:1798701000,status:null}]
      if(command==='offers')return offers
      if(command==='save_offer'){offers.find(o=>o.id===args.id).terms=args.terms;return}
      if(command==='companies')return [{name:'Synthetic',count:1,active:1,rating:company.rating}]
      if(command==='company_profile')return {...company,jobs:[[1,'Lead',saved.item.status,'Recruiter',false]],history:[[1,1798710000,'Lead','applied']]}
      if(command==='save_company'){company=args;return}
      if(command==='board')return Object.fromEntries(args.limits.map(lane=>{
        const items=lane.states.includes(saved.item.status)?[saved.item]:[]
        return [lane.states[0],{items,total:items.length}]
      }))
      if(command==='dashboard')return {
        activity:Array.from({length:14},(_,i)=>['2026-12-'+(18+i),i%5]),
        active:8,awaiting:2,offers:1,active_jobs:[[1,'Synthetic','Lead','offer']],funnel_counts:[10,4,2,3,1],
        upcoming:[{id:1,scheduled:'2027-01-02T11:00',company:'Synthetic',position:'Engineer',name:'Screen'}],
        recent:[[1,'Synthetic','Engineer','offer',1798710000]]
      }
      if(command==='funnel')return {
        counts:[10,4,2,3,1],overlap:[4,2,1,1],open:2,rejected:3,withdrawn:1,silent:2,
        sources:[{name:'Board',count:10,invited:4,offers:3}],resumes:[{name:'CV 1',count:10,invited:4,offers:3}]
      }
      if(command==='funnel_members')return [{...saved.item,applied:'2026-12-31'}]
      if(command==='backups')return args.action==='list'?[]:[{timestamp:123456789,bytes:1024}]
      if(command==='list')return saved?{items:[{...saved.item,total:2,passed:1,current:'Техинтервью'}],total:1}:{items:[],total:0}
      if(command==='save'){
        saved=structuredClone(args)
        saved.item.id=1
        return 1
      }
      if(command==='change_applications'){
        const {field,value}=args.change
        if(field==='archive')saved.item.archived=value
        else if(field in saved.item)saved.item[field]=value
        else saved.item.details[field]=value
        return
      }
      if(command==='application')return saved.item
      if(command==='reminder')return reminders[0]
      if(command==='schedule'&&reminders.length)return [{id:1,name:reminders[0].title,scheduled:reminders[0].due,state:'reminder',company:'',position:''}]
      if(command==='schedule')return saved.stages.items.filter(s=>s.scheduled>=args.start&&s.scheduled<args.end).map(s=>({...s,id:1,company:saved.item.company,position:saved.item.position}))
      if(command==='history')return [[1,'saved']]
      if(command==='stages')return saved.stages
      throw new Error(command)
    }}
  })
  await page.clock.setFixedTime(new Date(2026,11,31,12))
  await page.goto('https://offersteps.test/')
  await checkLayout('empty')
  await page.click('#add')
  assert.equal(await page.textContent('dialog h2'),'Новая вакансия')
  await page.fill('#company','Synthetic')
  await page.fill('#position','Engineer')
  await page.click('#status-tools>button')
  await page.locator('#status-tools input').fill('Portfolio review')
  await page.locator('#status-tools').getByRole('button',{name:'Добавить',exact:true}).click()
  assert.equal(await page.inputValue('#status'),'Portfolio review')
  await page.locator('#status').selectOption('saved')
  await page.fill('#notes','# Preparation\n- **First point**\n- <img src=x> stays literal')
  await page.locator('#notes').locator('..').locator('+ details summary').click()
  assert.equal(await page.locator('.note-preview li strong').textContent(),'First point')
  assert.equal(await page.locator('.note-preview img').count(),0)
  assert.match(await page.locator('.note-preview').textContent(),/<img src=x>/)
  await page.getByText('Зарплата в месяц').click()
  await page.fill('[name=salary_min]','120')
  await page.fill('[name=salary_max]','100')
  await page.click('form .primary')
  assert(await page.isVisible('dialog'))
  await page.fill('[name=salary_max]','150')
  await page.click('#steps>summary')
  await page.getByText('＋ HR-скрининг').click()
  await page.locator('.stage-grid select[name=state]').selectOption('passed')
  await page.locator('#steps [name=scheduled]').fill('2026-12-31T14:30')
  assert.equal(await page.locator('#steps [name=kind]').inputValue(),'interview')
  await page.locator('#steps [name=interview_rating]').fill('4')
  await page.locator('#steps [name=feedback_at]').fill('2027-01-02T15:00')
  await page.getByLabel('Вопросы').fill('Sample question')
  await checkLayout('stages')
  await page.getByText('＋ Техинтервью').click()
  await page.getByText('↑ Выше').last().click()
  await page.click('form .primary')
  await page.getByText('Synthetic').click()
  await page.click('#steps>summary')
  await page.waitForSelector('#steps details')
  assert.match(await page.locator('#steps details summary').first().textContent(),/Техническое интервью/)
  assert.equal(await page.getByLabel('Вопросы').last().inputValue(),'Sample question')
  assert.equal(await page.locator('#steps [name=interview_rating]').last().inputValue(),'4')
  assert.equal(await page.locator('#steps [name=feedback_at]').last().inputValue(),'2027-01-02T15:00')
  assert.equal(await page.inputValue('[name=salary_max]'),'150')
  await page.click('#cancel')
  await page.click('#calendar')
  await page.waitForSelector('.agenda button')
  await checkLayout('month')
  await page.emulateMedia({colorScheme:'dark',reducedMotion:'reduce'})
  await page.setViewportSize({width:1150,height:760})
  await checkLayout('month-dark')
  assert.equal(await page.locator('.dates button').count(),42)
  assert.equal(await page.textContent('.agenda time'),'14:30')
  await page.click('.agenda button')
  assert.equal(await page.inputValue('#company'),'Synthetic')
  await page.click('form .primary')
  await page.locator('.calendar select').selectOption('week')
  await page.waitForSelector('.agenda button')
  assert.equal(await page.locator('.dates button').count(),7)
  await page.locator('.calendar select').selectOption('day')
  await page.getByLabel('Вперёд').click()
  await page.getByText('Нет запланированных событий').waitFor()
  await page.getByLabel('Назад',{exact:true}).first().click()
  await page.waitForSelector('.agenda button')
  await page.click('#backups')
  await page.getByText('Создать копию').click()
  await page.getByText('Восстановить…').click()
  await checkLayout('restore')
  await page.locator('.backups dialog').getByRole('button',{name:'Отмена'}).click()
  assert.equal(await page.locator('dialog[open]').count(),0)
  await page.getByText('Восстановить…').click()
  await page.locator('.backups dialog .primary').click()
  await page.getByText('Данные восстановлены.',{exact:false}).waitFor()
  await page.click('#active')
  await page.getByText('Synthetic').click()
  assert.equal(await page.inputValue('#company'),'Synthetic')
  await page.selectOption('#status','offer')
  await page.check('#archived')
  await page.click('form .primary')
  await page.getByText('Synthetic').click()
  assert.equal(await page.inputValue('#status'),'offer')
  assert(await page.isChecked('#archived'))
  await page.uncheck('#archived')
  await page.click('form .primary')
  await page.waitForSelector('#active[aria-pressed=true]')
  assert.equal(await page.textContent('td span'),'Получен оффер')
  await page.selectOption('#sort','group_status')
  await page.waitForSelector('td.group')
  assert.equal(await page.textContent('td.group'),'Получен оффер')
  assert.equal(await page.locator('td progress').getAttribute('value'),'1')
  await checkLayout('table')
  await page.selectOption('#sort','newest')
  await page.waitForSelector('td.group',{state:'detached'})
  await page.getByRole('button',{name:'Engineer',exact:true}).click()
  await page.locator('td input[aria-label="Должность"]').fill('Lead')
  await page.keyboard.press('Enter')
  await page.getByRole('button',{name:'Lead',exact:true}).waitFor()
  await page.locator('.status-cell select').selectOption('waiting')
  await page.getByText('Ожидание ответа',{exact:true}).filter({visible:true}).first().waitFor()
  await page.locator('thead input').check()
  await page.locator('.bulk select').selectOption('offer')
  await page.getByText('Применить',{exact:true}).click()
  await page.locator('td span.offer').waitFor()
  await page.click('.settings')
  await page.getByLabel('Выше · Статус').click()
  await page.getByText('Готово',{exact:true}).click()
  await page.waitForFunction(()=>document.querySelectorAll('th')[2].textContent==='Статус')
  await page.click('#active')
  await page.waitForSelector('td span.offer')
  assert.equal(await page.locator('th').nth(2).textContent(),'Статус')
  await page.click('.settings')
  await page.getByText('По умолчанию',{exact:true}).click()
  await page.getByText('Готово',{exact:true}).click()
  await page.click('#analytics')
  await page.waitForSelector('button.step')
  await checkLayout('funnel-dark')
  await page.emulateMedia({colorScheme:'light'})
  await page.setViewportSize({width:780,height:520})
  await checkLayout('funnel')
  const offers=page.locator('button.step').nth(3)
  assert.equal(await offers.locator('span').last().textContent().then(t=>t.replace(/\s/g,'')),'50%')
  await offers.click()
  await page.locator('.members button').first().click()
  assert.equal(await page.inputValue('#company'),'Synthetic')
  await page.click('#cancel')
  await page.getByText('Board',{exact:true}).click()
  await page.locator('.chips button').waitFor()
  await page.locator('.funnel').getByText('Сбросить',{exact:true}).click()
  assert.equal(await page.locator('.chips button').count(),0)
  await page.click('#dashboard')
  await page.waitForSelector('.activity button')
  await checkLayout('dashboard')
  assert.equal(await page.locator('.activity button').count(),14)
  await page.locator('.columns button').first().click()
  assert(await page.isVisible('#steps[open]'))
  await page.click('#cancel')
  await page.locator('.dashboard-funnel button').nth(3).click()
  await page.locator('button.step[aria-pressed=true]').waitFor()
  assert.match(await page.locator('button.step[aria-pressed=true]').textContent(),/Офферы/)
  await page.locator('.members button').first().click()
  assert.equal(await page.inputValue('#company'),'Synthetic')
  await page.click('#cancel')
  await page.click('#dashboard')
  await page.locator('.active-shortlist button').first().click()
  assert.equal(await page.inputValue('#company'),'Synthetic')
  await page.click('#cancel')
  await page.locator('.activity button').last().click()
  await page.waitForSelector('button.step')
  assert.equal(await page.locator('.period input').first().inputValue(),'2026-12-31')
  assert.equal(await page.locator('.period input').last().inputValue(),'2026-12-31')
  await page.setViewportSize({width:1150,height:760})
  await page.click('#board')
  await page.locator('.job select').selectOption('saved')
  const lanes=page.locator('.lane')
  await lanes.first().locator('.job').waitFor()
  await lanes.first().locator('.job').dragTo(lanes.nth(1))
  await lanes.nth(1).locator('.job').waitFor()
  assert.equal(await page.locator('.job select').inputValue(),'applied')
  await checkLayout('board')
  await page.locator('.job button').click()
  assert.equal(await page.inputValue('#status'),'applied')
  await page.click('#cancel')
  await page.click('#companies')
  await page.click('.company')
  await page.getByText('Заметки и оценка').click()
  await page.locator('.directory dialog select').selectOption('4')
  await page.locator('.directory dialog textarea').fill('Team notes')
  await page.click('.directory dialog .primary')
  await page.getByText('Team notes').waitFor()
  await checkLayout('company')
  await page.getByText('Recruiter',{exact:true}).click()
  assert.equal(await page.inputValue('#position'),'Lead')
  await page.click('#cancel')
  await page.getByText('← Все компании').click()
  await page.locator('.company span').waitFor()
  await page.click('#offers')
  await page.locator('.comparison th button:last-child').first().click()
  await page.fill('[name=salary]','150000')
  await page.fill('.offers [name=conditions]','Health plan')
  await page.click('.offers dialog .primary')
  await page.getByText('Health plan').waitFor()
  const checks=page.locator('.comparison input')
  await checks.first().check()
  await checks.last().check()
  await page.getByText('Сравнить · 2').click()
  assert.equal(await page.locator('.comparison thead th').count(),3)
  assert.equal(await page.locator('.comparison tbody tr').count(),8)
  assert.equal(await page.getByText('Second',{exact:true}).count(),0)
  await checkLayout('offers')
  await page.click('#timeline')
  await page.getByText('Изменения этапов · HR').click()
  assert(await page.isVisible('#steps[open]'))
  await page.click('#cancel')
  await page.click('#reminders')
  await page.click('.tasks header button')
  await page.fill('.task-editor [name=title]','Prepare interview')
  await page.fill('.task-editor [name=repeat]','7')
  await page.click('.task-editor .primary')
  await page.getByText('Повтор · 7 дн.').waitFor()
  await page.click('#calendar')
  await page.getByText('Сегодня').click()
  await page.locator('.agenda button').click()
  assert.equal(await page.inputValue('.task-editor [name=title]'),'Prepare interview')
  await page.click('.task-editor header button')
  await page.click('#reminders')
  await page.locator('.tasks').getByText('Готово').click()
  await page.getByText('Нет напоминаний').waitFor()
  await page.selectOption('.tasks select','done')
  await page.getByText('Prepare interview').waitFor()
  await page.click('#active')
  await page.getByText('Synthetic').click()
  await page.selectOption('#status','interviewed')
  await page.check('#follow-up input')
  await page.click('#editor .primary')
  await page.waitForSelector('.task-editor[open]')
  assert.equal(await page.inputValue('.task-editor [name=due]'),'2027-01-01T12:00')
  await page.click('.task-editor header button')
  await page.getByRole('button',{name:'EN',exact:true}).click()
  await page.getByRole('heading',{name:'Applications',exact:true}).waitFor()
  assert.equal(await page.locator('html').getAttribute('lang'),'en')
  await page.locator('#add').click()
  await page.getByRole('heading',{name:'New application'}).waitFor()
  await page.locator('#company').fill('Новый этап')
  await page.locator('#position').fill('Сохранена')
  await page.click('#editor .primary')
  await page.getByRole('button',{name:'Новый этап',exact:true}).waitFor()
  assert.equal(await page.locator('.status-cell span').textContent(),'Saved')
  for(const [id,title] of [['calendar','Calendar'],['reminders','Reminders'],['offers','Offers'],['timeline','Timeline'],['analytics','Analytics'],['dashboard','Overview']]){
    await page.click('#'+id)
    await page.getByRole('heading',{name:title,exact:true}).waitFor()
  }
  assert.deepEqual(errors,[])
  console.log('Editor checks passed')
} finally {
  await browser.close()
}
